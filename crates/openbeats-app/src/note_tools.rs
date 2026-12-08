//! Piano roll note tools: pure transforms over one channel's notes.
//! Each takes the full list and the ids to act on, and returns the new list.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::model::{uid, Note};

pub type Ids = HashSet<String>;

const MIN_LEN: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArpMode {
    Up,
    Down,
    UpDown,
}

/// Scale names and their intervals, as offered by the web piano roll.
pub const SCALES: &[(&str, &[u8])] = &[
    ("Off", &[]),
    ("Minor", &[0, 2, 3, 5, 7, 8, 10]),
    ("Major", &[0, 2, 4, 5, 7, 9, 11]),
    ("Dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("Pentatonic", &[0, 3, 5, 7, 10]),
    ("Harmonic", &[0, 2, 3, 5, 7, 8, 11]),
];

/// A copied note, with its start relative to the earliest copied note.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteShape {
    pub pitch: f64,
    pub start: f64,
    pub len: f64,
    pub vel: f64,
}

fn clamp_pitch(p: f64) -> f64 {
    p.clamp(0.0, 127.0)
}

fn clamp_vel(v: f64) -> f64 {
    v.clamp(0.05, 1.0)
}

fn map_selected(notes: &[Note], ids: &Ids, mut f: impl FnMut(&mut Note)) -> Vec<Note> {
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

fn span(notes: &[&Note]) -> (f64, f64) {
    let from = notes.iter().map(|n| n.start).fold(f64::INFINITY, f64::min);
    let to = notes
        .iter()
        .map(|n| n.start + n.len)
        .fold(f64::NEG_INFINITY, f64::max);
    (from, to)
}

/// Notes grouped by start time (to the millistep), each group low to high.
fn chords(notes: &[Note]) -> Vec<Vec<Note>> {
    let mut groups: BTreeMap<i64, Vec<Note>> = BTreeMap::new();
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

fn fresh(n: &Note, start: f64, len: f64) -> Note {
    Note {
        id: uid("n"),
        start,
        len,
        ..n.clone()
    }
}

pub fn quantize(notes: &[Note], ids: &Ids, grid: f64, strength: f64) -> Vec<Note> {
    let g = if grid > 0.0 { grid } else { 1.0 };
    map_selected(notes, ids, |n| {
        n.start = (n.start + ((n.start / g).round() * g - n.start) * strength).max(0.0);
    })
}

pub fn humanize(
    notes: &[Note],
    ids: &Ids,
    timing: f64,
    velocity: f64,
    mut rng: impl FnMut() -> f64,
) -> Vec<Note> {
    map_selected(notes, ids, |n| {
        n.start = (n.start + (rng() * 2.0 - 1.0) * timing).max(0.0);
        n.vel = clamp_vel(n.vel + (rng() * 2.0 - 1.0) * velocity);
    })
}

pub fn legato(notes: &[Note], ids: &Ids) -> Vec<Note> {
    let mut starts: Vec<f64> = notes
        .iter()
        .filter(|n| ids.contains(&n.id))
        .map(|n| n.start)
        .collect();
    starts.sort_by(f64::total_cmp);
    starts.dedup();
    map_selected(notes, ids, |n| {
        if let Some(next) = starts.iter().find(|&&s| s > n.start) {
            n.len = next - n.start;
        }
    })
}

pub fn chop(notes: &[Note], ids: &Ids, size: f64) -> Vec<Note> {
    let piece = size.max(MIN_LEN);
    let (picked, mut out) = split(notes, ids);
    for n in &picked {
        let mut at = 0.0;
        while at < n.len - 1e-6 {
            out.push(fresh(n, n.start + at, piece.min(n.len - at)));
            at += piece;
        }
    }
    out
}

pub fn glue(notes: &[Note], ids: &Ids) -> Vec<Note> {
    let (picked, mut out) = split(notes, ids);
    // Keyed by pitch, in first-seen order like the web version's Map.
    let mut order: Vec<i64> = Vec::new();
    let mut by_pitch: HashMap<i64, Vec<Note>> = HashMap::new();
    for n in picked {
        let key = n.pitch.round() as i64;
        if !by_pitch.contains_key(&key) {
            order.push(key);
        }
        by_pitch.entry(key).or_default().push(n);
    }
    for key in order {
        let mut group = by_pitch.remove(&key).unwrap_or_default();
        group.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut it = group.into_iter();
        let Some(mut current) = it.next() else {
            continue;
        };
        for n in it {
            let end = current.start + current.len;
            if n.start <= end + 1e-6 {
                current.len = end.max(n.start + n.len) - current.start;
            } else {
                out.push(std::mem::replace(&mut current, n));
            }
        }
        out.push(current);
    }
    out
}

pub fn strum(notes: &[Note], ids: &Ids, spread: f64) -> Vec<Note> {
    let picked: Vec<Note> = notes
        .iter()
        .filter(|n| ids.contains(&n.id))
        .cloned()
        .collect();
    let mut offsets = HashMap::new();
    for chord in chords(&picked) {
        for (i, n) in chord.iter().enumerate() {
            offsets.insert(n.id.clone(), i as f64 * spread);
        }
    }
    map_selected(notes, ids, |n| {
        let shift = offsets
            .get(&n.id)
            .copied()
            .unwrap_or(0.0)
            .min((n.len - MIN_LEN).max(0.0));
        n.start += shift;
        n.len -= shift;
    })
}

pub fn arpeggiate(notes: &[Note], ids: &Ids, mode: ArpMode, rate: f64) -> Vec<Note> {
    let step = rate.max(MIN_LEN);
    let (picked, mut out) = split(notes, ids);
    for chord in chords(&picked) {
        if chord.len() < 2 {
            out.extend(chord);
            continue;
        }
        let order: Vec<&Note> = match mode {
            ArpMode::Up => chord.iter().collect(),
            ArpMode::Down => chord.iter().rev().collect(),
            ArpMode::UpDown => chord
                .iter()
                .chain(chord[1..chord.len() - 1].iter().rev())
                .collect(),
        };
        let length = chord
            .iter()
            .map(|n| n.len)
            .fold(f64::NEG_INFINITY, f64::max);
        let count = ((length / step + 1e-6).floor() as usize).max(1);
        for i in 0..count {
            out.push(fresh(
                order[i % order.len()],
                chord[0].start + i as f64 * step,
                step,
            ));
        }
    }
    out
}

pub fn flip_time(notes: &[Note], ids: &Ids) -> Vec<Note> {
    let picked: Vec<&Note> = notes.iter().filter(|n| ids.contains(&n.id)).collect();
    if picked.is_empty() {
        return notes.to_vec();
    }
    let (from, to) = span(&picked);
    map_selected(notes, ids, |n| n.start = from + (to - (n.start + n.len)))
}

pub fn flip_pitch(notes: &[Note], ids: &Ids) -> Vec<Note> {
    let pitches: Vec<f64> = notes
        .iter()
        .filter(|n| ids.contains(&n.id))
        .map(|n| n.pitch)
        .collect();
    if pitches.is_empty() {
        return notes.to_vec();
    }
    let sum = pitches.iter().copied().fold(f64::INFINITY, f64::min)
        + pitches.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    map_selected(notes, ids, |n| n.pitch = clamp_pitch(sum - n.pitch))
}

pub fn velocity_ramp(notes: &[Note], ids: &Ids, from: f64, to: f64) -> Vec<Note> {
    let mut ordered: Vec<&Note> = notes.iter().filter(|n| ids.contains(&n.id)).collect();
    ordered.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then(a.pitch.total_cmp(&b.pitch))
    });
    let index: HashMap<String, usize> = ordered
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();
    let last = ordered.len().saturating_sub(1).max(1) as f64;
    map_selected(notes, ids, |n| {
        let i = index.get(&n.id).copied().unwrap_or(0) as f64;
        n.vel = clamp_vel(from + (to - from) * i / last);
    })
}

