//! Band-limited wavetables for the Wavetable instrument.
//!
//! A table is a row of single-cycle frames; the instrument's Tone knob picks
//! a position along the row and morphs between neighbouring frames. Each
//! frame is kept at eight mip levels, each holding only the harmonics that
//! stay below half the sample rate for the notes that use it, so high notes
//! do not alias. No level is shorter than 256 samples, so the harmonics it
//! keeps are read cleanly.
//!
//! The built-in table is built the first time a Wavetable channel plays, and
//! an imported one when it is loaded: nothing is allocated for a song that
//! has no Wavetable channel. All the work happens off the audio thread; the
//! voice only reads.

use rustfft::{num_complex::Complex32, FftPlanner};
use std::sync::{Arc, OnceLock};

/// Samples in one frame at the largest size, as in most wavetable formats.
pub const FRAME: usize = 2048;
/// Mip levels per frame: level L keeps harmonics below `(FRAME / 2) >> L`.
const LEVELS: usize = 8;
/// Smallest table length: shorter tables would dull their top harmonics
/// under linear interpolation.
const MIN_LEN: usize = 256;
/// Frames kept from an imported file (a 2048 × 256 table would be 2 MB of
/// mip levels for little audible gain).
pub const MAX_FRAMES: usize = 64;

pub struct Wavetable {
    /// `frames[f][level]` holds `max(FRAME >> level, MIN_LEN)` samples.
    frames: Vec<[Vec<f32>; LEVELS]>,
}

impl std::fmt::Debug for Wavetable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Wavetable({} frames)", self.frames.len())
    }
}

impl Wavetable {
    /// Builds a table from consecutive single-cycle frames of `FRAME`
    /// samples, or, when `samples` is not a whole number of frames, from the
    /// whole of `samples` as one cycle.
    pub fn from_samples(samples: &[f32]) -> Result<Self, String> {
        if samples.len() < 8 {
            return Err("the file is too short to be a wavetable".into());
        }
        let cycles: Vec<Vec<f32>> = if samples.len() % FRAME == 0 {
            samples
                .chunks_exact(FRAME)
                .take(MAX_FRAMES)
                .map(<[f32]>::to_vec)
                .collect()
        } else {
            vec![resample_cycle(samples, FRAME)]
        };
        Ok(Self::from_cycles(&cycles))
    }

