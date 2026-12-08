//! Effect algorithms and wire offsets shared by the GO's MOD and FX blocks.
//! Reference: FXFloorBoard KATANA:GO Qt 6.9 MIDI table and BOSS parameter guide.
use katana_core::map::{ParamDef, ParamKind};
use super::Mode;
use super::effects::{knob, param};

pub(super) fn types(mode: Mode) -> &'static [(u8, &'static str)] {
    match mode {
        Mode::Guitar => GUITAR_TYPES,
        Mode::Bass => BASS_TYPES,
    }
}

pub(super) fn parameters(mode: Mode, code: u8) -> &'static [ParamDef] {
    let (types, parameters) = match mode {
        Mode::Guitar => (GUITAR_TYPES, GUITAR_PARAMETERS),
        Mode::Bass => (BASS_TYPES, BASS_PARAMETERS),
    };
    types.iter().position(|&(value, _)| value == code).map_or(&[], |index| parameters[index])
}

// For these GO-only definitions, prm carries the display unit or formatting hint.
const fn range(name: &'static str, off: u16, min: i16, max: i16, unit: &'static str) -> ParamDef {
    ParamDef { prm: unit, ..param(name, off, ParamKind::I7, min, max, -min) }
}

const fn time(name: &'static str, off: u16, min: i16, max: i16) -> ParamDef {
    ParamDef { prm: "ms", ..param(name, off, ParamKind::N4, min, max, 0) }
}