pub fn snap_to_scale(notes: &[Note], ids: &Ids, root: i32, intervals: &[u8]) -> Vec<Note> {
    if intervals.is_empty() {
        return notes.to_vec();
    }
    let in_key = |p: i32| intervals.contains(&((p - root).rem_euclid(12) as u8));
    map_selected(notes, ids, |n| {
        let p = n.pitch.round() as i32;
        if in_key(p) {
            return;
        }
        for d in 1..=6 {
            if p - d >= 0 && in_key(p - d) {
                n.pitch = (p - d) as f64;
                return;
            }
            if p + d <= 127 && in_key(p + d) {
                n.pitch = (p + d) as f64;
                return;
            }
        }
    })
}

pub fn transpose(notes: &[Note], ids: &Ids, semitones: f64) -> Vec<Note> {
    map_selected(notes, ids, |n| n.pitch = clamp_pitch(n.pitch + semitones))
}

pub fn nudge(notes: &[Note], ids: &Ids, steps: f64) -> Vec<Note> {
    map_selected(notes, ids, |n| n.start = (n.start + steps).max(0.0))
}

/// Ids of notes overlapping a step range and pitch range (either corner order).
pub fn notes_in_box(
    notes: &[Note],
    from_step: f64,
    to_step: f64,
    low_pitch: f64,
    high_pitch: f64,
) -> Ids {
    let (from, to) = (from_step.min(to_step), from_step.max(to_step));
    let (low, high) = (low_pitch.min(high_pitch), low_pitch.max(high_pitch));
    notes
        .iter()
        .filter(|n| n.start < to && n.start + n.len > from && n.pitch >= low && n.pitch <= high)
        .map(|n| n.id.clone())
        .collect()
}

