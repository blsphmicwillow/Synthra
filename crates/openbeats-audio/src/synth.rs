//! Synth voices for the native engine.
//!
//! These are compact procedural voices, one per channel preset, with the same
//! parameter names the React instruments use (attack, decay, release, tone).
//! They are intentionally simple: a native voice is a starting point for
//! parity, not a claim that the Web Audio instruments have been replaced
//! sample-for-sample.

use std::f32::consts::PI;

use crate::sequencer::PlaybackChannel;

/// The channel-preset ids from `src/model/types.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Kick,
    Snare,
    Hat,
    OpenHat,
    Clap,
    Tom,
    Rim,
    Bass,
    Sub,
    FmBass,
    Lead,
    Keys,
    Glass,
    Choir,
    Chords,
    Pluck,
    Pad,
    Fx,
    Sample,
    Anvil,
    Prism,
    Sundial,
    Cordwood,
    VectorNine,
    AcidWell,
    Dice,
    DustDevil,
    Chatter,
    HammerFelt,
    Wavetable,
}

impl Preset {
    pub fn from_id(id: &str) -> Self {
        match id {
            "kick" => Preset::Kick,
            "snare" => Preset::Snare,
            "hat" => Preset::Hat,
            "openhat" => Preset::OpenHat,
            "clap" => Preset::Clap,
            "tom" => Preset::Tom,
            "rim" => Preset::Rim,
            "bass" => Preset::Bass,
            "sub" => Preset::Sub,
            "fmbass" => Preset::FmBass,
            "lead" => Preset::Lead,
            "keys" => Preset::Keys,
            "glass" => Preset::Glass,
            "choir" => Preset::Choir,
            "chords" => Preset::Chords,
            "pluck" => Preset::Pluck,
            "pad" => Preset::Pad,
            "fx" => Preset::Fx,
            "anvil" => Preset::Anvil,
            "prism" => Preset::Prism,
            "sundial" => Preset::Sundial,
            "cordwood" => Preset::Cordwood,
            "vector9" => Preset::VectorNine,
            "acidwell" => Preset::AcidWell,
            "dice" => Preset::Dice,
            "dustdevil" => Preset::DustDevil,
            "chatter" => Preset::Chatter,
            "hammerfelt" => Preset::HammerFelt,
            "wavetable" => Preset::Wavetable,
            _ => Preset::Sample,
        }
    }

    /// True for the voices that need a pitched oscillator rather than a burst.
    fn pitched(self) -> bool {
        matches!(
            self,
            Preset::Bass
                | Preset::Sub
                | Preset::FmBass
                | Preset::Lead
                | Preset::Keys
                | Preset::Glass
                | Preset::Choir
                | Preset::Chords
                | Preset::Pluck
                | Preset::Pad
                | Preset::Kick
                | Preset::Tom
                | Preset::Anvil
                | Preset::Prism
                | Preset::Sundial
                | Preset::Cordwood
                | Preset::VectorNine
                | Preset::AcidWell
                | Preset::Dice
                | Preset::DustDevil
                | Preset::Chatter
                | Preset::HammerFelt
                | Preset::Wavetable
        )
    }
}

/// Deterministic white noise, one generator per voice.
#[derive(Clone, Copy, Debug)]
struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    #[inline]
    fn next(&mut self) -> f32 {
        // xorshift32
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

#[derive(Clone, Copy, Debug)]
struct Adsr {
    attack_sec: f32,
    decay_sec: f32,
    sustain: f32,
    release_sec: f32,
    elapsed: f32,
    held_for: f32,
}

impl Adsr {
    #[inline]
    fn level(&self) -> f32 {
        if self.elapsed < self.attack_sec {
            if self.attack_sec <= 0.0 {
                1.0
            } else {
                self.elapsed / self.attack_sec
            }
        } else if self.elapsed < self.attack_sec + self.decay_sec {
            let t = (self.elapsed - self.attack_sec) / self.decay_sec.max(1e-6);
            1.0 - (1.0 - self.sustain) * t
        } else if self.elapsed < self.held_for {
            self.sustain
        } else {
            let t = (self.elapsed - self.held_for) / self.release_sec.max(1e-5);
            (self.sustain * (1.0 - t)).max(0.0)
        }
    }

    #[inline]
    fn finished(&self) -> bool {
        self.elapsed > self.held_for + self.release_sec
    }
}

/// Decoded audio played by a `sample` channel: interleaved frames.
pub struct SampleData {
    pub samples: std::sync::Arc<Vec<f32>>,
    pub channels: usize,
    pub sample_rate: f32,
}

impl std::fmt::Debug for SampleData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "SampleData({} frames, {} Hz)",
            self.frames(),
            self.sample_rate
        )
    }
}

