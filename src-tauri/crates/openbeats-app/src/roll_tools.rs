//! Piano roll tool windows: each tool's controls, grouped into sections
//! the way the window shows them, and the transform those controls drive.
//!
//! A window keeps the notes as they were when it opened and re-runs
//! [`apply`] on them after every change, so the roll previews the result
//! live; Accept keeps it as one undo step, closing the window restores the
//! original notes.

use std::collections::HashMap;

use crate::model::{uid, Note};
use crate::note_tools::{self as nt, Ids, Rng, SCALES};

const MIN_LEN: f64 = 0.25;
pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
/// Grid choices in steps (a step is a 16th note).
const GRIDS: [f64; 6] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0];
const GRID_NAMES: &[&str] = &["1/32", "1/16", "1/8", "1/4", "1/2", "Bar"];
const SCALE_NAMES: &[&str] = &["Off", "Minor", "Major", "Dorian", "Pentatonic", "Harmonic"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Quantize,
    Chop,
    Arp,
    Strum,
    Flam,
    Fit,
    Dice,
    Riff,
    Levels,
    Lfo,
    Articulate,
    Thin,
    Mirror,
}

impl Tool {
    pub const ALL: [Tool; 13] = [
        Tool::Quantize,
        Tool::Chop,
        Tool::Arp,
        Tool::Strum,
        Tool::Flam,
        Tool::Fit,
        Tool::Dice,
        Tool::Riff,
        Tool::Levels,
        Tool::Lfo,
        Tool::Articulate,
        Tool::Thin,
        Tool::Mirror,
    ];
}

/// How a knob shows its value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    /// 0..1 shown as a percentage.
    Pct,
    /// Signed -1..1 shown as a percentage.
    Signed,
    /// Steps (16ths).
    Steps,
    /// Signed steps.
    SignedSteps,
    Int,
    Octaves,
    /// A MIDI note shown by name.
    Note,
    /// Cycles across the notes.
    Cycles,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Knob {
        min: f64,
        max: f64,
        unit: Unit,
    },
    /// An on/off switch with a light.
    Switch,
    /// The section's on/off light, drawn in its header.
    Light,
    /// One of several named options.
    Choice(&'static [&'static str]),
    /// A random seed with back/forward arrows.
    Seed,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub key: &'static str,
    pub label: &'static str,
    pub section: &'static str,
    pub kind: Kind,
    pub default: f64,
}

pub type Values = HashMap<&'static str, f64>;

#[derive(Clone, Debug)]
pub struct Spec {
    pub tool: Tool,
    pub title: &'static str,
    /// Makes new notes (replacing the ones it works on) rather than changing them.
    pub generates: bool,
    /// Draws the keyboard range picker (keys `low` and `high`).
    pub keyboard: bool,
    pub params: Vec<Param>,
    pub presets: Presets,
}

/// What a tool knows about the roll it works in.
#[derive(Clone, Copy, Debug)]
pub struct Ctx<'a> {
    pub root: i32,
    pub scale: usize,
    pub intervals: &'a [u8],
    /// The pattern's length in steps.
    pub steps: f64,
}

fn knob(
    key: &'static str,
    label: &'static str,
    section: &'static str,
    min: f64,
    max: f64,
    unit: Unit,
    default: f64,
) -> Param {
    Param {
        key,
        label,
        section,
        kind: Kind::Knob { min, max, unit },
        default,
    }
}
fn switch(key: &'static str, label: &'static str, section: &'static str, default: bool) -> Param {
    Param {
        key,
        label,
        section,
        kind: Kind::Switch,
        default: if default { 1.0 } else { 0.0 },
    }
}
fn light(key: &'static str, section: &'static str, default: bool) -> Param {
    Param {
        key,
        label: section,
        section,
        kind: Kind::Light,
        default: if default { 1.0 } else { 0.0 },
    }
}
fn choice(
    key: &'static str,
    label: &'static str,
    section: &'static str,
    options: &'static [&'static str],
    default: usize,
) -> Param {
    Param {
        key,
        label,
        section,
        kind: Kind::Choice(options),
        default: default as f64,
    }
}
fn seed(key: &'static str, section: &'static str) -> Param {
    Param {
        key,
        label: "Seed",
        section,
        kind: Kind::Seed,
        default: 1.0,
    }
}