pub fn copy(notes: &[Note], ids: &Ids) -> Vec<NoteShape> {
    let mut picked: Vec<&Note> = notes.iter().filter(|n| ids.contains(&n.id)).collect();
    picked.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then(a.pitch.total_cmp(&b.pitch))
    });
    let Some(first) = picked.first() else {
        return Vec::new();
    };
    let from = first.start;
    picked
        .iter()
        .map(|n| NoteShape {
            pitch: n.pitch,
            start: n.start - from,
            len: n.len,
            vel: n.vel,
        })
        .collect()
}

pub fn paste(notes: &[Note], clip: &[NoteShape], at: f64) -> (Vec<Note>, Ids) {
    let at = at.max(0.0);
    let added: Vec<Note> = clip
        .iter()
        .map(|s| Note {
            id: uid("n"),
            pitch: s.pitch,
            start: at + s.start,
            len: s.len,
            vel: s.vel,
            extra: Default::default(),
        })
        .collect();
    let ids = added.iter().map(|n| n.id.clone()).collect();
    let mut out = notes.to_vec();
    out.extend(added);
    (out, ids)
}

pub fn duplicate(notes: &[Note], ids: &Ids) -> (Vec<Note>, Ids) {
    let picked: Vec<&Note> = notes.iter().filter(|n| ids.contains(&n.id)).collect();
    if picked.is_empty() {
        return (notes.to_vec(), Ids::new());
    }
    let (_, to) = span(&picked);
    paste(notes, &copy(notes, ids), to)
}

/// A piano-roll chord stamp (`chordStamp.ts`): one click places a chord.
pub struct ChordStamp {
    pub name: &'static str,
    /// Semitones above the clicked note; empty for the in-key stamps.
    pub intervals: &'static [i32],
    /// Notes stacked in thirds from the scale (3 = triad, 4 = seventh).
    pub scale_notes: usize,
}

const fn stamp(name: &'static str, intervals: &'static [i32]) -> ChordStamp {
    ChordStamp {
        name,
        intervals,
        scale_notes: 0,
    }
}