    fn from_cycles(cycles: &[Vec<f32>]) -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(FRAME);
        let mut frames: Vec<[Vec<f32>; LEVELS]> = cycles
            .iter()
            .map(|cycle| {
                let mut spectrum: Vec<Complex32> =
                    cycle.iter().map(|&s| Complex32::new(s, 0.0)).collect();
                forward.process(&mut spectrum);
                std::array::from_fn(|level| band_limited(&spectrum, level, &mut planner))
            })
            .collect();
        // One gain for the whole table, so morphing does not jump in level.
        let peak = frames
            .iter()
            .flat_map(|f| f[0].iter())
            .fold(0f32, |m, s| m.max(s.abs()));
        if peak > 1e-6 {
            let g = 0.9 / peak;
            for frame in &mut frames {
                for level in frame.iter_mut() {
                    level.iter_mut().for_each(|s| *s *= g);
                }
            }
        }
        Self { frames }
    }

    /// The built-in table: sine, triangle, saw, square, narrow pulse, an
    /// organ, a hollow formant and a bright buzz, in that order.
    pub fn builtin() -> Arc<Wavetable> {
        static TABLE: OnceLock<Arc<Wavetable>> = OnceLock::new();
        TABLE
            .get_or_init(|| {
                let shapes: [fn(f32) -> f32; 8] = [
                    |p| (std::f32::consts::TAU * p).sin(),
                    |p| 1.0 - 4.0 * (p - 0.5).abs(),
                    |p| 2.0 * p - 1.0,
                    |p| if p < 0.5 { 1.0 } else { -1.0 },
                    |p| if p < 0.2 { 1.0 } else { -0.25 },
                    |p| {
                        let t = std::f32::consts::TAU * p;
                        t.sin()
                            + 0.5 * (2.0 * t).sin()
                            + 0.3 * (4.0 * t).sin()
                            + 0.2 * (8.0 * t).sin()
                    },
                    |p| {
                        let t = std::f32::consts::TAU * p;
                        (t.sin() * 0.3 + (3.0 * t).sin() + (5.0 * t).sin() * 0.6) * (t * 0.5).sin()
                    },
                    |p| {
                        let t = std::f32::consts::TAU * p;
                        (t.sin() * 6.0).tanh() * 0.6 + (2.0 * p - 1.0) * 0.4
                    },
                ];
                let cycles: Vec<Vec<f32>> = shapes
                    .iter()
                    .map(|f| (0..FRAME).map(|i| f(i as f32 / FRAME as f32)).collect())
                    .collect();
                Arc::new(Self::from_cycles(&cycles))
            })
            .clone()
    }

    pub fn frames(&self) -> usize {
        self.frames.len()
    }

    /// The level whose harmonics all stay under Nyquist at `frequency`.
    #[inline]
    pub fn level_for(frequency: f32, sample_rate: f32) -> usize {
        // Level L keeps harmonics below (FRAME / 2) >> L.
        let highest = (sample_rate * 0.5 / frequency.max(1.0)).max(1.0);
        let ratio = (FRAME / 2) as f32 / highest;
        if ratio <= 1.0 {
            0
        } else {
            (ratio.log2().ceil() as usize).min(LEVELS - 1)
        }
    }

    /// One sample at `phase` (0..1) and `position` (0..1 along the frames).
    #[inline]
    pub fn sample(&self, position: f32, phase: f32, level: usize) -> f32 {
        let last = self.frames.len() - 1;
        let x = position.clamp(0.0, 1.0) * last as f32;
        let i = (x as usize).min(last);
        let t = x - i as f32;
        let a = read(&self.frames[i][level], phase);
        if t <= 0.0 || i == last {
            return a;
        }
        let b = read(&self.frames[i + 1][level], phase);
        a + (b - a) * t
    }
}

#[inline]
fn read(table: &[f32], phase: f32) -> f32 {
    let n = table.len();
    let x = phase * n as f32;
    let i = x as usize % n;
    let t = x - x.floor();
    let a = table[i];
    let b = table[(i + 1) % n];
    a + (b - a) * t
}

/// The cycle at one size, keeping only the harmonics that size can hold.
fn band_limited(spectrum: &[Complex32], level: usize, planner: &mut FftPlanner<f32>) -> Vec<f32> {
    let n = (FRAME >> level).max(MIN_LEN);
    let keep = (FRAME / 2) >> level;
    let scale = n as f32 / FRAME as f32;
    let mut bins = vec![Complex32::new(0.0, 0.0); n];
    // DC is dropped; harmonic `keep` itself would sit on Nyquist.
    for k in 1..keep.min(n / 2) {
        bins[k] = spectrum[k] * scale;
        bins[n - k] = spectrum[FRAME - k] * scale;
    }
    planner.plan_fft_inverse(n).process(&mut bins);
    bins.iter().map(|c| c.re / n as f32).collect()
}

