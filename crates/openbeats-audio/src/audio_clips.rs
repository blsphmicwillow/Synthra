//! Sample playback for Playlist audio clips.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

fn unity() -> f32 {
    1.0
}

fn empty_samples() -> Arc<Vec<f32>> {
    Arc::new(Vec::new())
}

/// One media clip on the song timeline. PCM is attached by the native command
/// thread before playback, so the callback only reads already-decoded samples.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PlaybackAudioClip {
    pub id: String,
    pub media_hash: String,
    pub media_ext: String,
    pub start_tick: u64,
    pub length_ticks: u64,
    #[serde(default)]
    pub source_offset_ticks: u64,
    #[serde(default = "unity")]
    pub gain: f32,
    #[serde(default)]
    pub pan: f32,
    #[serde(default)]
    pub fade_in: u64,
    #[serde(default)]
    pub fade_out: u64,
    #[serde(default)]
    pub loop_mode: String,
    #[serde(default)]
    pub reversed: bool,
    #[serde(default)]
    pub normalized: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(skip, default = "empty_samples")]
    pub samples: Arc<Vec<f32>>,
    #[serde(skip)]
    pub sample_rate: u32,
    #[serde(skip)]
    pub channels: u16,
    #[serde(skip, default = "unity")]
    pub normalization_gain: f32,
    /// Non-destructive transpose in semitones: the clip reads its source
    /// faster or slower (pitch and speed together), its length unchanged.
    #[serde(default)]
    pub transpose: f32,
    /// Stereo width: 0 is mono, 1 unchanged, up to 2 wider.
    #[serde(default = "unity")]
    pub width: f32,
    /// Polarity flipped.
    #[serde(default)]
    pub invert: bool,
    /// Volume automation over the clip: `(position 0..1, gain 0..2)` points,
    /// sorted; empty means none. Multiplies gain and fades.
    #[serde(default)]
    pub envelope: Vec<(f32, f32)>,
}

/// The envelope's gain at `t` (0..1): linear between points, held at the ends.
pub fn envelope_at(points: &[(f32, f32)], t: f32) -> f32 {
    let Some(first) = points.first() else {
        return 1.0;
    };
    if t <= first.0 {
        return first.1;
    }
    for w in points.windows(2) {
        let ((t0, g0), (t1, g1)) = (w[0], w[1]);
        if t <= t1 {
            let span = (t1 - t0).max(1e-6);
            return g0 + (g1 - g0) * ((t - t0) / span);
        }
    }
    points.last().map_or(1.0, |p| p.1)
}