pub const CHORD_STAMPS: &[ChordStamp] = &[
    stamp("Single note", &[0]),
    ChordStamp {
        name: "Triad in key",
        intervals: &[],
        scale_notes: 3,
    },
    ChordStamp {
        name: "Seventh in key",
        intervals: &[],
        scale_notes: 4,
    },
    stamp("Major", &[0, 4, 7]),
    stamp("Minor", &[0, 3, 7]),
    stamp("Diminished", &[0, 3, 6]),
    stamp("Augmented", &[0, 4, 8]),
    stamp("Sus2", &[0, 2, 7]),
    stamp("Sus4", &[0, 5, 7]),
    stamp("Major 7", &[0, 4, 7, 11]),
    stamp("Minor 7", &[0, 3, 7, 10]),
    stamp("Dominant 7", &[0, 4, 7, 10]),
    stamp("Add 9", &[0, 4, 7, 14]),
    stamp("Minor 9", &[0, 3, 7, 10, 14]),
    stamp("Power (5th)", &[0, 7, 12]),
    stamp("Octave", &[0, 12]),
];

/// Pitches a stamp places on `pitch`. In-key stamps first snap the clicked
/// note down into the scale, then stack every other scale degree above it;
/// with no scale they fall back to a major (seventh) shape.
pub fn stamp_pitches(stamp: &ChordStamp, pitch: i32, root: i32, scale: &[u8]) -> Vec<i32> {
    let ok = |p: &i32| (0..=127).contains(p);
    if stamp.scale_notes == 0 {
        return stamp
            .intervals
            .iter()
            .map(|i| pitch + i)
            .filter(ok)
            .collect();
    }
    if scale.is_empty() {
        let shape: &[i32] = if stamp.scale_notes >= 4 {
            &[0, 4, 7, 11]
        } else {
            &[0, 4, 7]
        };
        return shape.iter().map(|i| pitch + i).filter(ok).collect();
    }
    let mut degrees: Vec<i32> = scale.iter().map(|&d| d as i32).collect();
    degrees.sort_unstable();
    let class = |p: i32| (p - root).rem_euclid(12);
    let mut current = pitch;
    while !degrees.contains(&class(current)) {
        current -= 1;
    }
    let mut degree = degrees
        .iter()
        .position(|&d| d == class(current))
        .unwrap_or(0);
    let mut out = vec![current];
    while out.len() < stamp.scale_notes {
        for _ in 0..2 {
            let next = (degree + 1) % degrees.len();
            let gap = (degrees[next] - degrees[degree]).rem_euclid(12);
            current += if gap == 0 { 12 } else { gap };
            degree = next;
        }
        out.push(current);
    }
    out.into_iter().filter(ok).collect()
}

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Estimates a key ("A minor") from pitch classes with Krumhansl-style
/// profiles (`detectKey`). `None` without notes.
pub fn detect_key<'a>(notes: impl IntoIterator<Item = &'a Note>) -> Option<String> {
    let mut hist = [0.0f64; 12];
    let mut any = false;
    for n in notes {
        hist[(n.pitch.round() as i64).rem_euclid(12) as usize] += 1.0;
        any = true;
    }
    if !any {
        return None;
    }
    const MAJOR: [f64; 12] = [
        6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
    ];
    const MINOR: [f64; 12] = [
        6.33, 2.68, 3.52, 5.38, 2.6, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
    ];
    let mut best = (f64::NEG_INFINITY, 0, "major");
    for (profile, mode) in [(MAJOR, "major"), (MINOR, "minor")] {
        for root in 0..12 {
            let score: f64 = (0..12).map(|i| hist[(root + i) % 12] * profile[i]).sum();
            if score > best.0 {
                best = (score, root, mode);
            }
        }
    }
    Some(format!("{} {}", NOTE_NAMES[best.1], best.2))
}

/// Name of the chord sounding at `step` (`chordAtStep`).
pub fn chord_at(notes: &[Note], step: f64) -> Option<String> {
    let pitches: Vec<u8> = notes
        .iter()
        .filter(|n| step >= n.start && step < n.start + n.len)
        .map(|n| n.pitch.round().clamp(0.0, 127.0) as u8)
        .collect();
    openbeats_audio::chord::chord_for(&pitches).map(|c| c.name)
}

// ---- Studio tools (docs/STUDIO_PLAN.md, phase 1) ----

/// Small deterministic random source for the generators (same seed, same notes).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    pub fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f64) as usize).min(n.saturating_sub(1))
    }
}