type Presets = Vec<(&'static str, Vec<(&'static str, f64)>)>;
type SpecParts = (&'static str, bool, bool, Vec<Param>, Presets);

pub fn spec(tool: Tool) -> Spec {
    let (title, generates, keyboard, params, presets): SpecParts = match tool {
        Tool::Quantize => (
            "Quantizer",
            false,
            false,
            vec![
                choice("grid", "Grid", "Grid", GRID_NAMES, 1),
                knob("start", "Start time", "Strength", 0.0, 1.0, Unit::Pct, 1.0),
                knob("sens", "Sensitivity", "Strength", 0.0, 1.0, Unit::Pct, 1.0),
                knob("dur", "Duration", "Strength", 0.0, 1.0, Unit::Pct, 0.0),
                choice(
                    "mode",
                    "Ends",
                    "Strength",
                    &[
                        "Leave duration",
                        "Leave end time",
                        "Quantize duration",
                        "Quantize end time",
                    ],
                    0,
                ),
            ],
            vec![
                (
                    "Full",
                    vec![("start", 1.0), ("sens", 1.0), ("dur", 0.0), ("mode", 0.0)],
                ),
                (
                    "Gentle",
                    vec![("start", 0.5), ("sens", 1.0), ("dur", 0.0), ("mode", 0.0)],
                ),
                (
                    "Starts and ends",
                    vec![("start", 1.0), ("sens", 1.0), ("dur", 1.0), ("mode", 3.0)],
                ),
                (
                    "Only near the grid",
                    vec![("start", 1.0), ("sens", 0.3), ("dur", 0.0), ("mode", 0.0)],
                ),
            ],
        ),
        Tool::Chop => (
            "Chopper",
            false,
            false,
            vec![
                choice(
                    "pattern",
                    "Pattern",
                    "Pattern",
                    &["Even", "Long, short", "Short, long", "Triplets", "Stutter"],
                    0,
                ),
                choice("size", "Size", "Options", GRID_NAMES, 1),
                knob("decay", "Decay", "Options", 0.0, 1.0, Unit::Pct, 0.0),
                switch("absolute", "Absolute pattern", "Options", true),
            ],
            vec![
                (
                    "Sixteenths",
                    vec![("pattern", 0.0), ("size", 1.0), ("decay", 0.0)],
                ),
                (
                    "Gallop",
                    vec![("pattern", 1.0), ("size", 2.0), ("decay", 0.1)],
                ),
                (
                    "Triplet roll",
                    vec![("pattern", 3.0), ("size", 2.0), ("decay", 0.25)],
                ),
                (
                    "Stutter",
                    vec![("pattern", 4.0), ("size", 1.0), ("decay", 0.0)],
                ),
            ],
        ),
        Tool::Arp => (
            "Arpeggiator",
            false,
            false,
            vec![
                choice(
                    "pattern",
                    "Pattern",
                    "Pattern",
                    &["Up", "Down", "Up and down", "Down and up"],
                    0,
                ),
                choice("rate", "Time", "Options", GRID_NAMES, 1),
                knob("range", "Range", "Options", 1.0, 4.0, Unit::Octaves, 1.0),
                choice(
                    "range_mode",
                    "Range pattern",
                    "Options",
                    &["Normal", "Flip", "Alternate"],
                    0,
                ),
                knob("gate", "Gate", "Options", 0.1, 1.0, Unit::Pct, 1.0),
            ],
            vec![
                (
                    "Up, one octave",
                    vec![("pattern", 0.0), ("range", 1.0), ("gate", 1.0)],
                ),
                (
                    "Up, two octaves",
                    vec![("pattern", 0.0), ("range", 2.0), ("gate", 0.9)],
                ),
                (
                    "Bouncing",
                    vec![
                        ("pattern", 2.0),
                        ("range", 2.0),
                        ("range_mode", 2.0),
                        ("gate", 0.6),
                    ],
                ),
                (
                    "Falling",
                    vec![
                        ("pattern", 1.0),
                        ("range", 2.0),
                        ("range_mode", 1.0),
                        ("gate", 0.8),
                    ],
                ),
            ],
        ),
        Tool::Strum => (
            "Strum",
            false,
            false,
            vec![
                knob("time", "Time", "Start", -4.0, 4.0, Unit::SignedSteps, 0.5),
                knob("tension", "Tension", "Start", -1.0, 1.0, Unit::Signed, 0.0),
                knob("vel", "Velocity", "Start", -1.0, 1.0, Unit::Signed, 0.0),
                knob(
                    "vel_tension",
                    "Tension",
                    "Start",
                    -1.0,
                    1.0,
                    Unit::Signed,
                    0.0,
                ),
                switch("preserve", "Preserve end", "Start", true),
                light("end_on", "End", false),
                knob("end", "Time", "End", -4.0, 4.0, Unit::SignedSteps, 0.0),
                knob(
                    "end_tension",
                    "Tension",
                    "End",
                    -1.0,
                    1.0,
                    Unit::Signed,
                    0.0,
                ),
                switch("alternate", "Alternate direction", "Misc", false),
            ],
            vec![
                (
                    "Soft strum",
                    vec![("time", 0.5), ("tension", 0.0), ("vel", 0.15)],
                ),
                (
                    "Slow harp",
                    vec![("time", 2.0), ("tension", 0.4), ("vel", 0.0)],
                ),
                (
                    "Guitar up and down",
                    vec![("time", 0.75), ("alternate", 1.0), ("vel", 0.2)],
                ),
                ("Falling", vec![("time", -1.0), ("tension", -0.3)]),
            ],
        ),
        Tool::Flam => (
            "Flam",
            false,
            false,
            vec![
                knob("time", "Time", "Options", 0.05, 2.0, Unit::Steps, 0.25),
                knob("vel", "Velocity", "Options", 0.0, 1.0, Unit::Pct, 0.55),
                knob("strokes", "Strokes", "Options", 1.0, 4.0, Unit::Int, 1.0),
                switch("before", "Before", "Options", true),
            ],
            vec![
                (
                    "Flam",
                    vec![
                        ("time", 0.25),
                        ("vel", 0.55),
                        ("strokes", 1.0),
                        ("before", 1.0),
                    ],
                ),
                (
                    "Drag",
                    vec![
                        ("time", 0.5),
                        ("vel", 0.45),
                        ("strokes", 2.0),
                        ("before", 1.0),
                    ],
                ),
                (
                    "Ruff",
                    vec![
                        ("time", 0.75),
                        ("vel", 0.4),
                        ("strokes", 3.0),
                        ("before", 1.0),
                    ],
                ),
                (
                    "Echo after",
                    vec![
                        ("time", 0.5),
                        ("vel", 0.5),
                        ("strokes", 2.0),
                        ("before", 0.0),
                    ],
                ),
            ],
        ),
        Tool::Fit => (
            "Fit to range",
            false,
            true,
            vec![
                choice("key", "Key", "Key and scale", &NOTE_NAMES, 9),
                choice("scale", "Scale", "Key and scale", SCALE_NAMES, 1),
                choice(
                    "snap",
                    "Snap",
                    "Key and scale",
                    &["Above", "Under", "Alternate"],
                    0,
                ),
                knob(
                    "low",
                    "Lowest",
                    "Keyboard range",
                    0.0,
                    127.0,
                    Unit::Note,
                    48.0,
                ),
                knob(
                    "high",
                    "Highest",
                    "Keyboard range",
                    0.0,
                    127.0,
                    Unit::Note,
                    83.0,
                ),
                switch("wrap", "Wrap by octaves", "Keyboard range", true),
            ],
            vec![
                ("Two octaves", vec![("low", 48.0), ("high", 71.0)]),
                ("Bass range", vec![("low", 28.0), ("high", 52.0)]),
                ("Lead range", vec![("low", 60.0), ("high", 84.0)]),
            ],
        ),
        Tool::Dice => (
            "Randomizer",
            true,
            false,
            vec![
                light("pattern_on", "Pattern", true),
                knob("octave", "Octave", "Pattern", 1.0, 7.0, Unit::Int, 4.0),
                knob("range", "Range", "Pattern", 1.0, 4.0, Unit::Octaves, 1.0),
                choice("key", "Key", "Pattern", &NOTE_NAMES, 9),
                choice("scale", "Scale", "Pattern", SCALE_NAMES, 1),
                choice("length", "Length", "Pattern", GRID_NAMES, 1),
                knob(
                    "variation",
                    "Variation",
                    "Pattern",
                    -1.0,
                    1.0,
                    Unit::Signed,
                    0.0,
                ),
                knob(
                    "population",
                    "Population",
                    "Pattern",
                    0.0,
                    1.0,
                    Unit::Pct,
                    0.5,
                ),
                knob("stack", "Stack", "Pattern", 1.0, 4.0, Unit::Int, 1.0),
                switch("merge", "Merge same notes", "Pattern", false),
                seed("seed", "Pattern"),
                light("levels_on", "Levels", true),
                knob("amount", "Velocity", "Levels", 0.0, 1.0, Unit::Pct, 0.4),
                switch("bipolar", "Bipolar", "Levels", true),
                seed("level_seed", "Levels"),
            ],
            vec![
                (
                    "Sparse",
                    vec![("population", 0.3), ("length", 2.0), ("stack", 1.0)],
                ),
                (
                    "Busy",
                    vec![("population", 0.75), ("length", 1.0), ("stack", 1.0)],
                ),
                (
                    "Chords",
                    vec![("population", 0.35), ("length", 3.0), ("stack", 3.0)],
                ),
            ],
        ),
        Tool::Riff => (
            "Riff maker",
            true,
            false,
            vec![
                choice(
                    "rhythm",
                    "Rhythm",
                    "Melody",
                    &["Straight", "Syncopated", "Long"],
                    0,
                ),
                knob("octave", "Octave", "Melody", 2.0, 6.0, Unit::Int, 4.0),
                knob("bars", "Bars", "Melody", 1.0, 8.0, Unit::Int, 2.0),
                seed("seed", "Melody"),
                light("chords_on", "Chords", false),
                choice(
                    "style",
                    "Style",
                    "Chords",
                    &[
                        "Pop",
                        "Jazz",
                        "Lo-fi",
                        "Trap",
                        "House",
                        "Cinematic",
                        "Blues",
                    ],
                    0,
                ),
                knob("chord_octave", "Octave", "Chords", 2.0, 5.0, Unit::Int, 3.0),
                light("arp_on", "Arpeggio", false),
                choice("arp_rate", "Time", "Arpeggio", GRID_NAMES, 2),
                knob(
                    "arp_range",
                    "Range",
                    "Arpeggio",
                    1.0,
                    3.0,
                    Unit::Octaves,
                    1.0,
                ),
                switch("flip_h", "Flip horizontally", "Mirror", false),
                switch("flip_v", "Flip vertically", "Mirror", false),
                knob("vel_var", "Variation", "Levels", 0.0, 1.0, Unit::Pct, 0.25),
                knob("length", "Length", "Articulation", 0.1, 1.0, Unit::Pct, 1.0),
                choice("key", "Key", "Fit", &NOTE_NAMES, 9),
                choice("scale", "Scale", "Fit", SCALE_NAMES, 1),
            ],
            vec![
                (
                    "Melody",
                    vec![("chords_on", 0.0), ("arp_on", 0.0), ("rhythm", 0.0)],
                ),
                (
                    "Melody and chords",
                    vec![("chords_on", 1.0), ("arp_on", 0.0)],
                ),
                (
                    "Arpeggiated chords",
                    vec![("chords_on", 1.0), ("arp_on", 1.0)],
                ),
            ],
        ),
        Tool::Levels => (
            "Scale levels",
            false,
            false,
            vec![
                knob("center", "Center", "Velocity", -1.0, 1.0, Unit::Signed, 0.0),
                knob(
                    "tension",
                    "Tension",
                    "Velocity",
                    -1.0,
                    1.0,
                    Unit::Signed,
                    0.0,
                ),
                knob("multiply", "Multiply", "Velocity", 0.0, 2.0, Unit::Pct, 1.0),
                knob("offset", "Offset", "Velocity", -1.0, 1.0, Unit::Signed, 0.0),
            ],
            vec![
                (
                    "Compress",
                    vec![
                        ("multiply", 0.5),
                        ("center", 0.4),
                        ("tension", 0.0),
                        ("offset", 0.0),
                    ],
                ),
                (
                    "Expand",
                    vec![
                        ("multiply", 1.6),
                        ("center", 0.0),
                        ("tension", 0.0),
                        ("offset", 0.0),
                    ],
                ),
                ("Softer", vec![("multiply", 1.0), ("offset", -0.2)]),
                ("Louder", vec![("multiply", 1.0), ("offset", 0.2)]),
            ],
        ),
        Tool::Lfo => (
            "LFO",
            false,
            false,
            vec![
                knob("value", "Value", "Start", 0.0, 1.0, Unit::Pct, 0.7),
                knob("range", "Range", "Start", 0.0, 1.0, Unit::Pct, 0.5),
                knob("speed", "Speed", "Start", 0.25, 16.0, Unit::Cycles, 2.0),
                light("end_on", "End", false),
                knob("end_value", "Value", "End", 0.0, 1.0, Unit::Pct, 0.7),
                knob("end_range", "Range", "End", 0.0, 1.0, Unit::Pct, 0.1),
                knob("end_speed", "Speed", "End", 0.25, 16.0, Unit::Cycles, 2.0),
                choice(
                    "shape",
                    "Shape",
                    "Shape",
                    &["Sine", "Triangle", "Square", "Saw"],
                    0,
                ),
                knob("phase", "Phase", "Shape", 0.0, 1.0, Unit::Pct, 0.0),
            ],
            vec![
                (
                    "Gentle wave",
                    vec![
                        ("value", 0.7),
                        ("range", 0.4),
                        ("speed", 1.0),
                        ("shape", 0.0),
                    ],
                ),
                (
                    "Pulse",
                    vec![
                        ("value", 0.7),
                        ("range", 0.6),
                        ("speed", 4.0),
                        ("shape", 2.0),
                    ],
                ),
                (
                    "Swell",
                    vec![
                        ("value", 0.6),
                        ("range", 0.8),
                        ("speed", 1.0),
                        ("shape", 3.0),
                    ],
                ),
                (
                    "Fade out",
                    vec![
                        ("end_on", 1.0),
                        ("value", 0.75),
                        ("range", 0.3),
                        ("end_value", 0.25),
                        ("end_range", 0.05),
                    ],
                ),
            ],
        ),
        Tool::Articulate => (
            "Articulate",
            false,
            false,
            vec![
                knob("multiply", "Multiply", "Options", 0.1, 1.0, Unit::Pct, 1.0),
                knob(
                    "variation",
                    "Variation",
                    "Options",
                    0.0,
                    1.0,
                    Unit::Pct,
                    0.0,
                ),
                seed("seed", "Options"),
                switch("use_lengths", "Use lengths", "Options", false),
            ],
            vec![
                (
                    "Legato",
                    vec![("multiply", 1.0), ("variation", 0.0), ("use_lengths", 0.0)],
                ),
                (
                    "Portato",
                    vec![("multiply", 0.75), ("variation", 0.0), ("use_lengths", 0.0)],
                ),
                (
                    "Staccato",
                    vec![("multiply", 0.4), ("variation", 0.0), ("use_lengths", 0.0)],
                ),
                (
                    "Small gap between notes",
                    vec![("multiply", 0.92), ("variation", 0.0), ("use_lengths", 0.0)],
                ),
                (
                    "Loose",
                    vec![("multiply", 0.8), ("variation", 0.35), ("use_lengths", 0.0)],
                ),
            ],
        ),
        Tool::Thin => (
            "Thin out",
            false,
            false,
            vec![
                knob("period", "Period", "Options", 0.5, 16.0, Unit::Steps, 1.0),
                knob("every", "Remove every", "Options", 0.0, 8.0, Unit::Int, 2.0),
                knob(
                    "distortion",
                    "Time distortion",
                    "Options",
                    -1.0,
                    1.0,
                    Unit::Signed,
                    0.0,
                ),
                switch("short", "Remove short notes", "Options", false),
                switch("stretch", "Stretch to compensate", "Options", false),
            ],
            vec![
                ("Every other", vec![("every", 2.0), ("period", 1.0)]),
                ("Every third", vec![("every", 3.0), ("period", 1.0)]),
                (
                    "Half time",
                    vec![("every", 2.0), ("period", 2.0), ("stretch", 1.0)],
                ),
            ],
        ),
        Tool::Mirror => (
            "Mirror",
            false,
            false,
            vec![
                switch("flip_h", "Flip horizontally", "Options", true),
                switch("preserve", "Preserve start times", "Options", false),
                switch("flip_v", "Flip vertically", "Options", false),
            ],
            vec![],
        ),
    };
    Spec {
        tool,
        title,
        generates,
        keyboard,
        params,
        presets,
    }
}

/// Starting values; key and scale follow the roll's own.
pub fn defaults(spec: &Spec, ctx: &Ctx) -> Values {
    let mut v: Values = spec.params.iter().map(|p| (p.key, p.default)).collect();
    if v.contains_key("key") {
        v.insert("key", ctx.root.rem_euclid(12) as f64);
    }
    if v.contains_key("scale") {
        v.insert("scale", ctx.scale as f64);
    }
    if spec.tool == Tool::Riff {
        v.insert("bars", (ctx.steps / 16.0).clamp(1.0, 8.0).floor());
    }
    if spec.tool == Tool::Fit {
        let lo = 48.0 + ctx.root.rem_euclid(12) as f64;
        v.insert("low", lo);
        v.insert("high", lo + 23.0);
    }
    v
}

/// Values after picking preset `index`: defaults, then the preset's settings.
pub fn preset(spec: &Spec, ctx: &Ctx, index: usize) -> Values {
    let mut v = defaults(spec, ctx);
    if let Some((_, set)) = spec.presets.get(index) {
        for (k, x) in set {
            v.insert(k, *x);
        }
    }
    v
}

/// A knob's value as the window prints it.
pub fn format(kind: Kind, v: f64) -> String {
    match kind {
        Kind::Knob { unit, .. } => match unit {
            Unit::Pct => format!("{:.0}%", v * 100.0),
            Unit::Signed => format!("{:+.0}%", v * 100.0),
            Unit::Steps => format!("{v:.2}"),
            Unit::SignedSteps => format!("{v:+.2}"),
            Unit::Int => format!("{}", v.round()),
            Unit::Octaves => format!("{} oct", v.round()),
            Unit::Note => note_name(v.round() as i32),
            Unit::Cycles => format!("×{v:.2}"),
        },
        Kind::Switch | Kind::Light => (if v >= 0.5 { "On" } else { "Off" }).into(),
        Kind::Choice(options) => options
            .get(v.round().max(0.0) as usize)
            .copied()
            .unwrap_or("")
            .into(),
        Kind::Seed => format!("{}", v.round()),
    }
}

pub fn note_name(p: i32) -> String {
    format!(
        "{}{}",
        NOTE_NAMES[p.rem_euclid(12) as usize],
        p.div_euclid(12) - 1
    )
}

/// Whole-number knobs move in whole steps.
pub fn snap_value(kind: Kind, v: f64) -> f64 {
    match kind {
        Kind::Knob { min, max, unit } => {
            let v = v.clamp(min, max);
            if matches!(unit, Unit::Int | Unit::Octaves | Unit::Note) {
                v.round()
            } else {
                v
            }
        }
        Kind::Choice(o) => v.round().clamp(0.0, o.len().saturating_sub(1) as f64),
        Kind::Switch | Kind::Light => {
            if v >= 0.5 {
                1.0
            } else {
                0.0
            }
        }
        Kind::Seed => v.round().max(1.0),
    }
}

fn get(v: &Values, key: &str) -> f64 {
    v.get(key).copied().unwrap_or(0.0)
}
fn on(v: &Values, key: &str) -> bool {
    get(v, key) >= 0.5
}
fn pick(v: &Values, key: &str) -> usize {
    get(v, key).round().max(0.0) as usize
}
fn grid(v: &Values, key: &str) -> f64 {
    GRIDS[pick(v, key).min(GRIDS.len() - 1)]
}
fn intervals(v: &Values) -> &'static [u8] {
    SCALES[pick(v, "scale").min(SCALES.len() - 1)].1
}
fn clamp_vel(v: f64) -> f64 {
    v.clamp(0.05, 1.0)
}
/// `t` (0..1) bent by `k` (-1..1): positive starts slow, negative starts fast.
fn bend(t: f64, k: f64) -> f64 {
    t.clamp(0.0, 1.0).powf(4f64.powf(k))
}