/// Linear resampling of one cycle of any length to `n` samples.
fn resample_cycle(samples: &[f32], n: usize) -> Vec<f32> {
    let len = samples.len();
    (0..n)
        .map(|i| {
            let x = i as f32 * len as f32 / n as f32;
            let j = x as usize;
            let t = x - j as f32;
            let a = samples[j % len];
            let b = samples[(j + 1) % len];
            a + (b - a) * t
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn a_sine_frame_stays_a_sine_at_every_level() {
        let table = Wavetable::from_samples(
            &(0..FRAME)
                .map(|i| (std::f32::consts::TAU * i as f32 / FRAME as f32).sin())
                .collect::<Vec<_>>(),
        )
        .unwrap();
        for level in 0..LEVELS {
            for k in 0..16 {
                let phase = k as f32 / 16.0;
                let want = 0.9 * (std::f32::consts::TAU * phase).sin();
                let got = table.sample(0.0, phase, level);
                assert!((got - want).abs() < 0.02, "level {level}: {got} vs {want}");
            }
        }
    }

    /// Magnitude of harmonic `h` in one cycle sampled at `n` points.
    fn harmonic(cycle: &[f32], h: usize) -> f32 {
        let n = cycle.len() as f32;
        let (mut re, mut im) = (0f32, 0f32);
        for (i, &x) in cycle.iter().enumerate() {
            let a = std::f32::consts::TAU * h as f32 * i as f32 / n;
            re += x * a.cos();
            im -= x * a.sin();
        }
        (re * re + im * im).sqrt() * 2.0 / n
    }

    #[test]
    fn high_levels_drop_the_upper_harmonics() {
        let table = Wavetable::builtin();
        // Frame 2 is the saw, full of harmonics; level 7 keeps only 1..=7.
        let cycle = |level: usize| {
            (0..512)
                .map(|i| table.sample(2.0 / 7.0, i as f32 / 512.0, level))
                .collect::<Vec<_>>()
        };
        let (full, thin) = (cycle(0), cycle(7));
        for h in [1, 3, 7] {
            assert!(harmonic(&thin, h) > harmonic(&full, h) * 0.8, "h{h} kept");
        }
        for h in [12, 20, 40] {
            assert!(
                harmonic(&full, h) > 0.008,
                "level 0 has h{h}: {}",
                harmonic(&full, h)
            );
            assert!(
                harmonic(&thin, h) < 0.005,
                "level 7 drops h{h}: {}",
                harmonic(&thin, h)
            );
        }
        assert!(rms(&thin) > 0.3, "still a strong saw");
    }

    #[test]
    fn levels_keep_notes_under_nyquist() {
        assert_eq!(Wavetable::level_for(20.0, 48_000.0), 0);
        // 1 kHz at 48 kHz: 24 harmonics fit, level 6 keeps 15.
        let level = Wavetable::level_for(1_000.0, 48_000.0);
        assert!(((FRAME / 2) >> level) as f32 * 1_000.0 <= 24_000.0);
        assert_eq!(Wavetable::level_for(20_000.0, 48_000.0), LEVELS - 1);
    }

    #[test]
    fn imports_frames_or_one_cycle_and_morphs_between_frames() {
        let two: Vec<f32> = (0..FRAME * 2)
            .map(|i| if i < FRAME { 1.0 } else { -1.0 })
            .collect();
        // DC is dropped, so two constant frames are silent: use real cycles.
        assert!(Wavetable::from_samples(&two).unwrap().frames() == 2);
        let odd: Vec<f32> = (0..300)
            .map(|i| (std::f32::consts::TAU * i as f32 / 300.0).sin())
            .collect();
        let one = Wavetable::from_samples(&odd).unwrap();
        assert_eq!(one.frames(), 1);
        assert!((one.sample(0.5, 0.25, 0) - 0.9).abs() < 0.02);
        assert!(Wavetable::from_samples(&[0.0; 3]).is_err());
        let many = vec![0.1f32; FRAME * (MAX_FRAMES + 10)];
        assert_eq!(Wavetable::from_samples(&many).unwrap().frames(), MAX_FRAMES);

        let table = Wavetable::builtin();
        let mid = table.sample(0.5 / 7.0, 0.1, 0);
        let (a, b) = (table.sample(0.0, 0.1, 0), table.sample(1.0 / 7.0, 0.1, 0));
        assert!(
            (mid - (a + b) / 2.0).abs() < 1e-4,
            "halfway between sine and triangle"
        );
    }
}