impl SampleData {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }

    /// Linear-interpolated stereo frame at a fractional position.
    #[inline]
    fn frame(&self, pos: f64) -> Option<(f32, f32)> {
        let ch = self.channels.max(1);
        let i = pos as usize;
        if i + 1 >= self.frames() {
            return None;
        }
        let t = (pos - i as f64) as f32;
        let at = |f: usize, c: usize| self.samples[f * ch + c.min(ch - 1)];
        let l = at(i, 0) + (at(i + 1, 0) - at(i, 0)) * t;
        let r = at(i, 1) + (at(i + 1, 1) - at(i, 1)) * t;
        Some((l, r))
    }
}

#[derive(Clone, Debug)]
pub struct Voice {
    preset: Preset,
    frequency: f32,
    velocity: f32,
    gain: f32,
    pan_left: f32,
    pan_right: f32,
    tone: f32,
    phase: f32,
    phase2: f32,
    adsr: Adsr,
    noise: Noise,
    filter: f32,
    /// The tone low-pass coefficient, fixed for the life of the note.
    filter_coef: f32,
    /// Stable per-channel seed for the generative Dice voice.
    variant: u32,
    sample_rate: f32,
    active: bool,
    /// MIDI pitch, so a held audition can be released by note-off.
    pitch: u8,
    sample: Option<std::sync::Arc<SampleData>>,
    sample_pos: f64,
    sample_step: f64,
    /// The Wavetable instrument's table and the mip level for this note.
    wavetable: Option<std::sync::Arc<crate::wavetable::Wavetable>>,
    wavetable_level: usize,
    /// Live pitch bend as a frequency factor (MPE or the pitch wheel).
    bend: f32,
    /// Live pressure as a level factor, 1.0 (none) to 1.5 (full).
    press: f32,
}

impl Voice {
    fn silent() -> Self {
        Self {
            preset: Preset::Sample,
            frequency: 440.0,
            velocity: 0.0,
            gain: 0.0,
            pan_left: 0.0,
            pan_right: 0.0,
            tone: 0.5,
            phase: 0.0,
            phase2: 0.0,
            adsr: Adsr {
                attack_sec: 0.0,
                decay_sec: 0.1,
                sustain: 0.7,
                release_sec: 0.1,
                elapsed: 0.0,
                held_for: 0.0,
            },
            noise: Noise::new(1),
            filter: 0.0,
            filter_coef: 0.0,
            variant: 0,
            sample_rate: 48_000.0,
            active: false,
            pitch: 0,
            sample: None,
            sample_pos: 0.0,
            sample_step: 1.0,
            wavetable: None,
            wavetable_level: 0,
            bend: 1.0,
            press: 1.0,
        }
    }