fn map_picked(notes: &[Note], ids: &Ids, mut f: impl FnMut(&mut Note)) -> Vec<Note> {
    notes
        .iter()
        .map(|n| {
            let mut n = n.clone();
            if ids.contains(&n.id) {
                f(&mut n);
            }
            n
        })
        .collect()
}

fn split(notes: &[Note], ids: &Ids) -> (Vec<Note>, Vec<Note>) {
    notes.iter().cloned().partition(|n| ids.contains(&n.id))
}

fn fresh(n: &Note, start: f64, len: f64) -> Note {
    Note {
        id: uid("n"),
        start,
        len,
        ..n.clone()
    }
}

fn note(pitch: f64, start: f64, len: f64, vel: f64) -> Note {
    Note {
        id: uid("n"),
        pitch: pitch.clamp(0.0, 127.0),
        start,
        len,
        vel,
        extra: Default::default(),
    }
}

/// Picked notes grouped by start, in time order, each group low to high.
fn chords(notes: &[Note]) -> Vec<Vec<Note>> {
    let mut groups: std::collections::BTreeMap<i64, Vec<Note>> = Default::default();
    for n in notes {
        groups
            .entry((n.start * 1000.0).round() as i64)
            .or_default()
            .push(n.clone());
    }
    groups
        .into_values()
        .map(|mut g| {
            g.sort_by(|a, b| a.pitch.total_cmp(&b.pitch));
            g
        })
        .collect()
}

