//! GO effect types, switch offsets and user-facing ranges.
use katana_core::map::{ParamDef, ParamKind};
use katana_core::sysex::lin;

use super::{CurrentPatch, Mode, SWITCHES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect { Booster, Delay1, Delay2, Reverb }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectField { On, Type, Knob(u8) }

impl Effect {
    pub const ALL: [Self; 4] = [Self::Booster, Self::Delay1, Self::Delay2, Self::Reverb];

    pub fn label(self) -> &'static str {
        match self {
            Self::Booster => "Booster",
            Self::Delay1 => "Delay 1",
            Self::Delay2 => "Delay 2",
            Self::Reverb => "Reverb",
        }
    }

    pub(super) fn address(self) -> u32 {
        match self {
            Self::Booster => lin(0x2000_4000),
            Self::Delay1 => lin(0x2001_2000),
            Self::Delay2 => lin(0x2001_3000),
            Self::Reverb => lin(0x2001_4000),
        }
    }

    fn switch_offset(self) -> usize {
        match self {
            Self::Booster => 0,
            Self::Delay1 => 3,
            Self::Delay2 => 4,
            Self::Reverb => 5,
        }
    }

    pub fn types(self, mode: Mode) -> &'static [(u8, &'static str)] {
        match self {
            Self::Booster if mode == Mode::Bass => BASS_BOOSTERS,
            Self::Booster => BOOSTERS,
            Self::Delay1 | Self::Delay2 => DELAYS,
            Self::Reverb => REVERBS,
        }
    }

    pub fn knobs(self) -> &'static [ParamDef] {
        match self {
            Self::Booster => BOOSTER_KNOBS,
            Self::Delay1 | Self::Delay2 => DELAY_KNOBS,
            Self::Reverb => REVERB_KNOBS,
        }
    }

    pub fn value(self, patch: &CurrentPatch, field: EffectField) -> i16 {
        self.read_field(patch, field).map_or(0, |(data, spec)| match spec {
            Some(spec) => spec.decode(data),
            None => i16::from(data[0]),
        })
    }

    pub(super) fn encode(self, field: EffectField, mode: Mode, value: i16) -> Option<(u32, Vec<u8>)> {
        match field {
            EffectField::On if (0..=1).contains(&value) =>
                Some((SWITCHES + self.switch_offset() as u32, vec![value as u8])),
            EffectField::Type if self.types(mode).iter().any(|(code, _)| i16::from(*code) == value) =>
                Some((self.address(), vec![value as u8])),
            EffectField::Knob(i) => {
                let knob = self.knobs().get(i as usize)?;
                (knob.min..=knob.max).contains(&value)
                    .then(|| (self.address() + u32::from(knob.off), knob.encode(value)))
            }
            _ => None,
        }
    }

    fn read_field(self, patch: &CurrentPatch, field: EffectField) -> Option<(&[u8], Option<&'static ParamDef>)> {
        let block: &[u8] = match self {
            Self::Booster => &patch.booster,
            Self::Delay1 => &patch.delay1,
            Self::Delay2 => &patch.delay2,
            Self::Reverb => &patch.reverb,
        };
        match field {
            EffectField::On => Some((&patch.switches[self.switch_offset()..], None)),
            EffectField::Type => Some((block, None)),
            EffectField::Knob(i) => {
                let spec = self.knobs().get(i as usize)?;
                Some((&block[spec.off as usize..], Some(spec)))
            }
        }
    }

    pub(super) fn set_value(self, patch: &mut CurrentPatch, address: u32, bytes: &[u8]) {
        if address < self.address() {
            patch.switches[self.switch_offset()] = bytes[0];
            return;
        }
        let block: &mut [u8] = match self {
            Self::Booster => &mut patch.booster,
            Self::Delay1 => &mut patch.delay1,
            Self::Delay2 => &mut patch.delay2,
            Self::Reverb => &mut patch.reverb,
        };
        let off = (address - self.address()) as usize;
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
const BASS_BOOSTERS: &[(u8, &str)] = &[
    (0, "Blues OD"), (1, "Natural"), (2, "GUV DS"), (3, "Metal Zone"), (4, "Muff Fuzz"),
    (5, "Booster"), (6, "Bass OD"), (8, "Bass DS"), (9, "Bass MT"), (10, "Bass Fuzz"),
    (11, "Bass Driver"), (12, "HiBand Driver"), (13, "Bass DI"),
];
const DELAYS: &[(u8, &str)] = &[
    (0, "Digital"), (1, "Pan"), (2, "Stereo"), (3, "Analog"),
    (4, "Tape Echo"), (5, "Reverse"), (6, "Modulate"), (7, "SDE-3000"),
];
const REVERBS: &[(u8, &str)] = &[(0, "Plate"), (1, "Room"), (2, "Hall"), (3, "Spring"), (4, "Modulate")];

const fn param(name: &'static str, off: u16, kind: ParamKind, min: i16, max: i16, ofs: i16) -> ParamDef {
    ParamDef { name, off, kind, min, max, ofs, idx: off, init: min, prm: "", labels: &[] }
}
const fn knob(name: &'static str, off: u16, max: i16) -> ParamDef {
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
