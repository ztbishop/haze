//! GO effect types, switch offsets and user-facing ranges.
use katana_core::map::{ParamDef, ParamKind};
use katana_core::sysex::lin;

use super::{modulation, CurrentPatch, Mode, SWITCHES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect { Booster, Delay1, Delay2, Reverb, Mod, Fx }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectField {
    On,
    Type,
    Knob(u8),
    Detail { mode: Mode, algorithm: u8, index: u8 },
}

impl Effect {
    pub const ALL: [Self; 6] = [Self::Booster, Self::Delay1, Self::Delay2, Self::Reverb, Self::Mod, Self::Fx];

    pub fn label(self) -> &'static str {
        match self {
            Self::Booster => "Booster",
            Self::Delay1 => "Delay 1",
            Self::Delay2 => "Delay 2",
            Self::Reverb => "Reverb",
            Self::Mod => "MOD",
            Self::Fx => "FX",
        }
    }

    pub fn label_in(self, mode: Mode) -> &'static str {
        match (self, mode) {
            (Self::Booster, Mode::Bass) => "Drive",
            _ => self.label(),
        }
    }

    pub(super) fn address(self) -> u32 {
        match self {
            Self::Booster => lin(0x2000_4000),
            Self::Delay1 => lin(0x2001_2000),
            Self::Delay2 => lin(0x2001_3000),
            Self::Reverb => lin(0x2001_4000),
            Self::Mod => lin(0x2000_6000),
            Self::Fx => lin(0x2000_7000),
        }
    }

    pub(super) fn detail_address(self) -> u32 {
        match self {
            Self::Mod => lin(0x2001_0000),
            Self::Fx => lin(0x2001_1000),
            _ => self.address(),
        }
    }

    pub(super) fn modulation_index(self) -> Option<usize> {
        match self {
            Self::Mod => Some(0),
            Self::Fx => Some(1),
            _ => None,
        }
    }

    fn switch_offset(self) -> usize {
        match self {
            Self::Booster => 0,
            Self::Mod => 1,
            Self::Fx => 2,
            Self::Delay1 => 3,
            Self::Delay2 => 4,
            Self::Reverb => 5,
        }
    }

    pub fn types(self, mode: Mode) -> &'static [(u8, &'static str)] {
        match self {
            Self::Booster if mode == Mode::Bass => BASS_DRIVES,
            Self::Booster => BOOSTERS,
            Self::Delay1 | Self::Delay2 => DELAYS,
            Self::Reverb => REVERBS,
            Self::Mod | Self::Fx => modulation::types(mode),
        }
    }

    pub fn knobs(self) -> &'static [ParamDef] {
        match self {
            Self::Booster => BOOSTER_KNOBS,
            Self::Delay1 | Self::Delay2 => DELAY_KNOBS,
            Self::Reverb => REVERB_KNOBS,
            Self::Mod | Self::Fx => &[],
        }
    }

    pub fn parameters(self, mode: Mode, algorithm: u8) -> &'static [ParamDef] {
        match self {
            Self::Mod | Self::Fx => modulation::parameters(mode, algorithm),
            _ => self.knobs(),
        }
    }

    pub fn parameter_field(self, mode: Mode, algorithm: u8, index: u8) -> EffectField {
        match self {
            Self::Mod | Self::Fx => EffectField::Detail { mode, algorithm, index },
            _ => EffectField::Knob(index),
        }
    }

    pub fn parameter(self, field: EffectField) -> Option<&'static ParamDef> {
        match field {
            EffectField::Knob(index) => self.knobs().get(index as usize),
            EffectField::Detail { mode, algorithm, index } => {
                self.modulation_index()?;
                self.parameters(mode, algorithm).get(index as usize)
            }
            _ => None,
        }
    }

    pub fn value(self, patch: &CurrentPatch, field: EffectField) -> i16 {
        match field {
            EffectField::On => i16::from(patch.switches[self.switch_offset()]),
            EffectField::Type => i16::from(self.modulation_index().map_or_else(
                || self.block(patch)[0], |index| patch.modulation[index].algorithm,
            )),
            _ => self.parameter(field).map_or(0, |spec| spec.decode(&self.block(patch)[spec.off as usize..])),
        }
    }

    pub(super) fn encode(self, field: EffectField, mode: Mode, value: i16) -> Option<(u32, Vec<u8>)> {
        match field {
            EffectField::On if (0..=1).contains(&value) =>
                Some((SWITCHES + self.switch_offset() as u32, vec![value as u8])),
            EffectField::Type if self.types(mode).iter().any(|(code, _)| i16::from(*code) == value) =>
                Some((self.address(), vec![value as u8])),
            EffectField::Knob(_) | EffectField::Detail { .. } => {
                if matches!(field, EffectField::Detail { mode: target, .. } if mode != target) {
                    return None;
                }
                let spec = self.parameter(field)?;
                ((spec.min..=spec.max).contains(&value) && (spec.labels.is_empty() || spec.label(value).is_some()))
                    .then(|| (self.detail_address() + u32::from(spec.off), spec.encode(value)))
            }
            _ => None,
        }
    }

    fn block(self, patch: &CurrentPatch) -> &[u8] {
        match self {
            Self::Booster => &patch.booster,
            Self::Delay1 => &patch.delay1,
            Self::Delay2 => &patch.delay2,
            Self::Reverb => &patch.reverb,
            Self::Mod => &patch.modulation[0].detail,
            Self::Fx => &patch.modulation[1].detail,
        }
    }

    pub(super) fn set_value(self, patch: &mut CurrentPatch, field: EffectField, address: u32, bytes: &[u8]) {
        if field == EffectField::On {
            patch.switches[self.switch_offset()] = bytes[0];
            return;
        }
        if let Some(index) = self.modulation_index().filter(|_| field == EffectField::Type) {
            patch.modulation[index].algorithm = bytes[0];
            return;
        }
        let block: &mut [u8] = match self {
            Self::Booster => &mut patch.booster,
            Self::Delay1 => &mut patch.delay1,
            Self::Delay2 => &mut patch.delay2,
            Self::Reverb => &mut patch.reverb,
            Self::Mod => &mut patch.modulation[0].detail,
            Self::Fx => &mut patch.modulation[1].detail,
        };
        let base = if field == EffectField::Type { self.address() } else { self.detail_address() };
        let off = (address - base) as usize;
        block[off..off + bytes.len()].copy_from_slice(bytes);
    }
}