fn in_scale(p: i32, root: i32, iv: &[u8]) -> bool {
    iv.is_empty() || iv.contains(&((p - root).rem_euclid(12) as u8))
}

/// Runs `tool` with `values` over `notes`; `ids` are the notes it works on.
pub fn apply(tool: Tool, v: &Values, notes: &[Note], ids: &Ids, ctx: &Ctx) -> Vec<Note> {
    match tool {
        Tool::Quantize => quantize(v, notes, ids),
        Tool::Chop => chop(v, notes, ids),
        Tool::Arp => arp(v, notes, ids),
        Tool::Strum => strum(v, notes, ids),
        Tool::Flam => flam(v, notes, ids),
        Tool::Fit => fit(v, notes, ids),
        Tool::Dice => dice(v, notes, ids, ctx),
        Tool::Riff => riff(v, notes, ids),
        Tool::Levels => levels(v, notes, ids),
        Tool::Lfo => lfo(v, notes, ids),
        Tool::Articulate => articulate(v, notes, ids),
        Tool::Thin => thin(v, notes, ids),
        Tool::Mirror => mirror(v, notes, ids),
    }
}

fn quantize(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let g = grid(v, "grid");
    let (strength, sens, dur, mode) = (
        get(v, "start"),
        get(v, "sens"),
        get(v, "dur"),
        pick(v, "mode"),
    );
    map_picked(notes, ids, |n| {
        let end = n.start + n.len;
        let target = (n.start / g).round() * g;
        // Sensitivity: only notes this close to a grid line move (1 = all).
        if (target - n.start).abs() <= sens * g / 2.0 + 1e-9 {
            n.start = (n.start + (target - n.start) * strength).max(0.0);
        }
        match mode {
            1 => n.len = (end - n.start).max(MIN_LEN),
            2 => {
                let whole = ((n.len / g).round() * g).max(g);
                n.len = (n.len + (whole - n.len) * dur).max(MIN_LEN);
            }
            3 => {
                let e = (end / g).round() * g;
                let e = end + (e - end) * dur;
                n.len = (e - n.start).max(MIN_LEN);
            }
            _ => {}
        }
    })
}

fn chop(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let size = grid(v, "size");
    let shape: &[f64] = match pick(v, "pattern") {
        1 => &[1.5, 0.5],
        2 => &[0.5, 1.5],
        3 => &[2.0 / 3.0],
        4 => &[0.5, 0.5, 1.0],
        _ => &[1.0],
    };
    let cycle: f64 = shape.iter().sum::<f64>() * size;
    let (decay, absolute) = (get(v, "decay"), on(v, "absolute"));
    let (picked, mut out) = split(notes, ids);
    for n in &picked {
        let end = n.start + n.len;
        // Cut points: from bar zero (absolute) or from the note's start.
        let origin = if absolute {
            (n.start / cycle).floor() * cycle
        } else {
            n.start
        };
        let mut cuts = vec![n.start];
        let (mut at, mut i) = (origin, 0usize);
        while at < end - 1e-6 {
            at += shape[i % shape.len()] * size;
            i += 1;
            if at > n.start + 1e-6 && at < end - 1e-6 {
                cuts.push(at);
            }
        }
        cuts.push(end);
        for (k, w) in cuts.windows(2).enumerate() {
            if w[1] - w[0] < 1e-6 {
                continue;
            }
            let mut piece = fresh(n, w[0], w[1] - w[0]);
            piece.vel = clamp_vel(n.vel * (1.0 - decay).powi(k as i32));
            out.push(piece);
        }
    }
    out
}