    #[inline]
    fn osc(&mut self) -> f32 {
        let dt = self.frequency * self.bend / self.sample_rate;
        self.phase = (self.phase + dt).fract();
        self.phase2 = (self.phase2 + dt * 1.005).fract();
        let p = self.phase;
        let p2 = self.phase2;
        match self.preset {
            Preset::Sub | Preset::Kick => (2.0 * PI * p).sin(),
            // Tone picks the position along the table.
            Preset::Wavetable => match &self.wavetable {
                Some(table) => table.sample(self.tone, p, self.wavetable_level),
                None => (2.0 * PI * p).sin(),
            },
            Preset::Bass => (2.0 * p - 1.0) * 0.7 + (2.0 * PI * p).sin() * 0.3,
            Preset::FmBass => {
                let index = 1.8 + self.tone * 3.2;
                let modulator = (2.0 * PI * p * 2.0).sin() * index;
                (2.0 * PI * p + modulator).sin() * 0.85 + (2.0 * PI * p * 0.5).sin() * 0.3
            }
            Preset::Choir => {
                (2.0 * PI * p).sin()
                    + (2.0 * PI * p * 2.0).sin() * 0.42
                    + (2.0 * PI * p * 3.0).sin() * 0.24
                    + (2.0 * PI * p * 4.01).sin() * 0.12
                    + (2.0 * PI * p2 * 2.0).sin() * 0.1
            }
            Preset::Lead => (2.0 * p - 1.0) * 0.6 + (2.0 * p2 - 1.0) * 0.4,
            Preset::Keys => (2.0 * PI * p).sin() + (2.0 * PI * p * 3.0).sin() * 0.18,
            Preset::Glass => {
                (2.0 * PI * p).sin()
                    + (2.0 * PI * p * 2.01).sin() * 0.24
                    + (2.0 * PI * p * 3.99).sin() * 0.13
            }
            Preset::Chords => {
                (2.0 * p - 1.0) * 0.35 + (2.0 * p2 - 1.0) * 0.35 + (2.0 * PI * p).sin() * 0.3
            }
            Preset::Pluck => (2.0 * p - 1.0) * 0.8 + (2.0 * PI * p).sin() * 0.2,
            Preset::Pad => (2.0 * p - 1.0) * 0.35 + (2.0 * p2 - 1.0) * 0.35,
            Preset::Tom => (2.0 * PI * p).sin(),
            Preset::Fx => self.noise.next() * 0.5 + (2.0 * PI * p).sin() * 0.5,
            Preset::Anvil => {
                let ring = (2.0 * PI * p * 2.7).sin() * 0.22
                    + (2.0 * PI * p * 4.13).sin() * 0.14
                    + (2.0 * PI * p * 5.9).sin() * 0.08;
                (2.0 * PI * p).sin() + ring * (0.3 + self.tone * 0.7)
            }
            Preset::Prism => {
                let ratios = [1.0, 2.01, 3.02, 4.05, 5.12, 7.06, 9.1];
                let mut sum = 0.0;
                for (i, ratio) in ratios.iter().enumerate() {
                    let level = 0.55 / (i as f32 + 1.4);
                    sum += (2.0 * PI * p * ratio + i as f32 * 0.4).sin() * level;
                }
                sum * (0.7 + self.tone * 0.8)
            }
            Preset::Sundial => {
                (2.0 * p - 1.0) * 0.45
                    + (2.0 * p2 - 1.0) * 0.3
                    + (2.0 * PI * p * 0.5).sin() * 0.2
                    + (2.0 * PI * p * 1.5).sin() * 0.12
            }
            Preset::Cordwood => {
                let life = 1.0
                    - (self.adsr.elapsed / (self.adsr.held_for + self.adsr.release_sec + 0.25))
                        .clamp(0.0, 1.0);
                let exciter = if self.adsr.elapsed < 0.04 {
                    self.noise.next() * 0.5
                } else {
                    0.0
                };
                ((2.0 * p - 1.0) * 0.5
                    + (2.0 * PI * p * 2.0).sin() * 0.25
                    + (2.0 * PI * p * 3.01).sin() * 0.15
                    + exciter)
                    * (0.25 + life * 0.75)
            }
            Preset::VectorNine => {
                let index = 1.0 + self.tone * 4.0;
                let mod_a = (2.0 * PI * p * 2.0).sin() * index;
                let mod_b = (2.0 * PI * p * 3.01).sin() * index * 0.4;
                (2.0 * PI * p + mod_a + mod_b).sin() * 0.7 + (2.0 * p - 1.0) * 0.2
            }
            Preset::AcidWell => {
                let saw = 2.0 * p - 1.0;
                let square = if p < 0.5 { 1.0 } else { -1.0 };
                ((saw * 0.7 + square * 0.3) * (1.0 + self.tone * 2.0)).tanh() * 0.8
            }
            Preset::Dice => {
                let wave = match self.variant % 3 {
                    0 => 2.0 * p - 1.0,
                    1 => (2.0 * PI * p).sin(),
                    _ => {
                        if p < 0.5 {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                };
                let detune = 1.0 + ((self.variant >> 8) & 0xff) as f32 / 2550.0 - 0.05;
                wave * 0.55
                    + (2.0 * PI * p * detune).sin() * 0.25
                    + (2.0 * PI * p * 0.5).sin() * 0.2
            }
            Preset::DustDevil => {
                let cloud = (2.0 * PI * p * 0.25).sin().abs();
                self.noise.next() * (0.4 + cloud * 0.35) + (2.0 * PI * p).sin() * 0.2
            }
            Preset::Chatter => {
                let vowel = 0.8 + self.tone * 0.6;
                (2.0 * PI * p).sin() * 0.45
                    + (2.0 * PI * p * 3.0).sin() * 0.22 * vowel
                    + (2.0 * PI * p * 5.0).sin() * 0.12 * vowel
                    + self.noise.next() * 0.05
            }
            Preset::HammerFelt => {
                let ratios = [1.0, 2.0, 3.0, 4.02, 5.05, 6.08, 7.16];
                let falloff = hammer_falloff();
                let mut sum = 0.0;
                for (i, ratio) in ratios.iter().enumerate() {
                    sum += (2.0 * PI * p * ratio).sin() / falloff[i];
                }
                sum * 0.75 + self.noise.next() * 0.03
            }
            _ => self.noise.next(),
        }
    }

    #[inline]
    fn next_frame(&mut self) -> Option<(f32, f32)> {
        if !self.active {
            return None;
        }
        let env = self.adsr.level();
        self.adsr.elapsed += 1.0 / self.sample_rate;
        // Only the envelope schedule ends a voice: the first sample of an
        // attack legitimately has a level of zero.
        if self.adsr.finished() {
            self.active = false;
            return None;
        }

        if let Some(data) = &self.sample {
            let Some((l, r)) = data.frame(self.sample_pos) else {
                self.active = false;
                return None;
            };
            self.sample_pos += self.sample_step * self.bend as f64;
            let amp = env * self.velocity * self.gain * self.press * 0.95;
            return Some((
                l * amp * self.pan_left * 1.414,
                r * amp * self.pan_right * 1.414,
            ));
        }

        let mut sample = if self.preset.pitched() {
            self.osc()
        } else {
            self.noise.next()
        };

        // Tone is a one-pole low-pass in 200 Hz .. 12 kHz, like the channel knob.
        let coef = self.filter_coef;
        self.filter = sample * (1.0 - coef) + self.filter * coef;
        sample = self.filter;

        // Percussive pitch drop for the kick and the modelled drum shell.
        if matches!(self.preset, Preset::Kick | Preset::Anvil) {
            self.frequency = (self.frequency * 0.9995).max(45.0);
        }

        let amp = env * self.velocity * self.gain * self.press;
        Some((sample * amp * self.pan_left, sample * amp * self.pan_right))
    }
}

/// `(i + 1)^1.35` for HammerFelt's seven partials, worked out once.
fn hammer_falloff() -> &'static [f32; 7] {
    static TABLE: std::sync::OnceLock<[f32; 7]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|i| (i as f32 + 1.0).powf(1.35)))
}

