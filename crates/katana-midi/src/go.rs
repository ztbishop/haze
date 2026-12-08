//! KATANA:GO USB edit buffer. Protocol reference: the GO Qt 6.9 FXFloorBoard
//! distribution, globalVariables.h, MidiTable::patchRequest, SysxIO and midi.xml.
use katana_core::sysex::{self, lin};
use midir::{Ignore, MidiIO, MidiInput, MidiOutput};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

mod effects;
mod modulation;
pub use effects::{Effect, EffectField};

const MODEL: &[u8] = &[0x01, 0x05, 0x0d];
pub(super) const ID_REQUEST: &[u8] = &[0xf0, 0x7e, 0x00, 0x06, 0x01, 0xf7];
const TEMP: u32 = lin(0x2000_0000);
const AMP: u32 = lin(0x2000_2000);
const SWITCHES: u32 = lin(0x2000_3000);
pub(super) const MODE_ADDR: u32 = lin(0x1001_3000);
const PATCH_SPAN: u32 = lin(0x0004_7f7f);
const BLOCK_STRIDE: u32 = lin(0x0000_1000);
const MODULATION_LEN: usize = 245;
// The bulk reply skips unmapped addresses. Longer effect sections may arrive
// as one DT1 or as several contiguous chunks.
const LENGTHS: [usize; 30] = [
    20, 3, 14, 7, 8, 12, 1, 1, MODULATION_LEN, MODULATION_LEN, 17, 17, 13, 2, 10,
    14, 1, 2, 2, 2, 7, 15, 3, 3, 11, 11, 11, 11, 3, 5,
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CurrentPatch {
    pub name: String,
    pub amp: [u8; 14],
    switches: [u8; 7],
    booster: [u8; 8],
    delay1: [u8; 17],
    delay2: [u8; 17],
    reverb: [u8; 13],
    modulation: [ModulationBlock; 2],
    utilities: [bool; 6],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ModulationBlock {
    algorithm: u8,
    detail: [u8; MODULATION_LEN],
}

impl Default for ModulationBlock {
    fn default() -> Self {
        Self { algorithm: 0, detail: [0; MODULATION_LEN] }
    }
}

impl CurrentPatch {
    pub fn value(&self, control: AmpControl) -> u8 {
        self.amp[control as usize]
    }

    pub fn other_effects_on(&self, mode: Mode) -> impl Iterator<Item = &'static str> + '_ {
        let switches = [("Compressor", mode == Mode::Bass && self.switches[6] == 1)];
        switches.into_iter()
            .chain(["Solo", "Pedal FX", "EQ 1", "EQ 2", "Noise Suppressor", "Send/Return"]
                .into_iter().zip(self.utilities))
            .filter_map(|(name, on)| on.then_some(name))
    }

    pub fn apply(&mut self, mode: Mode, control: Control, value: i16) -> bool {
        if !control.matches_patch(self, mode) { return false; }
        let Some((address, bytes)) = control.encode(mode, value) else { return false };
        match control {
            Control::Amp(control) => self.amp[control as usize] = bytes[0],
            Control::Fx(effect, field) => effect.set_value(self, field, address, &bytes),
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Amp(AmpControl),
    Fx(Effect, EffectField),
}

impl Control {
    pub fn value(self, patch: &CurrentPatch) -> i16 {
        match self {
            Self::Amp(control) => i16::from(patch.value(control)),
            Self::Fx(effect, field) => effect.value(patch, field),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Amp(control) => control.label(),
            Self::Fx(effect, field) => effect.parameter(field).map_or(effect.label(), |parameter| parameter.name),
        }
    }

    pub(super) fn is_type(self) -> bool {
        matches!(self, Self::Amp(AmpControl::Type) | Self::Fx(_, EffectField::Type))
    }

    pub fn matches_patch(self, patch: &CurrentPatch, mode: Mode) -> bool {
        match self {
            Self::Fx(effect, EffectField::Detail { mode: target, algorithm, .. }) =>
                target == mode && effect.value(patch, EffectField::Type) == i16::from(algorithm),
            _ => true,
        }
    }

    fn encode(self, mode: Mode, value: i16) -> Option<(u32, Vec<u8>)> {
        match self {
            Self::Amp(control) => {
                let value = u8::try_from(value).ok()?;
                mode.accepts(control, value).then(|| (AMP + control as u32, vec![value]))
            }
            Self::Fx(effect, field) => effect.encode(field, mode, value),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmpControl {
    Gain = 0,
    Volume = 1,
    Bass = 3,
    Middle = 4,
    Treble = 5,
    LowMid = 6,
    HighMid = 8,
    Type = 12,
}

impl AmpControl {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gain => "Gain",
            Self::Volume => "Volume",
            Self::Bass => "Bass",
            Self::Middle => "Middle",
            Self::Treble => "Treble",
            Self::LowMid => "Low Mid",
            Self::HighMid => "High Mid",
            Self::Type => "Amp type",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Guitar, Bass }

impl Mode {
    pub fn from_amp_type(value: u8) -> Option<Self> {
        match value {
            0..=4 => Some(Self::Guitar),
            5..=7 => Some(Self::Bass),
            _ => None,
        }
    }

    pub fn amp_types(self) -> &'static [(u8, &'static str)] {
        match self {
            Self::Guitar => &[(0, "Acoustic"), (1, "Clean"), (2, "Crunch"), (3, "Lead"), (4, "Brown")],
            Self::Bass => &[(5, "Bass Vintage"), (6, "Bass Flat"), (7, "Bass Modern")],
        }
    }

    pub fn knobs(self) -> &'static [AmpControl] {
        use AmpControl::*;
        match self {
            Self::Guitar => &[Gain, Volume, Bass, Middle, Treble],
            Self::Bass => &[Gain, Volume, Bass, LowMid, HighMid, Treble],
        }
    }

    pub fn accepts(self, control: AmpControl, value: u8) -> bool {
        match control {
            AmpControl::Type => self.amp_types().iter().any(|(code, _)| *code == value),
            AmpControl::Gain => value <= 120,
            _ => self.knobs().contains(&control) && value <= 100,
        }
    }
}

#[derive(Default)]
pub(super) struct PatchReply {
    packets: BTreeMap<u32, Vec<u8>>,
}

impl PatchReply {
    pub(super) fn push(&mut self, packet: sysex::Dt1) -> Option<Result<CurrentPatch, String>> {
        let relative = packet.addr.checked_sub(TEMP)?;
        let section = (relative / BLOCK_STRIDE) as usize;
        let length = *LENGTHS.get(section)?;
        let offset = (relative % BLOCK_STRIDE) as usize;
        // Parameter DT1 echoes are shorter than their bulk section.
        let edit_echo = matches!(section, 2..=4 | 10..=12) && packet.data.len() == 1
            || matches!(section, 8 | 9) && matches!(packet.data.len(), 1 | 4)
            || matches!(section, 10 | 11) && offset == 1 && packet.data.len() == 4;
        if edit_echo || offset + packet.data.len() > length
            || (self.packets.is_empty() && packet.addr != TEMP)
        {
            return None;
        }
        self.packets.insert(packet.addr, packet.data);
        (section == LENGTHS.len() - 1).then(|| self.finish())
    }

    fn complete(&self) -> Result<(), String> {
        for (index, &expected) in LENGTHS.iter().enumerate() {
            let start = TEMP + index as u32 * BLOCK_STRIDE;
            let mut size = 0;
            for (&address, bytes) in self.packets.range(start..start + BLOCK_STRIDE) {
                if address != start + size as u32 {
                    break;
                }
                size += bytes.len();
            }
            if size != expected {
                return Err(format!("Patch block {:02X?}: received {size} of {expected} bytes", sysex::addr_bytes(start)));
            }
        }
        Ok(())
    }

    fn finish(&self) -> Result<CurrentPatch, String> {
        self.complete()?;
        let name = self.packets[&TEMP].get(4..20).ok_or("Missing patch name")?;
        Ok(CurrentPatch {
            name: String::from_utf8_lossy(name).trim_end_matches([' ', '\0']).to_owned(),
            amp: self.block(AMP),
            switches: self.block(SWITCHES),
            booster: self.block(Effect::Booster.address()),
            delay1: self.block(Effect::Delay1.address()),
            delay2: self.block(Effect::Delay2.address()),
            reverb: self.block(Effect::Reverb.address()),
            modulation: [Effect::Mod, Effect::Fx].map(|effect| ModulationBlock {
                algorithm: self.block::<1>(effect.address())[0],
                detail: self.block(effect.detail_address()),
            }),
            utilities: [0x2001_5000, 0x2002_4001, 0x2002_6000, 0x2002_7000, 0x2003_4000, 0x2003_5000]
                .map(|address| {
                    let address = lin(address);
                    self.packets.range(..=address).next_back()
                        .and_then(|(&start, bytes)| bytes.get((address - start) as usize)) == Some(&1)
                }),
        })
    }

    fn block<const N: usize>(&self, address: u32) -> [u8; N] {
        let mut data = [0; N];
        for (&start, bytes) in self.packets.range(address..address + N as u32) {
            let offset = (start - address) as usize;
            data[offset..offset + bytes.len()].copy_from_slice(bytes);
        }
        data
    }
}

fn port<T: MidiIO>(io: &T, direction: &str) -> Result<T::Port, String> {
    let ports: Vec<_> = io.ports().into_iter().filter_map(|p| Some((io.port_name(&p).ok()?, p))).collect();
    let names = ports.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ");
    let mut candidates = ports.into_iter().filter(|(name, _)| {
        let compact: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
        compact.to_ascii_uppercase().contains("KATANAGO")
    });
    let (_, p) = candidates.next().ok_or_else(|| format!("No KATANA:GO MIDI {direction}. Available: {names}"))?;
    if candidates.next().is_some() {
        return Err(format!("Multiple KATANA:GO MIDI {direction} ports. Connect one GO over USB. Available: {names}"));
    }
    Ok(p)
}

fn receive(rx: &Receiver<Vec<u8>>, until: Instant, what: &str) -> Result<Vec<u8>, String> {
    let left = until.checked_duration_since(Instant::now()).ok_or_else(|| format!("Timed out waiting for {what}"))?;
    rx.recv_timeout(left).map_err(|e| format!("Waiting for {what}: {e}"))
}

pub(super) fn identity(msg: &[u8]) -> Option<sysex::Identity> {
    if msg.len() != 15 || msg.last() != Some(&0xf7) {
        return None;
    }
    let id = sysex::parse_identity_full(msg)?;
    (id.family == [0x0d, 0x05] && id.number == [0, 0]).then_some(id)
}

pub(super) fn request_patch(dev: u8) -> Vec<u8> {
    sysex::rq1_model(MODEL, dev, TEMP, PATCH_SPAN)
}

pub(super) fn set_amp(dev: u8, control: AmpControl, value: u8) -> Vec<u8> {
    sysex::dt1_model(MODEL, dev, AMP + control as u32, &[value])
}

pub(super) fn set_control(dev: u8, mode: Mode, control: Control, value: i16) -> Option<Vec<u8>> {
    let (address, bytes) = control.encode(mode, value)?;
    Some(sysex::dt1_model(MODEL, dev, address, &bytes))
}

pub(super) fn request_mode(dev: u8) -> Vec<u8> {
    sysex::rq1_model(MODEL, dev, MODE_ADDR, 1)
}

pub(super) fn request_slot(dev: u8) -> Vec<u8> {
    sysex::rq1_model(MODEL, dev, 0, 1)
}

pub(super) fn editor_mode(dev: u8, on: bool) -> Vec<u8> {
    sysex::dt1_model(MODEL, dev, sysex::EDITOR_COMMUNICATION_MODE, &[on.into()])
}

pub(super) fn parse_dt1(dev: u8, msg: &[u8]) -> Option<sysex::Dt1> {
    (msg.get(2) == Some(&dev)).then(|| sysex::parse_dt1_model(MODEL, msg)).flatten()
}

pub(super) fn reported_slot(dev: u8, msg: &[u8]) -> Option<u8> {
    let packet = parse_dt1(dev, msg)?;
    match (packet.addr, packet.data.as_slice()) {
        (0, [slot]) | (sysex::PATCH_SELECT, [_, slot]) => Some(*slot),
        _ => None,
    }
}

fn read_patch(out: &mut midir::MidiOutputConnection, rx: &Receiver<Vec<u8>>, dev: u8) -> Result<CurrentPatch, String> {
    out.send(&request_patch(dev)).map_err(|e| e.to_string())?;
    read_reply(rx, dev)
}

fn read_reply(rx: &Receiver<Vec<u8>>, dev: u8) -> Result<CurrentPatch, String> {
    let mut reply = PatchReply::default();
    let until = Instant::now() + Duration::from_secs(4);
    loop {
        let msg = receive(rx, until, "GO edit buffer")?;
        if let Some(result) = parse_dt1(dev, &msg).and_then(|packet| reply.push(packet)) {
            return result;
        }
    }
}

fn session(gain: Option<u8>) -> Result<(), String> {
    let mut input = MidiInput::new("haze-go").map_err(|e| e.to_string())?;
    input.ignore(Ignore::None);
    let output = MidiOutput::new("haze-go").map_err(|e| e.to_string())?;
    let ip = port(&input, "input")?;
    let op = port(&output, "output")?;
    let (tx, rx) = channel();
    let _input = input.connect(&ip, "haze-go-in", move |_, msg, _| {
        if msg.first() == Some(&0xf0) {
            let _ = tx.send(msg.to_vec());
        }
    }, ()).map_err(|e| format!("Open GO input: {e}"))?;
    let mut out = output.connect(&op, "haze-go-out").map_err(|e| format!("Open GO output: {e}"))?;
    out.send(ID_REQUEST).map_err(|e| e.to_string())?;
    let until = Instant::now() + Duration::from_secs(2);
    let dev = loop {
        if let Some(id) = identity(&receive(&rx, until, "KATANA:GO identity")?) {
            break id.dev;
        }
    };
    let patch = read_patch(&mut out, &rx, dev)?;
    let name = &patch.name;
    let original = patch.value(AmpControl::Gain);
    println!("{name} | gain {original}");
    if let Some(value) = gain {
        out.send(&set_amp(dev, AmpControl::Gain, value)).map_err(|e| e.to_string())?;
        let after = read_patch(&mut out, &rx, dev)?;
        let actual = after.value(AmpControl::Gain);
        if &after.name != name || actual != value {
            return Err(format!("Gain verification failed: GO reports {} | gain {actual}", after.name));
        }
        println!("Verified temporary gain {original} -> {actual}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_go_identity_enables_the_session() {
        let mut reply = [0xf0, 0x7e, 0x10, 6, 2, 0x41, 0x0d, 5, 0, 0, 1, 0, 0, 0, 0xf7];
        assert_eq!(identity(&reply).map(|id| id.dev), Some(0x10));
        reply[6] = 0x07; // Gen 3
        assert_eq!(identity(&reply), None);
    }

    fn patch_reply(omit: Option<usize>) -> Receiver<Vec<u8>> {
        let (tx, rx) = channel();
        // The write echo cannot serve as verification of a new read.
        tx.send(set_amp(0x10, AmpControl::Gain, 72)).unwrap();
        for (index, len) in LENGTHS.into_iter().enumerate() {
            if Some(index) == omit { continue; }
            let addr = TEMP + index as u32 * BLOCK_STRIDE;
            let mut bytes = vec![0; len];
            if addr == TEMP { bytes[4..20].copy_from_slice(b"Clean           "); }
            if addr == AMP {
                bytes.copy_from_slice(&[59, 38, 0, 41, 53, 66, 22, 0, 33, 0, 0, 0, 4, 0]);
                tx.send(set_amp(0x10, AmpControl::Type, 2)).unwrap();
            }
            if addr == SWITCHES {
                bytes.copy_from_slice(&[1, 1, 0, 0, 1, 1, 0]);
                tx.send(sysex::dt1_model(MODEL, 0x10, SWITCHES + 3, &[1])).unwrap();
            }
            if addr == Effect::Delay2.address() {
                bytes[..5].copy_from_slice(&[4, 0, 1, 7, 7]); // Tape Echo at 375 ms
                tx.send(sysex::dt1_model(MODEL, 0x10, addr + 1, &[0, 1, 0, 0])).unwrap();
            }
            if addr == Effect::Fx.detail_address() {
                bytes[128..135].copy_from_slice(&[1, 26, 50, 0, 1, 2, 12]); // Pitch pre-delay: 300 ms
                tx.send(sysex::dt1_model(MODEL, 0x10, addr + 131, &[0, 0, 0, 1])).unwrap();
            }
            if addr == Effect::Fx.address() { bytes[0] = 22; }
            let chunk_size = if index == 9 { 128 } else { len };
            for (i, chunk) in bytes.chunks(chunk_size).enumerate() {
                tx.send(sysex::dt1_model(MODEL, 0x10, addr + (i * chunk_size) as u32, chunk)).unwrap();
            }
        }
        rx
    }

    #[test]
    fn decodes_the_complete_sparse_edit_buffer() {
        let patch = read_reply(&patch_reply(None), 0x10).unwrap();
        assert_eq!(patch.name, "Clean");
        assert_eq!([AmpControl::Type, AmpControl::Gain, AmpControl::Volume, AmpControl::Bass,
            AmpControl::Middle, AmpControl::Treble].map(|control| patch.value(control)), [4, 59, 38, 41, 53, 66]);
        assert_eq!(sysex::addr_bytes(parse_dt1(0x10, &set_amp(0x10, AmpControl::Type, 4)).unwrap().addr), [0x20, 0, 0x20, 0x0c]);
        assert_eq!(patch.other_effects_on(Mode::Guitar).count(), 0);
        assert_eq!(Effect::Mod.value(&patch, EffectField::On), 1);
        assert_eq!(Effect::Delay1.value(&patch, EffectField::On), 0);
        assert_eq!(Effect::Delay2.value(&patch, EffectField::On), 1);
        assert_eq!(Effect::Delay2.value(&patch, EffectField::Type), 4);
        assert_eq!(Effect::Delay2.value(&patch, EffectField::Knob(0)), 375);
        let predelay = Effect::Fx.parameters(Mode::Guitar, 22).iter().position(|p| p.off == 131).unwrap();
        let field = Effect::Fx.parameter_field(Mode::Guitar, 22, predelay as u8);
        assert_eq!(Effect::Fx.value(&patch, EffectField::Type), 22);
        assert_eq!(Effect::Fx.value(&patch, field), 300);
    }

    #[test]
    fn rejects_a_partial_patch_even_if_name_and_gain_arrived() {
        assert!(read_reply(&patch_reply(Some(8)), 0x10).unwrap_err().contains("0 of 245"));
    }

    #[test]
    fn go_effect_edit_addresses_and_units() {
        let mut patch = CurrentPatch::default();
        let controls = [
            (Control::Fx(Effect::Booster, EffectField::Knob(1)), -17, [0x20, 0, 0x40, 3], &[33][..]),
            (Control::Fx(Effect::Delay2, EffectField::Knob(0)), 1500, [0x20, 1, 0x30, 1], &[0, 5, 13, 12]),
            (Control::Fx(Effect::Reverb, EffectField::Knob(0)), 25, [0x20, 1, 0x40, 2], &[24]),
            (Control::Fx(Effect::Delay1, EffectField::On), 1, [0x20, 0, 0x30, 3], &[1]),
        ];
        for (control, value, address, bytes) in controls {
            let msg = set_control(0x10, Mode::Guitar, control, value).unwrap();
            let packet = parse_dt1(0x10, &msg).unwrap();
            assert_eq!(sysex::addr_bytes(packet.addr), address);
            assert_eq!(packet.data, bytes);
            assert!(patch.apply(Mode::Guitar, control, value));
            assert_eq!(control.value(&patch), value);
        }
        assert_eq!(Effect::Delay2.value(&patch, EffectField::On), 0);
        assert!(!patch.apply(Mode::Bass, Control::Fx(Effect::Booster, EffectField::Type), 7));
    }

    #[test]
    fn modulation_uses_separate_switch_type_and_detail_addresses() {
        let mut patch = CurrentPatch::default();
        let controls = [
            (Control::Fx(Effect::Mod, EffectField::On), 1, [0x20, 0, 0x30, 1], &[1][..]),
            (Control::Fx(Effect::Mod, EffectField::Type), 10, [0x20, 0, 0x60, 0], &[10]),
            (Control::Fx(Effect::Mod, Effect::Mod.parameter_field(Mode::Guitar, 10, 3)), -6, [0x20, 1, 0, 53], &[44]),
            (Control::Fx(Effect::Fx, EffectField::On), 1, [0x20, 0, 0x30, 2], &[1]),
            (Control::Fx(Effect::Fx, EffectField::Type), 22, [0x20, 0, 0x70, 0], &[22]),
            (Control::Fx(Effect::Fx, Effect::Fx.parameter_field(Mode::Guitar, 22, 4)), 290, [0x20, 1, 0x11, 3], &[0, 1, 2, 2]),
        ];
        let mode = Mode::Guitar;
        assert!(!patch.apply(mode, controls[2].0, -6), "the current algorithm must match the edit");
        for (control, value, address, bytes) in controls {
            let msg = set_control(0x10, mode, control, value).unwrap();
            let packet = parse_dt1(0x10, &msg).unwrap();
            assert_eq!(sysex::addr_bytes(packet.addr), address);
            assert_eq!(packet.data, bytes);
            assert!(patch.apply(mode, control, value));
            assert_eq!(control.value(&patch), value);
        }
        assert_ne!(Effect::Mod.value(&patch, EffectField::Type), Effect::Fx.value(&patch, EffectField::Type));
        assert!(!patch.apply(Mode::Bass, controls[5].0, 250));
    }

    #[test]
    fn modulation_catalog_uses_the_active_mode_and_fits_the_wire_blocks() {
        let mut patch = CurrentPatch::default();
        let effect = Effect::Mod;
        assert!(effect.parameters(Mode::Bass, 10).is_empty());
        assert_eq!(effect.parameters(Mode::Guitar, 22)[0].name, "Voice");
        assert_eq!(effect.parameters(Mode::Bass, 22)[0].name, "Voice");
        assert_eq!(effect.parameters(Mode::Bass, 28)[0].name, "Sensitivity");
        for mode in [Mode::Guitar, Mode::Bass] {
            for &(algorithm, _) in effect.types(mode) {
                let parameters = effect.parameters(mode, algorithm);
                assert!(!parameters.is_empty());
                assert!(patch.apply(mode, Control::Fx(effect, EffectField::Type), i16::from(algorithm)));
                for (index, spec) in parameters.iter().enumerate() {
                    assert!(usize::from(spec.off) + spec.width() <= MODULATION_LEN);
                    let control = Control::Fx(effect, effect.parameter_field(mode, algorithm, index as u8));
                    for value in [spec.min, spec.max] {
                        assert!(patch.apply(mode, control, value));
                        assert_eq!(control.value(&patch), value);
                    }
                }
            }
        }
    }

    #[test]
    fn bass_modulation_uses_wire_codes_from_the_active_patch() {
        let mode = Mode::Bass;
        let mut patch = CurrentPatch::default();
        patch.modulation[0].algorithm = 0x20; // Bass T. Wah on MODERN BASIC
        patch.modulation[1].algorithm = 0x0e; // Graphic EQ
        let type_label = |effect: Effect| {
            let raw = effect.value(&patch, EffectField::Type) as u8;
            effect.types(mode).iter().find(|(code, _)| *code == raw).unwrap().1
        };
        assert_eq!(type_label(Effect::Mod), "Bass T. Wah");
        assert_eq!(type_label(Effect::Fx), "Graphic EQ");

        let control = Control::Fx(Effect::Mod, Effect::Mod.parameter_field(mode, 0x20, 2));
        assert_eq!(control.label(), "Sensitivity");
        let message = set_control(0x10, mode, control, 51).unwrap();
        let packet = parse_dt1(0x10, &message).unwrap();
        assert_eq!(sysex::addr_bytes(packet.addr), [0x20, 1, 1, 0x68]);
        assert_eq!(packet.data, [51]);

        let message = set_control(0x10, mode, Control::Fx(Effect::Fx, EffectField::Type), 0x21).unwrap();
        let packet = parse_dt1(0x10, &message).unwrap();
        assert_eq!(sysex::addr_bytes(packet.addr), [0x20, 0, 0x70, 0]);
        assert_eq!(packet.data, [0x21]); // Bass Synth
    }

    #[test]
    fn bass_amp_and_drive_use_the_device_type_codes() {
        let mode = Mode::Bass;
        assert_eq!(mode.amp_types(), &[(5, "Bass Vintage"), (6, "Bass Flat"), (7, "Bass Modern")]);

        let amp = Control::Amp(AmpControl::Type);
        let drive = Control::Fx(Effect::Booster, EffectField::Type);
        let mut patch = CurrentPatch::default();
        let drive_types = Effect::Booster.types(mode);
        assert_eq!(drive_types[5], (28, "Booster")); // MODERN BASIC
        assert!(drive_types.iter().map(|(code, _)| *code).eq(23..=35));

        for (control, code, address) in [(amp, 7, [0x20, 0, 0x20, 0x0c]), (drive, 28, [0x20, 0, 0x40, 0])] {
            let msg = set_control(0x10, mode, control, code).unwrap();
            let packet = parse_dt1(0x10, &msg).unwrap();
            assert_eq!(sysex::addr_bytes(packet.addr), address);
            assert_eq!(packet.data, [code as u8]);
            assert!(patch.apply(mode, control, code));
            assert_eq!(control.value(&patch), code);
            assert!(set_control(0x10, Mode::Guitar, control, code).is_none());
        }
        assert!(set_control(0x10, mode, drive, 5).is_none());
    }
}

/// Entry point for both `haze go` and the lightweight USB test executable.
pub fn run(args: &[String]) -> i32 {
    let gain = match args {
        [] => None,
        [cmd, n] if cmd == "gain" => match n.parse::<u8>() {
            Ok(value @ 0..=100) => Some(value),
            _ => { eprintln!("Gain must be an integer from 0 to 100"); return 2; }
        },
        _ => { eprintln!("Usage: haze go [gain 0..100]"); return 2; }
    };
    match session(gain) {
        Ok(()) => 0,
        Err(e) => { eprintln!("{e}"); 1 }
    }
}