fn arp(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let rate = grid(v, "rate");
    let range = get(v, "range").round().max(1.0) as i32;
    let gate = get(v, "gate").clamp(0.1, 1.0);
    let (picked, mut out) = split(notes, ids);
    for chord in chords(&picked) {
        if chord.len() < 2 && range == 1 {
            out.extend(chord);
            continue;
        }
        let octaves: Vec<i32> = match pick(v, "range_mode") {
            1 => (0..range).rev().collect(),
            2 => (0..range).chain((1..range - 1).rev()).collect(),
            _ => (0..range).collect(),
        };
        let mut line: Vec<f64> = Vec::new();
        for o in octaves {
            line.extend(chord.iter().map(|n| n.pitch + 12.0 * o as f64));
        }
        let order: Vec<f64> = match pick(v, "pattern") {
            1 => line.iter().rev().copied().collect(),
            2 => line
                .iter()
                .copied()
                .chain(
                    line.iter()
                        .rev()
                        .skip(1)
                        .take(line.len().saturating_sub(2))
                        .copied(),
                )
                .collect(),
            3 => line
                .iter()
                .rev()
                .copied()
                .chain(
                    line.iter()
                        .skip(1)
                        .take(line.len().saturating_sub(2))
                        .copied(),
                )
                .collect(),
            _ => line,
        };
        let length = chord.iter().map(|n| n.len).fold(0.0, f64::max);
        let count = ((length / rate + 1e-6).floor() as usize).max(1);
        let first = &chord[0];
        for i in 0..count {
            let mut n = fresh(
                first,
                first.start + i as f64 * rate,
                (rate * gate).max(MIN_LEN.min(rate)),
            );
            n.pitch = order[i % order.len()].clamp(0.0, 127.0);
            out.push(n);
        }
    }
    out
}

fn strum(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let picked: Vec<Note> = notes
        .iter()
        .filter(|n| ids.contains(&n.id))
        .cloned()
        .collect();
    let (time, tension, vel, vel_t) = (
        get(v, "time"),
        get(v, "tension"),
        get(v, "vel"),
        get(v, "vel_tension"),
    );
    let (end_on, end, end_t) = (on(v, "end_on"), get(v, "end"), get(v, "end_tension"));
    let (preserve, alternate) = (on(v, "preserve"), on(v, "alternate"));
    let mut place: HashMap<String, f64> = HashMap::new();
    for (c, chord) in chords(&picked).iter().enumerate() {
        let n = chord.len();
        for (i, note) in chord.iter().enumerate() {
            let mut t = if n > 1 {
                i as f64 / (n - 1) as f64
            } else {
                0.0
            };
            // Negative time strums high to low; alternate flips every other chord.
            if (time < 0.0) ^ (alternate && c % 2 == 1) {
                t = 1.0 - t;
            }
            place.insert(note.id.clone(), t);
        }
    }
    map_picked(notes, ids, |n| {
        let t = place.get(&n.id).copied().unwrap_or(0.0);
        let shift = time.abs() * bend(t, tension);
        n.start += shift;
        if preserve {
            n.len = (n.len - shift).max(MIN_LEN);
        }
        n.vel = clamp_vel(n.vel - vel * bend(t, vel_t));
        if end_on {
            n.len = (n.len + end * bend(t, end_t)).max(MIN_LEN);
        }
    })
}

fn flam(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let time = get(v, "time").max(0.05);
    let strokes = get(v, "strokes").round().clamp(1.0, 4.0) as usize;
    let (level, before) = (get(v, "vel"), on(v, "before"));
    let gap = time / strokes as f64;
    let mut out = Vec::new();
    for n in notes {
        if !ids.contains(&n.id) {
            out.push(n.clone());
            continue;
        }
        if before {
            out.push(n.clone());
            if n.start - time < 0.0 {
                continue;
            }
            for j in 0..strokes {
                let mut g = fresh(n, n.start - time + j as f64 * gap, gap.min(n.len));
                g.vel = clamp_vel(n.vel * level * (0.75 + 0.25 * (j + 1) as f64 / strokes as f64));
                out.push(g);
            }
        } else {
            for j in 0..strokes {
                let mut g = fresh(n, n.start + j as f64 * gap, gap.min(n.len));
                g.vel = clamp_vel(n.vel * level * (0.75 + 0.25 * (j + 1) as f64 / strokes as f64));
                out.push(g);
            }
            let mut main = n.clone();
            main.start += time;
            main.len = (n.len - time).max(MIN_LEN);
            out.push(main);
        }
    }
    out
}

fn fit(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let root = pick(v, "key") as i32;
    let iv = intervals(v);
    let snap = pick(v, "snap");
    let lo = get(v, "low").min(get(v, "high")) as i32;
    let hi = get(v, "high").max(get(v, "low")) as i32;
    let wrap = on(v, "wrap");
    let mut count = 0usize;
    map_picked(notes, ids, |n| {
        let up = match snap {
            0 => true,
            1 => false,
            _ => count.is_multiple_of(2),
        };
        count += 1;
        let mut p = n.pitch.round() as i32;
        if !in_scale(p, root, iv) {
            for d in 1..12 {
                let q = if up { p + d } else { p - d };
                if in_scale(q, root, iv) {
                    p = q;
                    break;
                }
            }
        }
        if wrap && hi - lo >= 11 {
            while p < lo {
                p += 12;
            }
            while p > hi {
                p -= 12;
            }
        } else {
            p = p.clamp(lo, hi);
            // Back inside the scale without leaving the range.
            let mut d = 0;
            while !in_scale(p, root, iv) && d < 12 {
                d += 1;
                p = if p < hi { p + 1 } else { p - 1 };
            }
        }
        n.pitch = p.clamp(0, 127) as f64;
    })
}

fn velocity_levels(v: &Values, notes: Vec<Note>, from_scratch: bool) -> Vec<Note> {
    let amount = get(v, "amount");
    let bipolar = on(v, "bipolar");
    let mut rng = Rng::new(get(v, "level_seed").max(1.0) as u64 * 7919);
    notes
        .into_iter()
        .map(|mut n| {
            let base = if from_scratch { 0.8 } else { n.vel };
            let u = rng.unit();
            n.vel = clamp_vel(if bipolar {
                base + (u * 2.0 - 1.0) * amount * 0.5
            } else {
                base - u * amount * 0.6
            });
            n
        })
        .collect()
}

fn dice(v: &Values, notes: &[Note], ids: &Ids, ctx: &Ctx) -> Vec<Note> {
    let (picked, mut out) = split(notes, ids);
    let made: Vec<Note> = if on(v, "pattern_on") {
        let root = pick(v, "key") as i32;
        let iv = intervals(v);
        let low = 12 * (get(v, "octave").round() as i32 + 1) + root;
        let span = 12 * get(v, "range").round().max(1.0) as i32;
        let pool: Vec<i32> = (low..=low + span)
            .filter(|p| (0..=127).contains(p) && in_scale(*p, root, iv))
            .collect();
        let len = grid(v, "length");
        let (var, pop) = (get(v, "variation"), get(v, "population"));
        let stack = get(v, "stack").round().clamp(1.0, 4.0) as usize;
        let mut rng = Rng::new(get(v, "seed").max(1.0) as u64);
        let steps = ctx.steps.max(16.0);
        let mut made = Vec::new();
        let mut at = 0.0;
        while at < steps - 1e-6 && !pool.is_empty() {
            if rng.unit() < pop {
                let voices = 1 + rng.below(stack);
                let mut used = Vec::new();
                for _ in 0..voices {
                    let p = pool[rng.below(pool.len())];
                    if used.contains(&p) {
                        continue;
                    }
                    used.push(p);
                    let u = rng.unit();
                    let l = if var < 0.0 {
                        len * (1.0 + var * u * 0.75)
                    } else {
                        len * (1.0 + var * u * 3.0)
                    };
                    made.push(note(p as f64, at, l.max(MIN_LEN).min(steps - at), 0.8));
                }
            }
            at += len;
        }
        if on(v, "merge") {
            let all: Ids = made.iter().map(|n| n.id.clone()).collect();
            made = nt::glue(&made, &all);
        }
        made
    } else {
        picked
    };
    let made = if on(v, "levels_on") {
        velocity_levels(v, made, on(v, "pattern_on"))
    } else {
        made
    };
    out.extend(made);
    out
}

