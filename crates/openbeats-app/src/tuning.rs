//! Per-channel microtonal tunings, kept in the project file under the
//! channel's `tuning` key and read from Scala `.scl` files.

use crate::model::{Channel, Project};
use openbeats_audio::tuning::Tuning;

const KEY: &str = "tuning";

/// The channel's tuning, or `None` for standard twelve-tone tuning. A value
/// that does not read as a tuning counts as none, so a damaged file still
/// plays.
pub fn of(channel: &Channel) -> Option<Tuning> {
    let tuning: Tuning = serde_json::from_value(channel.extra.get(KEY)?.clone()).ok()?;
    let period = *tuning.cents.last()?;
    (period > 0.0 && tuning.cents.iter().all(|c| c.is_finite())).then_some(tuning)
}

/// Sets or clears a channel's tuning. Returns false when there is no such
/// channel.
pub fn set(project: &mut Project, channel_id: &str, tuning: Option<Tuning>) -> bool {
    let Some(channel) = project.channels.iter_mut().find(|c| c.id == channel_id) else {
        return false;
    };
    match tuning {
        Some(t) => {
            channel.extra.insert(
                KEY.into(),
                serde_json::to_value(t).expect("tuning serializes"),
            );
        }
        None => {
            channel.extra.remove(KEY);
        }
    }
    true
}

/// Reads a `.scl` file.
pub fn load(path: &std::path::Path) -> Result<Tuning, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    // Scala files are plain ASCII in practice; older ones may use Latin-1 in
    // the description, which is read as-is rather than refused.
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(e) => e.into_bytes().iter().map(|&b| b as char).collect(),
    };
    Tuning::parse_scl(&text)
}