/// The tone knob's one-pole low-pass coefficient (200 Hz .. 12 kHz).
fn tone_coef(tone: f32, sample_rate: f32) -> f32 {
    let cutoff = 200.0 + tone.clamp(0.0, 1.0).powf(2.0) * 11_800.0;
    (-2.0 * PI * cutoff / sample_rate).exp()
}

/// A fixed-size pool: allocation-free in the callback, oldest voice stolen.
pub struct VoicePool {
    voices: Vec<Voice>,
    sample_rate: f32,
    next_seed: u32,
    /// How many voices are sounding, so silent pools cost almost nothing.
    live: usize,
}

impl VoicePool {
    pub fn new(sample_rate: f32, max_voices: usize) -> Self {
        Self {
            voices: vec![Voice::silent(); max_voices.max(1)],
            sample_rate,
            next_seed: 0x9e37_79b9,
            live: 0,
        }
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    pub fn all_notes_off(&mut self) {
        for voice in &mut self.voices {
            voice.active = false;
        }
        self.live = 0;
    }

    /// Releases held voices of `pitch` (MIDI note-off). The attack and decay
    /// finish first so the envelope never jumps; then the release runs.
    pub fn release_pitch(&mut self, pitch: u8) {
        for voice in &mut self.voices {
            if voice.active && voice.pitch == pitch {
                let adsr = &mut voice.adsr;
                adsr.held_for = adsr
                    .held_for
                    .min(adsr.elapsed.max(adsr.attack_sec + adsr.decay_sec));
            }
        }
    }

    /// Starts a voice for a channel. `duration` is the note length in seconds.
    /// Live expression for sounding voices of `pitch`: bend is a frequency
    /// factor; pressure 0..1 raises the level by up to half, never lowers it.
    pub fn express(&mut self, pitch: u8, bend: f32, pressure: Option<f32>) {
        let bend = if bend.is_finite() {
            bend.clamp(0.0625, 16.0)
        } else {
            1.0
        };
        for voice in self
            .voices
            .iter_mut()
            .filter(|v| v.active && v.pitch == pitch)
        {
            voice.bend = bend;
            if let Some(p) = pressure {
                voice.press = 1.0 + 0.5 * p.clamp(0.0, 1.0);
            }
        }
    }

    pub fn trigger(
        &mut self,
        channel: &PlaybackChannel,
        pitch: u8,
        velocity: f32,
        duration: f32,
        gain: f32,
    ) {
        self.trigger_panned(channel, pitch, velocity, duration, gain, channel.pan);
    }

    /// Starts a voice with an explicit pan, used for per-clip panning.
    #[allow(clippy::too_many_arguments)]
    pub fn trigger_panned(
        &mut self,
        channel: &PlaybackChannel,
        pitch: u8,
        velocity: f32,
        duration: f32,
        gain: f32,
        pan: f32,
    ) {
        let slot = match self.voices.iter().position(|v| !v.active) {
            Some(i) => i,
            // Steal the quietest voice rather than dropping the note.
            None => self
                .voices
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.velocity.partial_cmp(&b.1.velocity).unwrap())
                .map(|(i, _)| i)
                .unwrap_or(0),
        };

        let preset = Preset::from_id(&channel.preset);
        let frequency = match &channel.tuning {
            Some(tuning) => tuning.frequency(pitch as i32) as f32,
            None => midi_to_freq(pitch),
        };
        let pan = pan.clamp(-1.0, 1.0);
        // Equal-power pan.
        let angle = (pan + 1.0) * 0.25 * PI;
        self.next_seed = self
            .next_seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);

