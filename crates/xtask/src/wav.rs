//! `wav-rms`: proves a captured WAV file holds audio, not silence.
//!
//! The audio smoke job records a null-sink monitor; a successful capture of
//! silence is exactly the failure this catches, so the check is RMS against a
//! threshold rather than "the file exists".

#[derive(Debug, PartialEq)]
pub struct Stats {
    pub channels: u16,
    pub rate: u32,
    pub bits: u16,
    pub frames: usize,
    pub peak: f64,
    pub rms: f64,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Walks the chunk list (pw-record and parec write extra chunks before `data`).
pub fn stats(bytes: &[u8]) -> Result<Stats, String> {
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err("not a RIFF/WAVE file".into());
    }
    let mut offset = 12;
    let mut format: Option<(u16, u32, u16)> = None;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32_at(bytes, offset + 4).unwrap_or(0) as usize;
        let body = offset + 8;
        if id == b"fmt " {
            format = Some((
                u16_at(bytes, body + 2).ok_or("short fmt chunk")?,
                u32_at(bytes, body + 4).ok_or("short fmt chunk")?,
                u16_at(bytes, body + 14).ok_or("short fmt chunk")?,
            ));
        } else if id == b"data" {
            let (channels, rate, bits) = format.ok_or("data chunk before fmt")?;
            let width = (bits as usize / 8).max(1);
            let ch = (channels as usize).max(1);
            let frames = size / (width * ch);
            let (mut sum, mut peak, mut count) = (0.0f64, 0.0f64, 0usize);
            for i in 0..frames * ch {
                let at = body + i * width;
                let Some(s) = bytes.get(at..at + width) else {
                    break;
                };
                let v = match bits {
                    8 => (s[0] as f64 - 128.0) / 128.0,
                    16 => i16::from_le_bytes([s[0], s[1]]) as f64 / 32768.0,
                    24 => (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f64 / 8_388_608.0,
                    32 => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64 / 2_147_483_648.0,
                    _ => 0.0,
                };
                sum += v * v;
                peak = peak.max(v.abs());
                count += 1;
            }
            let rms = if count > 0 {
                (sum / count as f64).sqrt()
            } else {
                0.0
            };
            return Ok(Stats {
                channels,
                rate,
                bits,
                frames,
                peak,
                rms,
            });
        }
        offset = body + size + (size % 2);
    }
    Err("no fmt/data chunk found".into())
}

impl Stats {
    pub fn to_json(&self, file: &str, threshold: f64) -> String {
        let r5 = |v: f64| (v * 1e5).round() / 1e5;
        serde_json::json!({
            "file": file,
            "channels": self.channels,
            "rate": self.rate,
            "bits": self.bits,
            "frames": self.frames,
            "seconds": (self.frames as f64 / self.rate.max(1) as f64 * 1000.0).round() / 1000.0,
            "peak": r5(self.peak),
            "rms": r5(self.rms),
            "threshold": threshold,
        })
        .to_string()
    }

    pub fn require(&self, threshold: f64) -> Result<(), String> {
        if self.frames == 0 {
            return Err("the capture has no frames".into());
        }
        if self.rms < threshold {
            return Err(format!(
                "captured RMS {:.5} is below the {threshold} threshold",
                self.rms
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav16(samples: &[i16], extra_chunk: bool) -> Vec<u8> {
        let mut b = b"RIFF\0\0\0\0WAVE".to_vec();
        b.extend(b"fmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes()); // PCM
        b.extend(1u16.to_le_bytes()); // mono
        b.extend(48_000u32.to_le_bytes());
        b.extend(96_000u32.to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(16u16.to_le_bytes());
        if extra_chunk {
            b.extend(b"LIST");
            b.extend(3u32.to_le_bytes());
            b.extend([1, 2, 3, 0]); // odd size + pad byte
        }
        b.extend(b"data");
        b.extend(((samples.len() * 2) as u32).to_le_bytes());
        for s in samples {
            b.extend(s.to_le_bytes());
        }
        b
    }

    #[test]
    fn measures_a_tone_past_extra_chunks() {
        let tone: Vec<i16> = (0..480)
            .map(|i| if i % 2 == 0 { 16384 } else { -16384 })
            .collect();
        let s = stats(&wav16(&tone, true)).unwrap();
        assert_eq!((s.channels, s.rate, s.bits, s.frames), (1, 48_000, 16, 480));
        assert!((s.rms - 0.5).abs() < 1e-9 && (s.peak - 0.5).abs() < 1e-9);
        assert!(s.require(0.001).is_ok());
    }

    #[test]
    fn rejects_silence_and_junk() {
        let s = stats(&wav16(&[0; 100], false)).unwrap();
        assert!(s.require(0.001).is_err());
        assert!(stats(&wav16(&[], false)).unwrap().require(0.001).is_err());
        assert!(stats(b"not a wav file at all").is_err());
    }
}
