//! KATANA:GO USB edit buffer. Protocol reference: the GO Qt 6.9 FXFloorBoard
//! distribution, globalVariables.h, MidiTable::patchRequest, SysxIO and midi.xml.
use katana_core::sysex::{self, lin};
use midir::{Ignore, MidiIO, MidiInput, MidiOutput};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const MODEL: &[u8] = &[0x01, 0x05, 0x0d];
pub(super) const ID_REQUEST: &[u8] = &[0xf0, 0x7e, 0x00, 0x06, 0x01, 0xf7];
const TEMP: u32 = lin(0x2000_0000);
const GAIN: u32 = lin(0x2000_2000);
const PATCH_SPAN: u32 = lin(0x0004_7f7f);
const BLOCK_STRIDE: u32 = lin(0x0000_1000);
// The bulk reply skips unmapped addresses. Longer effect sections may arrive
// as one DT1 or as several contiguous chunks.
const LENGTHS: [usize; 30] = [
    20, 3, 14, 7, 8, 12, 1, 1, 245, 245, 17, 17, 13, 2, 10,
    14, 1, 2, 2, 2, 7, 15, 3, 3, 11, 11, 11, 11, 3, 5,
];

#[derive(Debug, Clone)]
pub struct CurrentPatch {
    pub name: String,
    pub gain: u8,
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
        // Our one-byte gain write can echo alongside a bulk read.
        if (packet.addr == GAIN && packet.data.len() == 1) || offset + packet.data.len() > length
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
        let gain = self.packets[&GAIN][0];
        if gain > 100 {
            return Err(format!("GO returned an invalid gain ({gain})"));
        }
        Ok(CurrentPatch { name: String::from_utf8_lossy(name).trim_end_matches([' ', '\0']).to_owned(), gain })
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

pub(super) fn set_gain(dev: u8, gain: u8) -> Vec<u8> {
    sysex::dt1_model(MODEL, dev, GAIN, &[gain])
}

pub(super) fn editor_mode(dev: u8, on: bool) -> Vec<u8> {
    sysex::dt1_model(MODEL, dev, sysex::EDITOR_COMMUNICATION_MODE, &[on.into()])
}

pub(super) fn parse_dt1(dev: u8, msg: &[u8]) -> Option<sysex::Dt1> {
    (msg.get(2) == Some(&dev)).then(|| sysex::parse_dt1_model(MODEL, msg)).flatten()
}

pub(super) fn reports_patch_change(dev: u8, msg: &[u8]) -> bool {
    parse_dt1(dev, msg).is_some_and(|d| matches!(d.addr, 0 | sysex::PATCH_SELECT) && d.data.len() <= 2)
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
    let CurrentPatch { name, gain: original } = read_patch(&mut out, &rx, dev)?;
    println!("{name} | gain {original}");
    if let Some(value) = gain {
        out.send(&set_gain(dev, value)).map_err(|e| e.to_string())?;
        let CurrentPatch { name: after_name, gain: actual } = read_patch(&mut out, &rx, dev)?;
        if after_name != name || actual != value {
            return Err(format!("Gain verification failed: GO reports {after_name} | gain {actual}"));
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
        tx.send(sysex::dt1_model(MODEL, 0x10, GAIN, &[72])).unwrap();
        for (index, len) in LENGTHS.into_iter().enumerate() {
            if Some(index) == omit { continue; }
            let addr = TEMP + index as u32 * BLOCK_STRIDE;
            let mut bytes = vec![0; len];
            if addr == TEMP { bytes[4..20].copy_from_slice(b"Clean           "); }
            if addr == GAIN { bytes[0] = 59; }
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
        assert_eq!((patch.name.as_str(), patch.gain), ("Clean", 59));
    }

    #[test]
    fn rejects_a_partial_patch_even_if_name_and_gain_arrived() {
        assert!(read_reply(&patch_reply(Some(8)), 0x10).unwrap_err().contains("0 of 245"));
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