        let attack = channel.attack.clamp(0.0, 1.0) * 0.08 + 0.002;
        let decay = channel.decay.clamp(0.0, 1.0) * 0.6 + 0.05;
        let release = channel.release.clamp(0.0, 1.0) * 0.8 + 0.02;

        let mut variant: u32 = 2_166_136_261;
        for byte in channel.id.bytes() {
            variant ^= byte as u32;
            variant = variant.wrapping_mul(16_777_619);
        }

        let mut voice = Voice::silent();
        voice.preset = preset;
        voice.pitch = pitch;
        voice.frequency = match preset {
            Preset::Kick => frequency * 3.0,
            Preset::Anvil => frequency * 2.2,
            _ => frequency,
        };
        voice.velocity = velocity.clamp(0.0, 1.0);
        voice.gain = (channel.gain.max(0.0) * gain).clamp(0.0, 2.0);
        voice.pan_left = angle.cos();
        voice.pan_right = angle.sin();
        voice.tone = channel.tone;
        // A wavetable's Tone knob moves through the table instead of
        // closing a filter, and its table is already band-limited.
        voice.filter_coef = if preset == Preset::Wavetable {
            0.0
        } else {
            tone_coef(channel.tone, self.sample_rate)
        };
        if preset == Preset::Wavetable {
            voice.wavetable = channel.wavetable.clone();
            voice.wavetable_level =
                crate::wavetable::Wavetable::level_for(frequency, self.sample_rate);
        }
        voice.phase = 0.0;
        voice.phase2 = 0.25;
        voice.filter = 0.0;
        voice.variant = variant;
        voice.sample_rate = self.sample_rate;
        voice.noise = Noise::new(self.next_seed);
        voice.adsr = Adsr {
            attack_sec: if matches!(preset, Preset::Pad | Preset::Choir) {
                attack * 6.0
            } else {
                attack
            },
            decay_sec: decay,
            sustain: match preset {
                Preset::Pad | Preset::Choir => 0.85,
                Preset::FmBass => 0.55,
                Preset::Pluck | Preset::Hat | Preset::OpenHat => 0.15,
                Preset::Kick | Preset::Snare | Preset::Clap | Preset::Rim | Preset::Anvil => 0.0,
                Preset::Prism => 0.55,
                Preset::Cordwood => 0.2,
                Preset::VectorNine => 0.65,
                Preset::AcidWell => 0.6,
                Preset::DustDevil => 0.5,
                Preset::Chatter => 0.65,
                Preset::HammerFelt => 0.4,
                _ => 0.7,
            },
            release_sec: match preset {
                Preset::Hat => 0.05,
                Preset::OpenHat => release.max(0.25),
                _ => release,
            },
            elapsed: 0.0,
            held_for: duration.max(0.01),
        };
        if let Some(data) = &channel.sample {
            let shift = match &channel.tuning {
                Some(tuning) => {
                    (tuning.cents_of(pitch as i32) - tuning.cents_of(channel.root as i32)) / 1_200.0
                }
                None => (pitch as f64 - channel.root as f64) / 12.0,
            };
            voice.sample_step =
                data.sample_rate as f64 / self.sample_rate as f64 * 2f64.powf(shift);
            voice.sample = Some(data.clone());
            voice.adsr.attack_sec = channel.attack.clamp(0.0, 1.0) * 0.08 + 0.001;
            voice.adsr.decay_sec = 0.0;
            voice.adsr.sustain = 1.0;
            voice.adsr.release_sec = release.max(0.02);
        }
        voice.active = true;
        if !self.voices[slot].active {
            self.live += 1;
        }
        self.voices[slot] = voice;
    }

    #[inline]
    pub fn next_frame(&mut self) -> (f32, f32) {
        let mut left = 0.0;
        let mut right = 0.0;
        // Visit only as many sounding voices as there are, in pool order so
        // the sum (and so the output) is the same as visiting every slot.
        let mut remaining = self.live;
        for voice in &mut self.voices {
            if remaining == 0 {
                break;
            }
            if !voice.active {
                continue;
            }
            remaining -= 1;
            match voice.next_frame() {
                Some((l, r)) => {
                    left += l;
                    right += r;
                }
                None => self.live -= 1,
            }
        }
        (left, right)
    }
}