const fn choice(name: &'static str, off: u16, labels: &'static [(i16, &'static str)]) -> ParamDef {
    ParamDef { labels, ..param(name, off, ParamKind::I7, labels[0].0, labels[labels.len() - 1].0, 0) }
}

const GUITAR_TYPES: &[(u8, &str)] = &[
    (0, "Chorus"),
    (1, "Flanger"),
    (2, "Phaser"),
    (3, "Uni-V"),
    (4, "Tremolo"),
    (5, "Vibrato"),
    (6, "Rotary"),
    (7, "Ring Modulator"),
    (8, "Slow Gear"),
    (9, "Slicer"),
    (10, "Compressor"),
    (11, "Limiter"),
    (12, "T. Wah"),
    (13, "Auto Wah"),
    (14, "Graphic EQ"),
    (15, "Parametric EQ"),
    (16, "Guitar Sim"),
    (17, "Acoustic Guitar Sim"),
    (18, "Acoustic Processor"),
    (19, "Wave Synth"),
    (20, "Octave"),
    (21, "Heavy Octave"),
    (22, "Pitch Shifter"),
    (23, "Harmonist"),
    (24, "Humanizer"),
    (25, "Phaser 90E"),
    (26, "Flanger 117E"),
    (27, "DC-30"),
];
const GUITAR_PARAMETERS: &[&[ParamDef]] = &[
    CHORUS, FLANGER, PHASER, UNI_V, TREMOLO, VIBRATO, ROTARY, RING_MODULATOR, SLOW_GEAR, SLICER,
    COMPRESSOR, LIMITER, TOUCH_WAH, AUTO_WAH, GRAPHIC_EQ, PARAMETRIC_EQ, GUITAR_SIM,
    ACOUSTIC_GUITAR_SIM, ACOUSTIC_PROCESSOR, WAVE_SYNTH, OCTAVE, HEAVY_OCTAVE, PITCH_SHIFTER,
    HARMONIST, HUMANIZER, PHASER_90E, FLANGER_117E, DC_30,
];

// Bass shares the wire codes for common effects and uses 28–33 for its
// additional effects. The compact Bass menu numbers are separate.
const BASS_TYPES: &[(u8, &str)] = &[
    (0, "Chorus"),
    (1, "Flanger"),
    (2, "Phaser"),
    (3, "Uni-V"),
    (4, "Tremolo"),
    (5, "Vibrato"),
    (6, "Rotary"),
    (7, "Ring Modulator"),
    (8, "Slow Gear"),
    (9, "Slicer"),
    (13, "Auto Wah"),
    (14, "Graphic EQ"),
    (15, "Parametric EQ"),
    (21, "Heavy Octave"),
    (22, "Pitch Shifter"),
    (23, "Harmonist"),
    (24, "Humanizer"),
    (28, "Enhancer"),
    (29, "Bass Simulator"),
    (30, "Defretter"),
    (31, "Octave"),
    (32, "Bass T. Wah"),
    (33, "Bass Synth"),
];
const BASS_PARAMETERS: &[&[ParamDef]] = &[
    CHORUS, FLANGER, PHASER, UNI_V, TREMOLO, VIBRATO, ROTARY, RING_MODULATOR, SLOW_GEAR, SLICER,
    AUTO_WAH, GRAPHIC_EQ, PARAMETRIC_EQ, HEAVY_OCTAVE, PITCH_SHIFTER, HARMONIST, HUMANIZER,
    ENHANCER, BASS_SIMULATOR, DEFRETTER, BASS_OCTAVE, BASS_TOUCH_WAH, BASS_SYNTH,
];

const CHORUS: &[ParamDef] = &[
    choice("Crossover", 0, CROSSOVER),
    knob("Low Rate", 1, 100),
    knob("Low Depth", 2, 100),
    range("Low Pre-Delay", 3, 0, 80, "half-ms"),
    knob("Low Level", 4, 100),
    knob("High Rate", 5, 100),
    knob("High Depth", 6, 100),
    range("High Pre-Delay", 7, 0, 80, "half-ms"),
    knob("High Level", 8, 100),
    knob("Direct Mix", 9, 100),
];

const FLANGER: &[ParamDef] = &[
    knob("Rate", 10, 100),
    knob("Depth", 11, 100),
    knob("Manual", 12, 100),
    knob("Resonance", 13, 100),
    choice("Low Cut", 14, FLANGER_LOW_CUT),
    knob("Effect Level", 15, 100),
    knob("Direct Mix", 16, 100),
];

const PHASER: &[ParamDef] = &[
    choice("Stages", 17, PHASER_STAGES),
    knob("Rate", 18, 100),
    knob("Depth", 19, 100),
    knob("Manual", 20, 100),
    knob("Resonance", 21, 100),
    range("Step Rate", 22, -1, 100, "step"),
    knob("Effect Level", 23, 100),
    knob("Direct Mix", 24, 100),
];

const UNI_V: &[ParamDef] = &[
    knob("Rate", 25, 100),
    knob("Depth", 26, 100),
    knob("Effect Level", 27, 100),
];

const TREMOLO: &[ParamDef] = &[
    knob("Shape", 28, 100),
    knob("Rate", 29, 100),
    knob("Depth", 30, 100),
    knob("Level", 31, 100),
];

const VIBRATO: &[ParamDef] = &[
    knob("Rate", 32, 100),
    knob("Depth", 33, 100),
    knob("Level", 34, 100),
];

const ROTARY: &[ParamDef] = &[
    knob("Rate", 35, 100),
    knob("Depth", 36, 100),
    knob("Level", 37, 100),
];

const RING_MODULATOR: &[ParamDef] = &[
    choice("Mode", 38, RING_MODE),
    knob("Frequency", 39, 100),
    knob("Effect Level", 40, 100),
    knob("Direct Mix", 41, 100),
];

const SLOW_GEAR: &[ParamDef] = &[
    knob("Sensitivity", 42, 100),
    knob("Rise Time", 43, 100),
    knob("Level", 44, 100),
];

const SLICER: &[ParamDef] = &[
    choice("Pattern", 45, SLICER_PATTERNS),
    knob("Rate", 46, 100),
    knob("Trigger Sensitivity", 47, 100),
    knob("Effect Level", 48, 100),
    knob("Direct Mix", 49, 100),
];

const COMPRESSOR: &[ParamDef] = &[
    choice("Compressor Model", 50, COMPRESSORS),
    knob("Sustain", 51, 100),
    knob("Attack", 52, 100),
    range("Tone", 53, -50, 50, ""),
    knob("Effect Level", 54, 100),
];

const LIMITER: &[ParamDef] = &[
    choice("Limiter Model", 55, LIMITERS),
    knob("Attack", 56, 100),
    knob("Threshold", 57, 100),
    choice("Ratio", 58, LIMITER_RATIOS),
    knob("Release", 59, 100),
    knob("Effect Level", 60, 100),
];

const TOUCH_WAH: &[ParamDef] = &[
    choice("Mode", 61, WAH_FILTERS),
    choice("Polarity", 62, WAH_POLARITY),
    knob("Sensitivity", 63, 100),
    knob("Frequency", 64, 100),
    knob("Peak", 65, 100),
    knob("Direct Mix", 66, 100),
    knob("Effect Level", 67, 100),
];

const AUTO_WAH: &[ParamDef] = &[
    choice("Mode", 68, WAH_FILTERS),
    knob("Frequency", 69, 100),
    knob("Peak", 70, 100),
    knob("Rate", 71, 100),
    knob("Depth", 72, 100),
    knob("Direct Mix", 73, 100),
    knob("Effect Level", 74, 100),
];

const GRAPHIC_EQ: &[ParamDef] = &[
    range("31 Hz", 75, -20, 20, "dB"),
    range("62 Hz", 76, -20, 20, "dB"),
    range("125 Hz", 77, -20, 20, "dB"),
    range("250 Hz", 78, -20, 20, "dB"),
    range("500 Hz", 79, -20, 20, "dB"),
    range("1 kHz", 80, -20, 20, "dB"),
    range("2 kHz", 81, -20, 20, "dB"),
    range("4 kHz", 82, -20, 20, "dB"),
    range("8 kHz", 83, -20, 20, "dB"),
    range("16 kHz", 84, -20, 20, "dB"),
    range("Level", 85, -20, 20, "dB"),
];

const PARAMETRIC_EQ: &[ParamDef] = &[
    choice("Low Cut", 86, EQ_LOW_CUT),
    range("Lo Gain", 87, -20, 20, "dB"),
    choice("Low Mid Frequency", 88, MID_FREQUENCIES),
    choice("Lo Mid Q", 89, MID_Q),
    range("Lo Mid Gain", 90, -20, 20, "dB"),
    choice("High Mid Frequency", 91, MID_FREQUENCIES),
    choice("Hi Mid Q", 92, MID_Q),
    range("Hi Mid Gain", 93, -20, 20, "dB"),
    range("Hi Gain", 94, -20, 20, "dB"),
    choice("High Cut", 95, EQ_HIGH_CUT),
    range("Level", 96, -20, 20, "dB"),
];

const GUITAR_SIM: &[ParamDef] = &[
    choice("Type", 97, GUITAR_SIM_TYPES),
    range("Low", 98, -50, 50, ""),
    range("High", 99, -50, 50, ""),
    knob("Effect Level", 100, 100),
    knob("Body", 101, 100),
];

const ACOUSTIC_GUITAR_SIM: &[ParamDef] = &[
    range("High", 102, -50, 50, ""),
    knob("Body", 103, 100),
    range("Low", 104, -50, 50, ""),
    knob("Level", 105, 100),
];

const ACOUSTIC_PROCESSOR: &[ParamDef] = &[
    choice("Type", 106, ACOUSTIC_TYPES),
    range("Bass", 107, -50, 50, ""),
    range("Middle", 108, -50, 50, ""),
    choice("Mid Frequency", 109, ACOUSTIC_MID_FREQUENCIES),
    range("Treble", 110, -50, 50, ""),
    range("Presence", 111, -50, 50, ""),
    knob("Effect Level", 112, 100),
];

const WAVE_SYNTH: &[ParamDef] = &[
    choice("Wave", 113, WAVEFORMS),
    knob("Cutoff Frequency", 114, 100),
    knob("Resonance", 115, 100),
    knob("Filter Sensitivity", 116, 100),
    knob("Filter Decay", 117, 100),
    knob("Filter Depth", 118, 100),
    knob("Effect Level", 119, 100),
    knob("Direct Mix", 120, 100),
];

const OCTAVE: &[ParamDef] = &[
    choice("Range", 121, OCTAVE_RANGES),
    knob("Octave", 122, 100),
    knob("Direct Mix", 123, 100),
];

const HEAVY_OCTAVE: &[ParamDef] = &[
    knob("Octave -1", 124, 100),
    knob("Octave -2", 125, 100),
    knob("Direct Mix", 126, 100),
];

const PITCH_SHIFTER: &[ParamDef] = &[
    choice("Voice", 127, PITCH_SHIFTER_VOICES),
    choice("Voice 1 Mode", 128, PITCH_MODES),
    range("Voice 1 Pitch", 129, -24, 24, ""),
    range("Voice 1 Fine", 130, -50, 50, ""),
    time("Voice 1 Pre-Delay", 131, 0, 300),
    knob("Voice 1 Level", 135, 100),
    choice("Voice 2 Mode", 136, PITCH_MODES),
    range("Voice 2 Pitch", 137, -24, 24, ""),
    range("Voice 2 Fine", 138, -50, 50, ""),
    time("Voice 2 Pre-Delay", 139, 0, 300),
    knob("Voice 2 Level", 143, 100),
    knob("Feedback", 144, 100),
    knob("Direct Mix", 145, 100),
];

const HARMONIST: &[ParamDef] = &[
    choice("Voice", 146, HARMONIST_VOICES),
    choice("Voice 1 Harmony", 147, HARMONIES),
    time("Voice 1 Pre-Delay", 148, 0, 300),
    knob("Voice 1 Level", 152, 100),
    choice("Voice 2 Harmony", 153, HARMONIES),
    time("Voice 2 Pre-Delay", 154, 0, 300),
    knob("Voice 2 Level", 158, 100),
    knob("Feedback", 159, 100),
    knob("Direct Mix", 160, 100),
    range("Voice 1 User Scale C", 161, -24, 24, ""),
    range("Voice 1 User Scale D flat", 162, -24, 24, ""),
    range("Voice 1 User Scale D", 163, -24, 24, ""),
    range("Voice 1 User Scale E flat", 164, -24, 24, ""),
    range("Voice 1 User Scale E", 165, -24, 24, ""),
    range("Voice 1 User Scale F", 166, -24, 24, ""),
    range("Voice 1 User Scale F#", 167, -24, 24, ""),
    range("Voice 1 User Scale G", 168, -24, 24, ""),
    range("Voice 1 User Scale A flat", 169, -24, 24, ""),
    range("Voice 1 User Scale A", 170, -24, 24, ""),
    range("Voice 1 User Scale B flat", 171, -24, 24, ""),
    range("Voice 1 User Scale B", 172, -24, 24, ""),
    range("Voice 2 User Scale C", 173, -24, 24, ""),
    range("Voice 2 User Scale D flat", 174, -24, 24, ""),
    range("Voice 2 User Scale D", 175, -24, 24, ""),
    range("Voice 2 User Scale E flat", 176, -24, 24, ""),
    range("Voice 2 User Scale E", 177, -24, 24, ""),
    range("Voice 2 User Scale F", 178, -24, 24, ""),
    range("Voice 2 User Scale F#", 179, -24, 24, ""),
    range("Voice 2 User Scale G", 180, -24, 24, ""),
    range("Voice 2 User Scale A flat", 181, -24, 24, ""),
    range("Voice 2 User Scale A", 182, -24, 24, ""),
    range("Voice 2 User Scale B flat", 183, -24, 24, ""),
    range("Voice 2 User Scale B", 184, -24, 24, ""),
];

const HUMANIZER: &[ParamDef] = &[
    choice("Mode", 185, HUMANIZER_MODES),
    choice("Vowel 1", 186, VOWELS),
    choice("Vowel 2", 187, VOWELS),
    knob("Sensitivity", 188, 100),
    knob("Rate", 189, 100),
    knob("Depth", 190, 100),
    knob("Manual", 191, 100),
    knob("Effect Level", 192, 100),
];

const PHASER_90E: &[ParamDef] = &[
    choice("Script", 193, ON_OFF),
    knob("Speed", 194, 100),
];

const FLANGER_117E: &[ParamDef] = &[
    knob("Manual", 195, 100),
    knob("Width", 196, 100),
    knob("Speed", 197, 100),
    knob("Regeneration", 198, 100),
];

const DC_30: &[ParamDef] = &[
    choice("Selector", 199, DC30_MODES),
    knob("Input", 200, 100),
    knob("Chorus Intensity", 201, 100),
    time("Repeat Rate", 202, 40, 600),
    knob("Echo Intensity", 206, 100),
    knob("Echo Volume", 207, 100),
    knob("Tone", 208, 100),
    choice("Output Select", 209, DC30_OUTPUTS),
];

const ENHANCER: &[ParamDef] = &[
    knob("Sensitivity", 210, 100),
    knob("Low Level", 211, 100),
    choice("Low Freq", 212, ENHANCER_LOW_FREQUENCIES),
    knob("High Level", 213, 100),
    choice("High Freq", 214, ENHANCER_HIGH_FREQUENCIES),
];

const BASS_SIMULATOR: &[ParamDef] = &[
    choice("Type", 215, GUITAR_SIM_TYPES),
    range("Low", 216, -50, 50, ""),
    range("High", 217, -50, 50, ""),
    knob("Effect Level", 218, 100),
    knob("Body", 219, 100),
];

const DEFRETTER: &[ParamDef] = &[
    knob("Sensitivity", 220, 100),
    knob("Attack", 221, 100),
    knob("Depth", 222, 100),
    range("Resonance", 223, -50, 50, ""),
    range("Tone", 224, -50, 50, ""),
    knob("Effect Level", 225, 100),
    knob("Direct Mix", 226, 100),
];

const BASS_OCTAVE: &[ParamDef] = &[
    knob("Octave -1", 227, 100),
    knob("Octave -2", 228, 100),
    knob("Direct Mix", 229, 100),
];

const BASS_TOUCH_WAH: &[ParamDef] = &[
    choice("Mode", 230, WAH_FILTERS),
    choice("Polarity", 231, WAH_POLARITY),
    knob("Sensitivity", 232, 100),
    knob("Frequency", 233, 100),
    knob("Peak", 234, 100),
    knob("Direct Mix", 235, 100),
    knob("Effect Level", 236, 100),
];

const BASS_SYNTH: &[ParamDef] = &[
    choice("Wave", 237, WAVEFORMS),
    knob("Cutoff Frequency", 238, 100),
    knob("Resonance", 239, 100),
    knob("Filter Sensitivity", 240, 100),
    knob("Filter Decay", 241, 100),
    knob("Filter Depth", 242, 100),
    knob("Effect Level", 243, 100),
    knob("Direct Mix", 244, 100),
];

const CROSSOVER: &[(i16, &str)] = &[
    (0, "100Hz"), (1, "125Hz"), (2, "160Hz"), (3, "200Hz"), (4, "250Hz"), (5, "315Hz"),
    (6, "400Hz"), (7, "500Hz"), (8, "630Hz"), (9, "800Hz"), (10, "1.00kHz"), (11, "1.25kHz"),
    (12, "1.60kHz"), (13, "2.00kHz"), (14, "2.50kHz"), (15, "3.15kHz"), (16, "4.00kHz"),
];

const FLANGER_LOW_CUT: &[(i16, &str)] = &[
    (0, "FLAT"), (1, "55.0Hz"), (2, "110Hz"), (3, "165Hz"), (4, "200Hz"), (5, "280Hz"),
    (6, "340Hz"), (7, "400Hz"), (8, "500Hz"), (9, "630Hz"), (10, "800Hz"),
];

const PHASER_STAGES: &[(i16, &str)] = &[
    (0, "4 stage"), (1, "8 stage"), (2, "12 stage"), (3, "Bi-Phase"),
];

const RING_MODE: &[(i16, &str)] = &[
    (0, "Normal"), (1, "Intelligent"),
];

const SLICER_PATTERNS: &[(i16, &str)] = &[
    (0, "P1"), (1, "P2"), (2, "P3"), (3, "P4"), (4, "P5"), (5, "P6"), (6, "P7"), (7, "P8"),
    (8, "P9"), (9, "P10"), (10, "P11"), (11, "P12"), (12, "P13"), (13, "P14"), (14, "P15"),
    (15, "P16"), (16, "P17"), (17, "P18"), (18, "P19"), (19, "P20"),
];

const COMPRESSORS: &[(i16, &str)] = &[
    (0, "BOSS Comp"), (1, "Hi Band"), (2, "Light"), (3, "MXR DynaComp"), (4, "Orange Squeezer"),
    (5, "Fat"), (6, "Mild"),
];

const LIMITERS: &[(i16, &str)] = &[
    (0, "BOSS Limiter"), (1, "Rack 160D"), (2, "Vtg Rack U"),
];

const LIMITER_RATIOS: &[(i16, &str)] = &[
    (0, "1:1"), (1, "1.2:1"), (2, "1.4:1"), (3, "1.6:1"), (4, "1.8:1"), (5, "2:1"), (6, "2.3:1"),
    (7, "2.6:1"), (8, "3:1"), (9, "3.5:1"), (10, "4:1"), (11, "5:1"), (12, "6:1"), (13, "8:1"),
    (14, "10:1"), (15, "12:1"), (16, "20:1"), (17, "oo:1"),
];

const WAH_FILTERS: &[(i16, &str)] = &[
    (0, "LPF"), (1, "BPF"),
];

const WAH_POLARITY: &[(i16, &str)] = &[
    (0, "Down"), (1, "Up"),
];

const EQ_LOW_CUT: &[(i16, &str)] = &[
    (0, "FLAT"), (1, "20.0Hz"), (2, "25.0Hz"), (3, "31.5Hz"), (4, "40.0Hz"), (5, "50.0Hz"),
    (6, "63.0Hz"), (7, "80.0Hz"), (8, "100Hz"), (9, "125Hz"), (10, "160Hz"), (11, "200Hz"),
    (12, "250Hz"), (13, "315Hz"), (14, "400Hz"), (15, "500Hz"), (16, "630Hz"), (17, "800Hz"),
];

const MID_FREQUENCIES: &[(i16, &str)] = &[
    (0, "20.0Hz"), (1, "25.0Hz"), (2, "31.5Hz"), (3, "40.0Hz"), (4, "50.0Hz"), (5, "63.0Hz"),
    (6, "80.0Hz"), (7, "100Hz"), (8, "125Hz"), (9, "160Hz"), (10, "200Hz"), (11, "250Hz"),
    (12, "315Hz"), (13, "400Hz"), (14, "500Hz"), (15, "630Hz"), (16, "800Hz"), (17, "1.00k"),
    (18, "1.25k"), (19, "1.60k"), (20, "2.00k"), (21, "2.50k"), (22, "3.15k"), (23, "4.00k"),
    (24, "5.00k"), (25, "6.30k"), (26, "8.00k"), (27, "10.0k"),
];

const MID_Q: &[(i16, &str)] = &[
    (0, "0.5"), (1, "1"), (2, "2"), (3, "4"), (4, "8"), (5, "16"),
];

const EQ_HIGH_CUT: &[(i16, &str)] = &[
    (0, "630Hz"), (1, "800Hz"), (2, "1.00k"), (3, "1.25k"), (4, "1.60k"), (5, "2.00k"),
    (6, "2.50k"), (7, "3.15k"), (8, "4.00k"), (9, "5.00k"), (10, "6.00k"), (11, "8.00k"),
    (12, "10.0k"), (13, "12.5k"), (14, "FLAT"),
];

const GUITAR_SIM_TYPES: &[(i16, &str)] = &[
    (0, "S->H"), (1, "H->S"), (2, "H->HF"), (3, "S->Hollow"), (4, "H->Hollow"), (5, "S->AC"),
    (6, "H->AC"), (7, "P->AC"),
];

const ACOUSTIC_TYPES: &[(i16, &str)] = &[
    (0, "Small"), (1, "Medium"), (2, "Bright"), (3, "Power"),
];

const ACOUSTIC_MID_FREQUENCIES: &[(i16, &str)] = &[
    (0, "20.0Hz"), (1, "25.0Hz"), (2, "31.5Hz"), (3, "40.0Hz"), (4, "50.0Hz"), (5, "63.0Hz"),
    (6, "80.0Hz"), (7, "100Hz"), (8, "125Hz"), (9, "160Hz"), (10, "200Hz"), (11, "250Hz"),
    (12, "315Hz"), (13, "400Hz"), (14, "500Hz"), (15, "630Hz"), (16, "800Hz"), (17, "1.00kHz"),
    (18, "1.25kHz"), (19, "1.60kHz"), (20, "2.00kHz"), (21, "2.50kHz"), (22, "3.15kHz"),
    (23, "4.00kHz"), (24, "5.00kHz"), (25, "6.30kHz"), (26, "8.00kHz"), (27, "10.0kHz"),
];

const WAVEFORMS: &[(i16, &str)] = &[
    (0, "SAW"), (1, "SQUARE"),
];

const OCTAVE_RANGES: &[(i16, &str)] = &[
    (0, "1"), (1, "2"), (2, "3"), (3, "4"),
];

const PITCH_SHIFTER_VOICES: &[(i16, &str)] = &[
    (0, "1-Voice"), (1, "2-Mono"),
];

const PITCH_MODES: &[(i16, &str)] = &[
    (0, "Fast"), (1, "Medium"), (2, "Slow"), (3, "Mono"),
];

const HARMONIST_VOICES: &[(i16, &str)] = &[
    (0, "1-Voice"), (1, "2-Voice"),
];

const HARMONIES: &[(i16, &str)] = &[
    (0, "-2oct"), (1, "-14th"), (2, "-13th"), (3, "-12th"), (4, "-11th"), (5, "-10th"),
    (6, "-9th"), (7, "-1oct"), (8, "-7th"), (9, "-6th"), (10, "-5th"), (11, "-4th"),
    (12, "-3rd"), (13, "-2nd"), (14, "Unison"), (15, "+2nd"), (16, "+3rd"), (17, "+4th"),
    (18, "+5th"), (19, "+6th"), (20, "+7th"), (21, "+1oct"), (22, "+9th"), (23, "+10th"),
    (24, "+11th"), (25, "+12th"), (26, "+13th"), (27, "+14th"), (28, "+2oct"), (29, "User"),
];

const HUMANIZER_MODES: &[(i16, &str)] = &[
    (0, "Picking"), (1, "Auto"),
];

const VOWELS: &[(i16, &str)] = &[
    (0, "A"), (1, "E"), (2, "I"), (3, "O"), (4, "U"),
];

const ON_OFF: &[(i16, &str)] = &[
    (0, "Off"), (1, "On"),
];

const DC30_MODES: &[(i16, &str)] = &[
    (0, "Chorus"), (1, "Echo"),
];

const DC30_OUTPUTS: &[(i16, &str)] = &[
    (0, "D+E"), (1, "D/E"),
];

const ENHANCER_LOW_FREQUENCIES: &[(i16, &str)] = &[
    (0, "630Hz"), (1, "800Hz"), (2, "1.00k"), (3, "1.25k"), (4, "1.60k"), (5, "2.00k"),
    (6, "2.50k"),
];

const ENHANCER_HIGH_FREQUENCIES: &[(i16, &str)] = &[
    (0, "1.60k"), (1, "2.00k"), (2, "2.50k"), (3, "3.15k"), (4, "4.00k"), (5, "5.00k"),
    (6, "6.00k"), (7, "8.00k"), (8, "10.0k"), (9, "12.5k"), (10, "FLAT"),
];