fn riff(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let (_, mut out) = split(notes, ids);
    let root = pick(v, "key") as i32;
    let iv = intervals(v);
    let bars = get(v, "bars").round().clamp(1.0, 8.0) as u8;
    let seed = get(v, "seed").max(1.0) as u32;
    let mut made = nt::riff(
        root,
        iv,
        bars,
        pick(v, "rhythm") as u8,
        get(v, "octave").round() as u8,
        seed.wrapping_mul(2654435761),
    );
    if on(v, "chords_on") {
        let style =
            ["pop", "jazz", "lofi", "trap", "house", "cinematic", "blues"][pick(v, "style").min(6)];
        let mut chords = nt::progression(
            root,
            iv,
            style,
            bars as usize,
            get(v, "chord_octave").round() as u8,
        );
        if on(v, "arp_on") {
            let all: Ids = chords.iter().map(|n| n.id.clone()).collect();
            let mut a = Values::new();
            a.insert("rate", get(v, "arp_rate"));
            a.insert("range", get(v, "arp_range"));
            a.insert("gate", 0.9);
            chords = arp(&a, &chords, &all);
        }
        made.extend(chords);
    }
    let all: Ids = made.iter().map(|n| n.id.clone()).collect();
    if on(v, "flip_h") {
        made = nt::flip_time(&made, &all);
    }
    if on(v, "flip_v") {
        made = nt::flip_pitch(&made, &all);
    }
    let var = get(v, "vel_var");
    let mut rng = Rng::new(seed as u64 + 17);
    let length = get(v, "length");
    for n in &mut made {
        n.vel = clamp_vel(n.vel * (1.0 - var * rng.unit()));
        n.len = (n.len * length).max(MIN_LEN);
    }
    out.extend(made);
    out
}

fn levels(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let pivot = 0.5 + get(v, "center") * 0.5;
    let (tension, mult, offset) = (get(v, "tension"), get(v, "multiply"), get(v, "offset"));
    map_picked(notes, ids, |n| {
        let mut x = pivot + (n.vel - pivot) * mult;
        x = x.clamp(0.0, 1.0).powf(4f64.powf(-tension));
        n.vel = clamp_vel(x + offset);
    })
}

fn lfo(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let picked: Vec<&Note> = notes.iter().filter(|n| ids.contains(&n.id)).collect();
    if picked.is_empty() {
        return notes.to_vec();
    }
    let from = picked.iter().map(|n| n.start).fold(f64::INFINITY, f64::min);
    let to = picked
        .iter()
        .map(|n| n.start + n.len)
        .fold(f64::NEG_INFINITY, f64::max);
    let width = (to - from).max(1e-9);
    let (v0, r0, s0) = (get(v, "value"), get(v, "range"), get(v, "speed"));
    let (v1, r1, s1) = if on(v, "end_on") {
        (
            get(v, "end_value"),
            get(v, "end_range"),
            get(v, "end_speed"),
        )
    } else {
        (v0, r0, s0)
    };
    let wave = match pick(v, "shape") {
        1 => nt::Wave::Triangle,
        2 => nt::Wave::Square,
        3 => nt::Wave::Saw,
        _ => nt::Wave::Sine,
    };
    let phase = get(v, "phase");
    map_picked(notes, ids, |n| {
        let t = (n.start - from) / width;
        // Speed may change across the notes: the phase is its integral.
        let ph = phase + s0 * t + (s1 - s0) * t * t / 2.0;
        let value = v0 + (v1 - v0) * t;
        let range = r0 + (r1 - r0) * t;
        n.vel = clamp_vel(value + nt::wave_at(wave, ph) * range / 2.0);
    })
}

fn articulate(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let mut starts: Vec<f64> = notes
        .iter()
        .filter(|n| ids.contains(&n.id))
        .map(|n| n.start)
        .collect();
    starts.sort_by(f64::total_cmp);
    starts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let (mult, var, use_len) = (
        get(v, "multiply"),
        get(v, "variation"),
        on(v, "use_lengths"),
    );
    let mut rng = Rng::new(get(v, "seed").max(1.0) as u64 * 31);
    map_picked(notes, ids, |n| {
        let base = if use_len {
            n.len
        } else {
            starts
                .iter()
                .find(|s| **s > n.start + 1e-6)
                .map(|s| s - n.start)
                .unwrap_or(n.len)
        };
        n.len = (base * mult * (1.0 - var * rng.unit())).max(MIN_LEN);
    })
}

fn thin(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let period = get(v, "period").max(0.25);
    let every = get(v, "every").round() as i64;
    let dist = get(v, "distortion");
    let (short, stretch) = (on(v, "short"), on(v, "stretch"));
    let (picked, mut out) = split(notes, ids);
    if picked.is_empty() {
        return notes.to_vec();
    }
    let from = picked.iter().map(|n| n.start).fold(f64::INFINITY, f64::min);
    let to = picked
        .iter()
        .map(|n| n.start + n.len)
        .fold(f64::NEG_INFINITY, f64::max);
    let width = (to - from).max(1e-9);
    let mut kept: Vec<Note> = picked
        .into_iter()
        .filter(|n| {
            if short && n.len < period / 2.0 {
                return false;
            }
            if every < 1 {
                return true;
            }
            // Time distortion bends where the slots fall across the notes.
            let t = (n.start - from) / width;
            let warped = from + bend(t, -dist) * width;
            let slot = ((warped - from) / period + 1e-6).floor() as i64;
            slot % every != every - 1
        })
        .collect();
    if stretch {
        kept.sort_by(|a, b| a.start.total_cmp(&b.start));
        let starts: Vec<f64> = kept.iter().map(|n| n.start).collect();
        for n in &mut kept {
            if let Some(next) = starts.iter().find(|s| **s > n.start + 1e-6) {
                n.len = n.len.max(next - n.start);
            }
        }
    }
    out.extend(kept);
    out
}

fn mirror(v: &Values, notes: &[Note], ids: &Ids) -> Vec<Note> {
    let mut out = notes.to_vec();
    if on(v, "flip_h") {
        if on(v, "preserve") {
            // Keep the rhythm: the chords play in reverse order on the same starts.
            let picked: Vec<Note> = out
                .iter()
                .filter(|n| ids.contains(&n.id))
                .cloned()
                .collect();
            let groups = chords(&picked);
            let mut moved: HashMap<String, f64> = HashMap::new();
            let n = groups.len();
            for (i, g) in groups.iter().enumerate() {
                let start = groups[n - 1 - i][0].start;
                for note in g {
                    moved.insert(note.id.clone(), start);
                }
            }
            out = map_picked(&out, ids, |x| {
                if let Some(s) = moved.get(&x.id) {
                    x.start = *s;
                }
            });
        } else {
            out = nt::flip_time(&out, ids);
        }
    }
    if on(v, "flip_v") {
        out = nt::flip_pitch(&out, ids);
    }
    out
}