pub fn midi_to_freq(pitch: u8) -> f32 {
    440.0 * 2f32.powf((pitch as f32 - 69.0) / 12.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn released_held_voice_ends_after_its_release() {
        let sample_rate = 8_000.0;
        let mut pool = VoicePool::new(sample_rate, 4);
        let ch = channel("lead");
        pool.trigger(&ch, 60, 1.0, 30.0, 1.0);
        pool.trigger(&ch, 64, 1.0, 30.0, 1.0);
        for _ in 0..800 {
            pool.next_frame();
        }
        assert_eq!(pool.active_voices(), 2);
        pool.release_pitch(60);
        // The release time comes from the channel; give it a generous margin.
        for _ in 0..(sample_rate as usize * 3) {
            pool.next_frame();
        }
        assert_eq!(pool.active_voices(), 1, "only the released pitch ends");
    }

    fn channel(preset: &str) -> PlaybackChannel {
        PlaybackChannel {
            sample: None,
            id: "c1".into(),
            preset: preset.into(),
            mixer: 0,
            gain: 1.0,
            pan: 0.0,
            mute: false,
            solo: false,
            root: 60,
            attack: 0.05,
            decay: 0.2,
            release: 0.2,
            tone: 0.8,
            inserts: Vec::new(),
            automation: Vec::new(),
            tuning: None,
            wavetable: None,
        }
    }

    #[test]
    fn sample_channel_plays_its_audio_and_transposes() {
        let sr = 48_000.0;
        // A 1 kHz mono sine, 0.2 s long.
        let samples: Vec<f32> = (0..9_600)
            .map(|i| (2.0 * PI * 1000.0 * i as f32 / sr).sin())
            .collect();
        let mut ch = channel("sample");
        ch.root = 60;
        ch.sample = Some(std::sync::Arc::new(SampleData {
            samples: std::sync::Arc::new(samples),
            channels: 1,
            sample_rate: sr,
        }));
        let count = |pitch: u8| {
            let mut pool = VoicePool::new(sr, 4);
            pool.trigger(&ch, pitch, 1.0, 1.0, 1.0);
            let frames: Vec<f32> = (0..20_000).map(|_| pool.next_frame().0).collect();
            let crossings = frames
                .windows(2)
                .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
                .count();
            (
                crossings,
                pool.active_voices(),
                frames.iter().fold(0f32, |a, v| a.max(v.abs())),
            )
        };
        let (base, active, peak) = count(60);
        assert!((195..=205).contains(&base), "{base}");
        assert_eq!(active, 0, "the voice ends with the sample");
        assert!(peak > 0.5, "{peak}");
        // An octave up plays twice as fast: the same cycles in half the time.
        let (up, _, _) = count(72);
        assert!((195..=205).contains(&up), "{up}");
    }

    #[test]
    fn a_channel_tuning_sets_the_pitch_of_voices_and_samples() {
        let five = crate::tuning::Tuning::parse_scl("5-EDO\n5\n240.0\n480.0\n720.0\n960.0\n2/1\n")
            .unwrap();
        let mut ch = channel("pad");
        ch.tuning = Some(five.clone());
        let mut pool = VoicePool::new(48_000.0, 4);
        pool.trigger(&ch, 61, 1.0, 1.0, 1.0);
        let voice = pool.voices.iter().find(|v| v.active).unwrap();
        let expected = crate::tuning::REFERENCE_HZ * 2f64.powf(0.2);
        assert!(
            (voice.frequency as f64 - expected).abs() < 0.01,
            "{}",
            voice.frequency
        );

        // A sample one degree above its root plays 240 cents up.
        let mut ch = channel("sample");
        ch.tuning = Some(five);
        ch.root = 60;
        ch.sample = Some(std::sync::Arc::new(SampleData {
            samples: std::sync::Arc::new(vec![0.0; 1_000]),
            channels: 1,
            sample_rate: 48_000.0,
        }));
        let mut pool = VoicePool::new(48_000.0, 4);
        pool.trigger(&ch, 61, 1.0, 1.0, 1.0);
        let voice = pool.voices.iter().find(|v| v.active).unwrap();
        assert!(
            (voice.sample_step - 2f64.powf(0.2)).abs() < 1e-9,
            "{}",
            voice.sample_step
        );
    }

    #[test]
    fn a_wavetable_channel_plays_its_table_and_moves_with_tone() {
        let mut ch = channel("wavetable");
        ch.tuning = None;
        // Without a table the channel still plays (a sine).
        let mut pool = VoicePool::new(48_000.0, 2);
        pool.trigger(&ch, 60, 1.0, 1.0, 1.0);
        assert!(
            (0..4_800)
                .map(|_| pool.next_frame().0.abs())
                .fold(0f32, f32::max)
                > 0.05
        );

        ch.wavetable = Some(crate::wavetable::Wavetable::builtin());
        let render = |tone: f32| {
            let mut c = ch.clone();
            c.tone = tone;
            c.attack = 0.0;
            let mut pool = VoicePool::new(48_000.0, 2);
            pool.trigger(&c, 48, 1.0, 1.0, 1.0);
            (0..4_800)
                .map(|_| pool.next_frame().0)
                .collect::<Vec<f32>>()
        };
        let sine = render(0.0);
        let saw = render(2.0 / 7.0);
        let zero_crossings = |x: &[f32]| x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        // Both play C3 (~130.8 Hz): about 13 cycles in 0.1 s.
        assert!(
            (12..=14).contains(&zero_crossings(&sine)),
            "{}",
            zero_crossings(&sine)
        );
        // The saw's harmonics make it differ from the sine.
        let diff: f32 = sine.iter().zip(&saw).map(|(a, b)| (a - b).abs()).sum();
        assert!(diff > 10.0, "{diff}");
    }

    #[test]
    fn expression_bends_and_presses_only_the_named_pitch() {
        let ch = channel("pad");
        let mut pool = VoicePool::new(48_000.0, 4);
        pool.trigger(&ch, 60, 1.0, 1.0, 1.0);
        pool.trigger(&ch, 64, 1.0, 1.0, 1.0);
        pool.express(60, 2.0, Some(1.0));
        let v60 = pool
            .voices
            .iter()
            .find(|v| v.active && v.pitch == 60)
            .unwrap();
        let v64 = pool
            .voices
            .iter()
            .find(|v| v.active && v.pitch == 64)
            .unwrap();
        assert_eq!((v60.bend, v60.press), (2.0, 1.5));
        assert_eq!((v64.bend, v64.press), (1.0, 1.0));
        // A bend without pressure keeps the pressure; nonsense is ignored.
        pool.express(60, f32::NAN, None);
        let v60 = pool
            .voices
            .iter()
            .find(|v| v.active && v.pitch == 60)
            .unwrap();
        assert_eq!((v60.bend, v60.press), (1.0, 1.5));
    }

    #[test]
    fn a_bent_voice_plays_an_octave_up() {
        let ch = channel("sub");
        let crossings = |bend: f32| {
            let mut pool = VoicePool::new(48_000.0, 2);
            pool.trigger(&ch, 57, 1.0, 1.0, 1.0); // A3, 220 Hz
            pool.express(57, bend, None);
            let x: Vec<f32> = (0..48_000).map(|_| pool.next_frame().0).collect();
            x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
        };
        let (plain, bent) = (crossings(1.0), crossings(2.0));
        assert!(
            (bent as f32 / plain as f32 - 2.0).abs() < 0.05,
            "{plain} {bent}"
        );
    }

    #[test]
    fn midi_conversion_matches_equal_temperament() {
        assert!((midi_to_freq(69) - 440.0).abs() < 0.01);
        assert!((midi_to_freq(81) - 880.0).abs() < 0.1);
        assert!((midi_to_freq(60) - 261.63).abs() < 0.2);
    }

    #[test]
    fn a_triggered_voice_produces_sound_then_finishes() {
        let mut pool = VoicePool::new(48_000.0, 8);
        pool.trigger(&channel("lead"), 60, 1.0, 0.05, 1.0);
        let mut peak = 0.0f32;
        for _ in 0..24_000 {
            let (l, r) = pool.next_frame();
            peak = peak.max(l.abs()).max(r.abs());
        }
        assert!(peak > 0.01, "voice was silent: {peak}");
        assert_eq!(pool.active_voices(), 0, "voice never released");
    }

    #[test]
    fn pan_places_energy_in_one_channel() {
        let mut left = channel("keys");
        left.pan = -1.0;
        let mut right = channel("keys");
        right.pan = 1.0;

        let energy = |c: PlaybackChannel| {
            let mut pool = VoicePool::new(48_000.0, 4);
            pool.trigger(&c, 60, 1.0, 0.1, 1.0);
            let (mut l, mut r) = (0.0f32, 0.0f32);
            for _ in 0..8_000 {
                let (a, b) = pool.next_frame();
                l += a.abs();
                r += b.abs();
            }
            (l, r)
        };

        let (l1, r1) = energy(left);
        let (l2, r2) = energy(right);
        assert!(l1 > r1, "hard-left pan leaked: {l1} vs {r1}");
        assert!(r2 > l2, "hard-right pan leaked: {l2} vs {r2}");
    }

    #[test]
    fn clip_pan_overrides_the_channel_pan() {
        let mut centered = channel("keys");
        centered.pan = 0.0;
        let mut pool = VoicePool::new(48_000.0, 4);
        pool.trigger_panned(&centered, 60, 1.0, 0.1, 1.0, 1.0);
        let (mut l, mut r) = (0.0f32, 0.0f32);
        for _ in 0..8_000 {
            let (a, b) = pool.next_frame();
            l += a.abs();
            r += b.abs();
        }
        assert!(r > l * 1.5, "clip pan was ignored: {l} vs {r}");
    }

    #[test]
    fn every_new_preset_has_its_own_native_voice() {
        for id in [
            "anvil",
            "prism",
            "sundial",
            "cordwood",
            "vector9",
            "acidwell",
            "dice",
            "dustdevil",
            "chatter",
            "hammerfelt",
        ] {
            assert_ne!(
                Preset::from_id(id),
                Preset::Sample,
                "{id} still falls back to the sample voice"
            );
        }
    }

    #[test]
    fn every_new_voice_produces_sound() {
        for id in [
            "anvil",
            "prism",
            "sundial",
            "cordwood",
            "vector9",
            "acidwell",
            "dice",
            "dustdevil",
            "chatter",
            "hammerfelt",
        ] {
            let mut pool = VoicePool::new(48_000.0, 4);
            pool.trigger(&channel(id), 60, 1.0, 0.08, 1.0);
            let mut peak = 0.0f32;
            for _ in 0..12_000 {
                let (l, r) = pool.next_frame();
                peak = peak.max(l.abs()).max(r.abs());
            }
            assert!(peak > 0.005, "{id} was silent: {peak}");
        }
    }

    #[test]
    fn voice_pool_never_exceeds_its_size() {
        let mut pool = VoicePool::new(48_000.0, 4);
        for i in 0..32 {
            pool.trigger(&channel("pad"), 40 + i, 1.0, 1.0, 1.0);
            assert!(pool.active_voices() <= 4);
        }
    }
}