/// Mixes the clips active at `position_steps` into one stereo frame.
///
/// The function performs no allocation or locking, making it suitable for the
/// CPAL callback. Source decoding and peak analysis happen before playback.
pub fn render_audio_clips(
    clips: &[PlaybackAudioClip],
    position_steps: f32,
    bpm: f32,
) -> (f32, f32) {
    if !position_steps.is_finite() || !bpm.is_finite() || bpm <= 0.0 {
        return (0.0, 0.0);
    }

    let seconds_per_step = 15.0 / bpm;
    let mut left = 0.0;
    let mut right = 0.0;
    for clip in clips {
        if clip.muted || clip.length_ticks == 0 || clip.sample_rate == 0 {
            continue;
        }
        let channels = clip.channels.max(1) as usize;
        let frames = clip.samples.len() / channels;
        if frames == 0 {
            continue;
        }

        let start = clip.start_tick as f32 / 120.0;
        let length = clip.length_ticks as f32 / 120.0;
        let progress = position_steps - start;
        if progress < 0.0 || progress >= length {
            continue;
        }

        let source_offset = clip.source_offset_ticks as f32 / 120.0 * seconds_per_step;
        let rate = if clip.transpose != 0.0 {
            2f32.powf(clip.transpose.clamp(-24.0, 24.0) / 12.0)
        } else {
            1.0
        };
        let progress_seconds = progress * seconds_per_step * rate;
        let duration_seconds = frames as f32 / clip.sample_rate as f32;
        let loop_source = clip.loop_mode == "loop";
        let source_seconds = if clip.reversed {
            let segment_end =
                (source_offset + length * seconds_per_step * rate).min(duration_seconds);
            segment_end - progress_seconds - 1.0 / clip.sample_rate as f32
        } else {
            source_offset + progress_seconds
        };
        let source_seconds = if loop_source && duration_seconds > 0.0 {
            source_seconds.rem_euclid(duration_seconds)
        } else {
            source_seconds
        };
        if source_seconds < 0.0 || source_seconds >= duration_seconds {
            continue;
        }

        let source_frame = source_seconds * clip.sample_rate as f32;
        let frame_a = (source_frame.floor() as usize).min(frames - 1);
        let frame_b = if loop_source {
            (frame_a + 1) % frames
        } else {
            (frame_a + 1).min(frames - 1)
        };
        let fraction = source_frame.fract();
        let channel_sample = |channel: usize| {
            let channel = channel.min(channels - 1);
            let a = clip.samples[frame_a * channels + channel];
            let b = clip.samples[frame_b * channels + channel];
            a + (b - a) * fraction
        };
        let (mut clip_left, mut clip_right) = if channels == 1 {
            let sample = channel_sample(0);
            (sample, sample)
        } else {
            (channel_sample(0), channel_sample(1))
        };

        if clip.width != 1.0 {
            let width = clip.width.clamp(0.0, 2.0);
            let mid = (clip_left + clip_right) * 0.5;
            let side = (clip_left - clip_right) * 0.5 * width;
            clip_left = mid + side;
            clip_right = mid - side;
        }
        if clip.invert {
            clip_left = -clip_left;
            clip_right = -clip_right;
        }

        let progress_ticks = progress * 120.0;
        let remaining_ticks = length * 120.0 - progress_ticks;
        let mut envelope = 1.0f32;
        if clip.fade_in > 0 {
            envelope = envelope.min(progress_ticks / clip.fade_in as f32);
        }
        if clip.fade_out > 0 {
            envelope = envelope.min(remaining_ticks / clip.fade_out as f32);
        }
        let gain = clip.gain.clamp(0.0, 4.0)
            * if clip.normalized {
                clip.normalization_gain.max(0.0)
            } else {
                1.0
            }
            * envelope.clamp(0.0, 1.0)
            * if clip.envelope.is_empty() {
                1.0
            } else {
                envelope_at(&clip.envelope, progress / length).clamp(0.0, 2.0)
            };

        let pan = clip.pan.clamp(-1.0, 1.0);
        if channels == 1 {
            let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
            clip_left *= angle.cos() * std::f32::consts::SQRT_2;
            clip_right *= angle.sin() * std::f32::consts::SQRT_2;
        } else if pan < 0.0 {
            clip_right *= 1.0 + pan;
        } else if pan > 0.0 {
            clip_left *= 1.0 - pan;
        }
        left += clip_left * gain;
        right += clip_right * gain;
    }
    (left, right)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(samples: Vec<f32>) -> PlaybackAudioClip {
        PlaybackAudioClip {
            id: "audio-1".into(),
            media_hash: "a".repeat(64),
            media_ext: "wav".into(),
            start_tick: 0,
            length_ticks: 960,
            source_offset_ticks: 0,
            gain: 1.0,
            pan: 0.0,
            fade_in: 0,
            fade_out: 0,
            loop_mode: "off".into(),
            reversed: false,
            normalized: false,
            muted: false,
            samples: Arc::new(samples),
            sample_rate: 8,
            channels: 1,
            normalization_gain: 1.0,
            transpose: 0.0,
            width: 1.0,
            invert: false,
            envelope: Vec::new(),
        }
    }

    #[test]
    fn envelope_interpolates_and_holds_its_ends() {
        let pts = [(0.25, 0.0), (0.75, 2.0)];
        assert_eq!(envelope_at(&[], 0.5), 1.0);
        assert_eq!(envelope_at(&pts, 0.0), 0.0);
        assert!((envelope_at(&pts, 0.5) - 1.0).abs() < 1e-6);
        assert_eq!(envelope_at(&pts, 1.0), 2.0);
    }

    #[test]
    fn clip_effects_are_non_destructive_and_off_by_default() {
        // A ramp source so the read position shows in the output.
        let ramp: Vec<f32> = (0..64).map(|i| i as f32 / 64.0).collect();
        let at = |c: &PlaybackAudioClip, step: f32| {
            render_audio_clips(std::slice::from_ref(c), step, 120.0).0
        };
        let plain = clip(ramp.clone());
        // Defaults change nothing: the same as before these fields existed.
        let base = at(&plain, 1.0);
        // An octave up reads the source twice as fast.
        let mut up = plain.clone();
        up.transpose = 12.0;
        assert!(
            (at(&up, 1.0) - 2.0 * base).abs() < 0.02,
            "{} vs {}",
            at(&up, 1.0),
            base
        );
        // Polarity.
        let mut inv = plain.clone();
        inv.invert = true;
        assert_eq!(at(&inv, 1.0), -base);
        // Volume automation: silent at the start, full at the end.
        let mut env = plain.clone();
        env.envelope = vec![(0.0, 0.0), (1.0, 1.0)];
        assert_eq!(at(&env, 0.0), 0.0);
        assert!(at(&env, 4.0) > 0.0 && at(&env, 4.0) < at(&plain, 4.0));
        // Width 0 makes a stereo clip mono.
        let mut st = clip(vec![1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0]);
        st.channels = 2;
        st.width = 0.0;
        let (l, r) = render_audio_clips(&[st], 0.2, 120.0);
        assert!(l.abs() < 1e-6 && r.abs() < 1e-6);
    }

    #[test]
    fn plays_and_trims_audio_at_timeline_boundaries() {
        let audio = clip(vec![0.25; 8]);
        let (left, right) = render_audio_clips(&[audio], 0.5, 120.0);
        assert!((left - 0.25).abs() < 1e-6);
        assert!((right - 0.25).abs() < 1e-6);
        assert_eq!(
            render_audio_clips(&[clip(vec![0.25; 8])], 8.0, 120.0),
            (0.0, 0.0)
        );
    }

    #[test]
    fn loops_the_source_and_applies_fades() {
        let mut audio = clip(vec![0.5; 4]);
        audio.length_ticks = 960;
        audio.loop_mode = "loop".into();
        audio.fade_in = 120;
        audio.fade_out = 120;
        let (start_l, _) = render_audio_clips(&[audio.clone()], 0.0, 120.0);
        let (loop_l, _) = render_audio_clips(&[audio.clone()], 5.0, 120.0);
        let (end_l, _) = render_audio_clips(&[audio], 7.99, 120.0);
        assert_eq!(start_l, 0.0);
        assert!((loop_l - 0.5).abs() < 1e-6);
        assert!(end_l < 0.01);
    }
}
