//! Microtonal tunings read from Scala `.scl` files.
//!
//! A scale is a list of pitches above the root, each in cents or as a ratio;
//! the last one is the period (2/1 for an octave). MIDI note 60 sounds at
//! middle C (261.63 Hz) and every key above or below it is one scale degree,
//! so a 7-note scale spreads over 7 keys per period and a 19-note one over 19.
//!
//! The format is documented by its author at
//! <https://www.huygens-fokker.org/scala/scl_format.html>; this is our own
//! reader for it.

use serde::{Deserialize, Serialize};

/// The key that sounds at the reference frequency.
pub const REFERENCE_KEY: i32 = 60;
/// Middle C in twelve-tone equal temperament with A4 = 440 Hz.
pub const REFERENCE_HZ: f64 = 261.625_565_300_598_6;

/// Longest scale accepted, so a damaged file cannot make a huge table.
const MAX_DEGREES: usize = 1_024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tuning {
    /// The description line of the file, shown in the channel menu.
    pub name: String,
    /// Cents above the root for degrees 1..=n; the last entry is the period.
    pub cents: Vec<f64>,
}

impl Tuning {
    /// Parses the text of a `.scl` file.
    pub fn parse_scl(text: &str) -> Result<Self, String> {
        // Lines starting with '!' are comments; the first other line is the
        // description (and may be empty), the second the number of pitches.
        let mut lines = text
            .lines()
            .map(|l| l.trim_end_matches('\r'))
            .filter(|l| !l.trim_start().starts_with('!'));
        let name = lines.next().ok_or("the file is empty")?.trim().to_string();
        let count_line = lines.next().ok_or("the number of notes is missing")?;
        let count: usize = first_token(count_line)
            .parse()
            .map_err(|_| format!("'{}' is not a number of notes", count_line.trim()))?;
        if count == 0 {
            return Err("the scale has no notes".into());
        }
        if count > MAX_DEGREES {
            return Err(format!(
                "the scale has {count} notes; at most {MAX_DEGREES} are supported"
            ));
        }
        let mut cents = Vec::with_capacity(count);
        for line in lines {
            let token = first_token(line);
            if token.is_empty() {
                continue;
            }
            cents.push(pitch_to_cents(token)?);
            if cents.len() == count {
                break;
            }
        }
        if cents.len() < count {
            return Err(format!(
                "the file lists {} of its {count} notes",
                cents.len()
            ));
        }
        let period = *cents.last().unwrap();
        if period <= 0.0 {
            return Err("the scale's last note (its period) must be above the root".into());
        }
        Ok(Self {
            name: if name.is_empty() {
                format!("{count}-note scale")
            } else {
                name
            },
            cents,
        })
    }

    /// Twelve-tone equal temperament, the default tuning.
    pub fn equal_12() -> Self {
        Self {
            name: "12-tone equal temperament".into(),
            cents: (1..=12).map(|i| i as f64 * 100.0).collect(),
        }
    }

    /// Frequency of a MIDI key under this tuning.
    pub fn frequency(&self, key: i32) -> f64 {
        REFERENCE_HZ * 2f64.powf(self.cents_of(key) / 1_200.0)
    }

    /// Cents from the reference key to `key`.
    pub fn cents_of(&self, key: i32) -> f64 {
        let n = self.cents.len() as i32;
        if n == 0 {
            return (key - REFERENCE_KEY) as f64 * 100.0;
        }
        let steps = key - REFERENCE_KEY;
        let periods = steps.div_euclid(n);
        let degree = steps.rem_euclid(n);
        let period = self.cents[n as usize - 1];
        let within = if degree == 0 {
            0.0
        } else {
            self.cents[degree as usize - 1]
        };
        periods as f64 * period + within
    }
}

fn first_token(line: &str) -> &str {
    line.split_whitespace().next().unwrap_or("")
}

/// A pitch line: a value with a '.' is in cents, anything else is a ratio
/// (`3/2`) or a whole number (`2`, meaning 2/1).
fn pitch_to_cents(token: &str) -> Result<f64, String> {
    let bad = || format!("'{token}' is not a pitch");
    if token.contains('.') {
        let cents: f64 = token.parse().map_err(|_| bad())?;
        return if cents.is_finite() {
            Ok(cents)
        } else {
            Err(bad())
        };
    }
    let (num, den) = match token.split_once('/') {
        Some((n, d)) => (n, d),
        None => (token, "1"),
    };
    let num: f64 = num.parse::<u64>().map_err(|_| bad())? as f64;
    let den: f64 = den.parse::<u64>().map_err(|_| bad())? as f64;
    if num <= 0.0 || den <= 0.0 {
        return Err(bad());
    }
    Ok(1_200.0 * (num / den).log2())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEANTONE: &str = "! meanquar.scl\n!\n1/4-comma meantone scale. Pietro Aaron's temperament (1523)\n 12\n!\n 76.04900\n 193.15686\n 310.26471\n 5/4\n 503.42157\n 579.47057\n 696.57843\n 25/16\n 889.73529\n 1006.84314\n 1082.89214\n 2/1\n";

    #[test]
    fn reads_cents_ratios_and_comments() {
        let t = Tuning::parse_scl(MEANTONE).unwrap();
        assert_eq!(
            t.name,
            "1/4-comma meantone scale. Pietro Aaron's temperament (1523)"
        );
        assert_eq!(t.cents.len(), 12);
        assert!((t.cents[3] - 386.3137).abs() < 1e-3, "5/4 is a pure third");
        assert!((t.cents[11] - 1_200.0).abs() < 1e-9);
    }

    #[test]
    fn equal_temperament_matches_the_usual_frequencies() {
        let t = Tuning::equal_12();
        assert!((t.frequency(69) - 440.0).abs() < 1e-9);
        assert!((t.frequency(60) - REFERENCE_HZ).abs() < 1e-9);
        assert!((t.frequency(48) - REFERENCE_HZ / 2.0).abs() < 1e-9);
    }

    #[test]
    fn keys_walk_the_scale_and_repeat_each_period() {
        // Five-note scale with a 3/1 period (a Bohlen-Pierce style tritave).
        let t = Tuning::parse_scl("tritave\n5\n300.0\n7/5\n5/3\n9/5\n3\n").unwrap();
        assert!((t.frequency(61) / t.frequency(60) - 2f64.powf(0.25)).abs() < 1e-9);
        assert!((t.frequency(62) / t.frequency(60) - 1.4).abs() < 1e-9);
        assert!((t.frequency(65) / t.frequency(60) - 3.0).abs() < 1e-9);
        assert!((t.frequency(55) / t.frequency(60) - 1.0 / 3.0).abs() < 1e-9);
        assert!((t.frequency(59) / t.frequency(55) - 1.8).abs() < 1e-9);
    }

    #[test]
    fn rejects_damaged_files() {
        assert!(Tuning::parse_scl("").is_err());
        assert!(Tuning::parse_scl("x\nmany\n").is_err());
        assert!(Tuning::parse_scl("x\n3\n100.0\n200.0\n").is_err());
        assert!(Tuning::parse_scl("x\n1\nabc\n").is_err());
        assert!(Tuning::parse_scl("x\n1\n0/1\n").is_err());
        assert!(Tuning::parse_scl("x\n1\n-5.0\n").is_err());
        assert!(Tuning::parse_scl("x\n99999\n").is_err());
    }

    #[test]
    fn an_empty_description_gets_a_name() {
        let t = Tuning::parse_scl("\n2\n600.0\n2/1\n").unwrap();
        assert_eq!(t.name, "2-note scale");
    }
}