/// Flam: a quieter grace hit `offset` steps before each picked note.
pub fn flam(notes: &[Note], ids: &Ids, offset: f64, level: f64) -> Vec<Note> {
    let offset = offset.max(0.05);
    let mut out = notes.to_vec();
    for n in notes.iter().filter(|n| ids.contains(&n.id)) {
        if n.start - offset < 0.0 {
            continue;
        }
        let mut g = fresh(n, n.start - offset, offset.min(n.len));
        g.vel = clamp_vel(n.vel * level);
        out.push(g);
    }
    out
}

/// Fold to range: moves notes by octaves until they sit in `lo..=hi`.
pub fn fold_to_range(notes: &[Note], ids: &Ids, lo: i32, hi: i32) -> Vec<Note> {
    let (lo, hi) = (lo.min(hi), hi.max(lo + 11));
    map_selected(notes, ids, |n| {
        let mut p = n.pitch.round() as i32;
        while p < lo {
            p += 12;
        }
        while p > hi {
            p -= 12;
        }
        n.pitch = clamp_pitch(p as f64);
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    Saw,
    Square,
}

/// One value of `wave` at phase `t` (cycles), in -1..=1.
pub fn wave_at(wave: Wave, t: f64) -> f64 {
    let ph = t.rem_euclid(1.0);
    match wave {
        Wave::Sine => (ph * std::f64::consts::TAU).sin(),
        Wave::Triangle => 1.0 - 4.0 * (ph - 0.5).abs(),
        Wave::Saw => 2.0 * ph - 1.0,
        Wave::Square => {
            if ph < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
    }
}

/// Wave shaper: sets velocities along a wave across the picked notes' span,
/// `cycles` times, between `low` and `high`.
pub fn shape_velocity(
    notes: &[Note],
    ids: &Ids,
    wave: Wave,
    cycles: f64,
    low: f64,
    high: f64,
) -> Vec<Note> {
    let picked: Vec<&Note> = notes.iter().filter(|n| ids.contains(&n.id)).collect();
    if picked.is_empty() {
        return notes.to_vec();
    }
    let (from, to) = span(&picked);
    let width = (to - from).max(1e-9);
    map_selected(notes, ids, |n| {
        let t = (n.start - from) / width * cycles.max(0.01);
        let k = (wave_at(wave, t) + 1.0) / 2.0;
        n.vel = clamp_vel(low + (high - low) * k);
    })
}

/// Dice settings: random notes in the scale over `steps`, `density` (0..1)
/// of the grid cells filled, within `range` semitones above `low`.
#[derive(Clone, Copy, Debug)]
pub struct DiceOptions<'a> {
    pub steps: f64,
    pub grid: f64,
    pub density: f64,
    pub low: i32,
    pub range: i32,
    pub root: i32,
    pub scale: &'a [u8],
    pub seed: u64,
}

pub fn dice(o: &DiceOptions) -> Vec<Note> {
    let DiceOptions {
        steps,
        grid,
        density,
        low,
        range,
        root,
        scale,
        seed,
    } = *o;
    let mut rng = Rng::new(seed);
    let pool: Vec<i32> = (low..=low + range.max(1))
        .filter(|p| scale.is_empty() || scale.contains(&((p - root).rem_euclid(12) as u8)))
        .collect();
    if pool.is_empty() {
        return Vec::new();
    }
    let grid = grid.max(0.25);
    let mut out = Vec::new();
    let mut at = 0.0;
    while at < steps - 1e-6 {
        if rng.unit() < density {
            let len = grid * (1 + rng.below(3)) as f64;
            out.push(Note {
                id: uid("n"),
                pitch: pool[rng.below(pool.len())] as f64,
                start: at,
                len: len.min(steps - at),
                vel: 0.6 + rng.unit() * 0.4,
                extra: Default::default(),
            });
            at += len;
        } else {
            at += grid;
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thin {
    /// Keep one note in two.
    Half,
    /// Drop every third note.
    DropThird,
    /// Repeat each note once, splitting its length.
    Double,
}

/// Thin out: removes or repeats the picked notes in a fixed pattern, in time order.
pub fn thin_out(notes: &[Note], ids: &Ids, how: Thin) -> Vec<Note> {
    let (mut picked, mut out) = split(notes, ids);
    picked.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then(a.pitch.total_cmp(&b.pitch))
    });
    for (i, n) in picked.into_iter().enumerate() {
        match how {
            Thin::Half if i % 2 == 1 => {}
            Thin::DropThird if i % 3 == 2 => {}
            Thin::Double => {
                let half = (n.len / 2.0).max(MIN_LEN);
                out.push(fresh(&n, n.start, half));
                out.push(fresh(&n, n.start + half, half));
            }
            _ => out.push(n),
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Articulation {
    /// Half length.
    Staccato,
    /// Each note held to just before the next start.
    Tenuto,
    /// Louder on the beat, softer off it.
    Accents,
}

pub fn articulate(notes: &[Note], ids: &Ids, how: Articulation) -> Vec<Note> {
    match how {
        Articulation::Staccato => map_selected(notes, ids, |n| n.len = (n.len / 2.0).max(MIN_LEN)),
        Articulation::Tenuto => {
            let legato = legato(notes, ids);
            map_selected(&legato, ids, |n| n.len = (n.len - 0.1).max(MIN_LEN))
        }
        Articulation::Accents => map_selected(notes, ids, |n| {
            let on_beat = (n.start / 4.0 - (n.start / 4.0).round()).abs() < 1e-6;
            n.vel = clamp_vel(if on_beat { n.vel + 0.2 } else { n.vel - 0.15 });
        }),
    }
}

/// Engine scale for a SCALES entry (generators need one; "Off" uses minor).
fn engine_scale(intervals: &[u8]) -> openbeats_audio::piano_tools::Scale {
    use openbeats_audio::piano_tools::Scale;
    match intervals {
        [0, 2, 4, 5, 7, 9, 11] => Scale::Major,
        [0, 2, 3, 5, 7, 9, 10] => Scale::Dorian,
        [0, 3, 5, 7, 10] => Scale::PentatonicMinor,
        [0, 2, 3, 5, 7, 8, 11] => Scale::HarmonicMinor,
        _ => Scale::NaturalMinor,
    }
}

/// Riff maker: a melody in the key, `bars` long, from the engine's generator.
pub fn riff(root: i32, scale: &[u8], bars: u8, rhythm: u8, octave: u8, seed: u32) -> Vec<Note> {
    use openbeats_audio::melody::{generate, MelodyOptions, Rhythm};
    let options = MelodyOptions {
        root: root.rem_euclid(12) as u8,
        scale: engine_scale(scale),
        bars: bars.max(1),
        rhythm: match rhythm {
            1 => Rhythm::Syncopated,
            2 => Rhythm::Long,
            _ => Rhythm::Straight,
        },
        octave,
        seed,
    };
    generate(&options)
        .into_iter()
        .map(|t| Note {
            id: uid("n"),
            pitch: t.pitch as f64,
            start: t.start as f64,
            len: t.len as f64,
            vel: t.vel as f64,
            extra: Default::default(),
        })
        .collect()
}

/// Progressions: one chord per bar in the key, in a named style
/// (pop, jazz, lofi, trap, house, cinematic, blues).
pub fn progression(root: i32, scale: &[u8], style: &str, bars: usize, octave: u8) -> Vec<Note> {
    let minor = scale.get(2) == Some(&3) || scale.is_empty();
    openbeats_audio::progression::generate(
        root.rem_euclid(12) as u8,
        minor,
        octave,
        style,
        bars,
        4.0,
    )
    .into_iter()
    .flat_map(|bar| {
        let start = bar.start_beat as f64 * 4.0;
        let len = bar.beats as f64 * 4.0;
        bar.pitches.into_iter().map(move |p| Note {
            id: uid("n"),
            pitch: p as f64,
            start,
            len,
            vel: 0.75,
            extra: Default::default(),
        })
    })
    .collect()
}