/// Tools menu rows that open a window: (id, label, tool).
pub const MENU: [(&str, &str, Tool); 13] = [
    ("tw-quantize", "Quantizer…", Tool::Quantize),
    ("tw-chop", "Chopper…", Tool::Chop),
    ("tw-arp", "Arpeggiator…", Tool::Arp),
    ("tw-strum", "Strum…", Tool::Strum),
    ("tw-flam", "Flam…", Tool::Flam),
    ("tw-articulate", "Articulate…", Tool::Articulate),
    ("tw-thin", "Thin out…", Tool::Thin),
    ("tw-fit", "Fit to range…", Tool::Fit),
    ("tw-mirror", "Mirror…", Tool::Mirror),
    ("tw-levels", "Scale levels…", Tool::Levels),
    ("tw-lfo", "LFO…", Tool::Lfo),
    ("tw-dice", "Randomizer…", Tool::Dice),
    ("tw-riff", "Riff maker…", Tool::Riff),
];

/// Every label a tool window shows, for the translation check.
pub fn labels() -> Vec<&'static str> {
    let mut out = vec!["Seed"];
    for tool in Tool::ALL {
        let s = spec(tool);
        out.push(s.title);
        for p in &s.params {
            out.push(p.label);
            out.push(p.section);
            if let Kind::Choice(o) = p.kind {
                if o != &NOTE_NAMES[..] && o != GRID_NAMES {
                    out.extend(o.iter().copied());
                }
            }
        }
        out.extend(s.presets.iter().map(|p| p.0));
    }
    out.push("Bar");
    out.extend(MENU.iter().map(|m| m.1));
    out.extend(["Quick", "Quick quantize", "Quick legato", "Tool windows"]);
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(id: &str, pitch: f64, start: f64, len: f64) -> Note {
        Note {
            id: id.into(),
            pitch,
            start,
            len,
            vel: 0.8,
            extra: Default::default(),
        }
    }
    fn all(notes: &[Note]) -> Ids {
        notes.iter().map(|n| n.id.clone()).collect()
    }
    const CTX: Ctx = Ctx {
        root: 9,
        scale: 1,
        intervals: &[0, 2, 3, 5, 7, 8, 10],
        steps: 32.0,
    };
    fn run(tool: Tool, set: &[(&'static str, f64)], notes: &[Note]) -> Vec<Note> {
        let s = spec(tool);
        let mut v = defaults(&s, &CTX);
        for (k, x) in set {
            assert!(v.contains_key(k), "{tool:?} has no {k}");
            v.insert(k, *x);
        }
        apply(tool, &v, notes, &all(notes), &CTX)
    }
    fn starts(notes: &[Note]) -> Vec<f64> {
        let mut s: Vec<f64> = notes
            .iter()
            .map(|n| (n.start * 1000.0).round() / 1000.0)
            .collect();
        s.sort_by(f64::total_cmp);
        s
    }

    #[test]
    fn every_tool_runs_with_its_defaults_and_presets() {
        let notes = vec![
            n("a", 60.0, 0.0, 4.0),
            n("b", 64.0, 0.0, 4.0),
            n("c", 67.0, 4.0, 2.0),
            n("d", 62.0, 9.3, 1.0),
        ];
        for tool in Tool::ALL {
            let s = spec(tool);
            assert!(!s.params.is_empty());
            for i in 0..=s.presets.len() {
                let v = preset(&s, &CTX, i);
                for (k, _) in s.presets.get(i).map(|p| p.1.clone()).unwrap_or_default() {
                    assert!(
                        s.params.iter().any(|p| p.key == k),
                        "{tool:?} preset sets unknown {k}"
                    );
                }
                let out = apply(tool, &v, &notes, &all(&notes), &CTX);
                for x in &out {
                    assert!(
                        x.len > 0.0
                            && (0.0..=127.0).contains(&x.pitch)
                            && (0.0..=1.0).contains(&x.vel),
                        "{tool:?}: {x:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn quantizer_strength_sensitivity_and_ends() {
        let notes = vec![n("a", 60.0, 1.3, 1.2), n("b", 60.0, 4.45, 1.0)];
        assert_eq!(starts(&run(Tool::Quantize, &[], &notes)), vec![1.0, 4.0]);
        assert_eq!(
            starts(&run(Tool::Quantize, &[("start", 0.5)], &notes)),
            vec![1.15, 4.225]
        );
        // Sensitivity 0.5: only notes within a quarter step move.
        assert_eq!(
            starts(&run(Tool::Quantize, &[("sens", 0.7)], &notes)),
            vec![1.0, 4.45]
        );
        let ends = run(Tool::Quantize, &[("dur", 1.0), ("mode", 3.0)], &notes);
        assert!((ends[0].start + ends[0].len - 3.0).abs() < 1e-9);
        let keep_end = run(Tool::Quantize, &[("mode", 1.0)], &notes);
        assert!((keep_end[0].start + keep_end[0].len - 2.5).abs() < 1e-9);
    }

    #[test]
    fn chopper_patterns_and_decay() {
        let even = run(Tool::Chop, &[], &[n("a", 60.0, 0.0, 4.0)]);
        assert_eq!(starts(&even), vec![0.0, 1.0, 2.0, 3.0]);
        let gallop = run(
            Tool::Chop,
            &[("pattern", 1.0), ("size", 1.0)],
            &[n("a", 60.0, 0.0, 4.0)],
        );
        assert_eq!(starts(&gallop), vec![0.0, 1.5, 2.0, 3.5]);
        // Relative cuts start at the note; absolute ones on the global grid.
        let rel = run(
            Tool::Chop,
            &[("absolute", 0.0), ("size", 2.0)],
            &[n("a", 60.0, 1.0, 4.0)],
        );
        assert_eq!(starts(&rel), vec![1.0, 3.0]);
        let abs = run(Tool::Chop, &[("size", 2.0)], &[n("a", 60.0, 1.0, 4.0)]);
        assert_eq!(starts(&abs), vec![1.0, 2.0, 4.0]);
        let decay = run(Tool::Chop, &[("decay", 0.5)], &[n("a", 60.0, 0.0, 2.0)]);
        assert!((decay[1].vel - 0.4).abs() < 1e-9);
    }

    #[test]
    fn arpeggiator_range_patterns_and_gate() {
        let chord = vec![n("a", 60.0, 0.0, 8.0), n("b", 64.0, 0.0, 8.0)];
        let up = run(Tool::Arp, &[("range", 2.0)], &chord);
        let pitches: Vec<f64> = up.iter().map(|x| x.pitch).collect();
        assert_eq!(
            pitches,
            vec![60.0, 64.0, 72.0, 76.0, 60.0, 64.0, 72.0, 76.0]
        );
        let down = run(Tool::Arp, &[("pattern", 1.0), ("gate", 0.5)], &chord);
        assert_eq!(down[0].pitch, 64.0);
        assert_eq!(down[0].len, 0.5);
        let updown = run(Tool::Arp, &[("pattern", 2.0), ("range", 2.0)], &chord);
        let p: Vec<f64> = updown.iter().take(6).map(|x| x.pitch).collect();
        assert_eq!(p, vec![60.0, 64.0, 72.0, 76.0, 72.0, 64.0]);
    }

    #[test]
    fn strum_spreads_bends_and_alternates() {
        let chords = vec![
            n("a", 60.0, 0.0, 4.0),
            n("b", 64.0, 0.0, 4.0),
            n("c", 67.0, 0.0, 4.0),
            n("d", 60.0, 8.0, 4.0),
            n("e", 67.0, 8.0, 4.0),
        ];
        let out = run(Tool::Strum, &[("time", 1.0)], &chords);
        let by = |id: &str| out.iter().find(|x| x.id == id).unwrap().clone();
        assert_eq!(
            (by("a").start, by("b").start, by("c").start),
            (0.0, 0.5, 1.0)
        );
        assert_eq!(by("c").len, 3.0);
        let alt = run(Tool::Strum, &[("time", 1.0), ("alternate", 1.0)], &chords);
        let by = |id: &str| alt.iter().find(|x| x.id == id).unwrap().clone();
        assert_eq!((by("d").start, by("e").start), (9.0, 8.0));
        let bent = run(Tool::Strum, &[("time", 1.0), ("tension", 0.5)], &chords);
        assert!(bent.iter().find(|x| x.id == "b").unwrap().start < 0.5);
        let ends = run(
            Tool::Strum,
            &[("time", 0.0), ("end_on", 1.0), ("end", 1.0)],
            &chords,
        );
        assert_eq!(ends.iter().find(|x| x.id == "c").unwrap().len, 5.0);
    }

    #[test]
    fn flam_before_and_after() {
        let before = run(
            Tool::Flam,
            &[("strokes", 2.0), ("time", 0.5)],
            &[n("a", 60.0, 4.0, 2.0)],
        );
        assert_eq!(starts(&before), vec![3.5, 3.75, 4.0]);
        let after = run(
            Tool::Flam,
            &[("before", 0.0), ("time", 0.5)],
            &[n("a", 60.0, 4.0, 2.0)],
        );
        assert_eq!(starts(&after), vec![4.0, 4.5]);
        assert_eq!(run(Tool::Flam, &[], &[n("a", 60.0, 0.0, 2.0)]).len(), 1);
    }

    #[test]
    fn fit_snaps_into_the_scale_and_range() {
        // A minor: 61 (C#) is out of key; Above takes 62, Under 60.
        let p = |set: &[(&'static str, f64)], pitch: f64| {
            run(Tool::Fit, set, &[n("a", pitch, 0.0, 1.0)])[0].pitch
        };
        assert_eq!(p(&[], 61.0), 62.0);
        assert_eq!(p(&[("snap", 1.0)], 61.0), 60.0);
        assert_eq!(p(&[("low", 57.0), ("high", 80.0)], 93.0), 69.0);
        assert_eq!(
            p(&[("low", 57.0), ("high", 80.0), ("wrap", 0.0)], 93.0),
            79.0
        );
    }

    #[test]
    fn randomizer_is_seeded_in_key_and_replaces_its_notes() {
        let keep = n("keep", 40.0, 0.0, 1.0);
        let notes = vec![keep.clone(), n("x", 60.0, 0.0, 1.0)];
        let ids: Ids = ["x".to_string()].into();
        let s = spec(Tool::Dice);
        let v = defaults(&s, &CTX);
        let a = apply(Tool::Dice, &v, &notes, &ids, &CTX);
        let b = apply(Tool::Dice, &v, &notes, &ids, &CTX);
        let shape = |x: &[Note]| {
            x.iter()
                .map(|n| (n.pitch, n.start, n.len))
                .collect::<Vec<_>>()
        };
        assert_eq!(shape(&a), shape(&b));
        assert!(a.iter().any(|x| x.id == "keep") && !a.iter().any(|x| x.id == "x"));
        for x in a.iter().filter(|x| x.id != "keep") {
            assert!(in_scale(x.pitch as i32, 9, CTX.intervals));
        }
        let mut busy = v.clone();
        busy.insert("population", 0.95);
        assert!(apply(Tool::Dice, &busy, &notes, &ids, &CTX).len() > a.len());
    }

    #[test]
    fn riff_maker_adds_chords_and_mirrors() {
        let melody = run(Tool::Riff, &[], &[]);
        assert_eq!(melody.len(), 16);
        let with_chords = run(Tool::Riff, &[("chords_on", 1.0)], &[]);
        assert_eq!(with_chords.len(), 16 + 6);
        let arp = run(Tool::Riff, &[("chords_on", 1.0), ("arp_on", 1.0)], &[]);
        assert!(arp.len() > with_chords.len());
        for x in &melody {
            assert!(in_scale(x.pitch as i32, 9, CTX.intervals));
        }
    }

    #[test]
    fn levels_and_lfo_shape_velocity() {
        let notes: Vec<Note> = (0..4)
            .map(|i| Note {
                vel: 0.2 + 0.2 * i as f64,
                ..n(&i.to_string(), 60.0, i as f64 * 4.0, 4.0)
            })
            .collect();
        let half = run(Tool::Levels, &[("multiply", 0.5)], &notes);
        assert!((half[0].vel - 0.35).abs() < 1e-9 && (half[3].vel - 0.65).abs() < 1e-9);
        let up = run(Tool::Levels, &[("offset", 0.1)], &notes);
        assert!((up[0].vel - 0.3).abs() < 1e-9);
        let square = run(
            Tool::Lfo,
            &[
                ("shape", 2.0),
                ("speed", 1.0),
                ("value", 0.5),
                ("range", 0.6),
            ],
            &notes,
        );
        assert!((square[0].vel - 0.8).abs() < 1e-9 && (square[2].vel - 0.2).abs() < 1e-9);
        let fade = run(
            Tool::Lfo,
            &[
                ("end_on", 1.0),
                ("range", 0.0),
                ("end_range", 0.0),
                ("value", 1.0),
                ("end_value", 0.2),
            ],
            &notes,
        );
        assert!(fade[0].vel > fade[3].vel);
    }

    #[test]
    fn articulate_thin_and_mirror() {
        let notes = vec![
            n("a", 60.0, 0.0, 1.0),
            n("b", 62.0, 4.0, 1.0),
            n("c", 64.0, 8.0, 1.0),
            n("d", 65.0, 12.0, 1.0),
        ];
        let legato = run(Tool::Articulate, &[], &notes);
        assert_eq!(
            legato.iter().map(|x| x.len).collect::<Vec<_>>(),
            vec![4.0, 4.0, 4.0, 1.0]
        );
        let stac = run(
            Tool::Articulate,
            &[("multiply", 0.5), ("use_lengths", 1.0)],
            &notes,
        );
        assert_eq!(stac[0].len, 0.5);
        let thin = run(Tool::Thin, &[("period", 4.0)], &notes);
        assert_eq!(starts(&thin), vec![0.0, 8.0]);
        let stretched = run(Tool::Thin, &[("period", 4.0), ("stretch", 1.0)], &notes);
        assert_eq!(stretched.iter().find(|x| x.id == "a").unwrap().len, 8.0);
        let mirrored = run(Tool::Mirror, &[("preserve", 1.0)], &notes);
        assert_eq!(mirrored.iter().find(|x| x.id == "a").unwrap().start, 12.0);
        let flipped = run(Tool::Mirror, &[("flip_h", 0.0), ("flip_v", 1.0)], &notes);
        assert_eq!(flipped[0].pitch, 65.0);
    }

    #[test]
    fn every_label_is_translated() {
        let missing: Vec<&str> = labels()
            .into_iter()
            .filter(|l| !crate::i18n::translated_everywhere(l))
            .collect();
        assert!(missing.is_empty(), "untranslated: {missing:?}");
    }
}