const BOOSTERS: &[(u8, &str)] = &[
    (0, "Clean Boost"), (1, "Treble Boost"), (2, "Mid Boost"), (3, "Crunch OD"),
    (4, "Blues Drive"), (5, "Overdrive"), (6, "Natural OD"), (7, "Warm OD"),
    (8, "Turbo OD"), (9, "T-Scream"), (10, "Distortion"), (11, "Fat DS"),
    (12, "DST+"), (13, "GUV DS"), (14, "RAT"), (15, "Metal Zone"),
    (16, "Metal DS"), (17, "60s Fuzz"), (18, "Muff Fuzz"), (19, "Oct Fuzz"),
    (20, "HM-2"), (21, "Metal Core"), (22, "Centa OD"),
];
// Bass Drive picks up after the guitar Booster codes in the shared type byte.
const BASS_DRIVES: &[(u8, &str)] = &[
    (23, "Blues OD"), (24, "Natural"), (25, "GUV DS"), (26, "Metal Zone"), (27, "Muff Fuzz"),
    (28, "Booster"), (29, "Bass OD"), (30, "Bass DS"), (31, "Bass MT"), (32, "Bass Fuzz"),
    (33, "Bass Driver"), (34, "HiBand Driver"), (35, "Bass DI"),
];
const DELAYS: &[(u8, &str)] = &[
    (0, "Digital"), (1, "Pan"), (2, "Stereo"), (3, "Analog"),
    (4, "Tape Echo"), (5, "Reverse"), (6, "Modulate"), (7, "SDE-3000"),
];
const REVERBS: &[(u8, &str)] = &[(0, "Plate"), (1, "Room"), (2, "Hall"), (3, "Spring"), (4, "Modulate")];

pub(super) const fn param(name: &'static str, off: u16, kind: ParamKind, min: i16, max: i16, ofs: i16) -> ParamDef {
    ParamDef { name, off, kind, min, max, ofs, idx: off, init: min, prm: "", labels: &[] }
}
pub(super) const fn knob(name: &'static str, off: u16, max: i16) -> ParamDef {
    param(name, off, ParamKind::I7, 0, max, 0)
}
const BOOSTER_KNOBS: &[ParamDef] = &[
    knob("Drive", 1, 120),
    param("Tone", 3, ParamKind::I7, -50, 50, 50),
    param("Bottom", 2, ParamKind::I7, -50, 50, 50),
    knob("Effect Level", 6, 100),
    knob("Direct Mix", 7, 100),
];
const DELAY_KNOBS: &[ParamDef] = &[
    param("Time", 1, ParamKind::N4, 1, 2000, 0),
    knob("Feedback", 5, 100),
    knob("Effect Level", 7, 120),
    knob("Direct Mix", 8, 100),
];
// Reverb time is in tenths of a second. Wire value 0 represents 0.1 s.
const REVERB_KNOBS: &[ParamDef] = &[
    param("Time", 2, ParamKind::I7, 1, 100, -1),
    knob("Effect Level", 10, 100),
    knob("Density", 9, 10),
    knob("Direct Mix", 11, 100),
];
