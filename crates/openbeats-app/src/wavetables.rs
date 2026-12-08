//! Wavetable channels: which table each one plays.
//!
//! A `wavetable` channel plays the built-in table unless it has one of its
//! own under its `wavetable` key (a name and a media reference, like a
//! sample channel's `sample`). Tables are built once per file and kept for
//! the session, so rebuilding the playback snapshot on every edit costs a
//! map lookup.

use crate::model::{Channel, Project};
use openbeats_audio::wavetable::Wavetable;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

pub const PRESET: &str = "wavetable";
const KEY: &str = "wavetable";

/// The table a channel plays.
pub fn table_for(channel: &Channel) -> Arc<Wavetable> {
    channel
        .extra
        .get(KEY)
        .and_then(|w| imported(&w["media_ref"]))
        .unwrap_or_else(Wavetable::builtin)
}

/// The name of a channel's own table, if it has one.
pub fn own_table_name(channel: &Channel) -> Option<String> {
    channel.extra.get(KEY)?["name"].as_str().map(str::to_string)
}

fn imported(media_ref: &Value) -> Option<Arc<Wavetable>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Wavetable>>>> = OnceLock::new();
    let hash = media_ref["hash"].as_str()?.to_string();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache.lock().ok()?.get(&hash) {
        return Some(t.clone());
    }
    let data = crate::media::sample_data(media_ref)?;
    let ch = data.channels.max(1);
    // The first channel is the table; wavetable files are mono.
    let mono: Vec<f32> = data.samples.iter().step_by(ch).copied().collect();
    let table = Arc::new(Wavetable::from_samples(&mono).ok()?);
    cache.lock().ok()?.insert(hash, table.clone());
    Some(table)
}

/// Turns a channel into a Wavetable channel playing `sample` as its table.
/// Fails, changing nothing, when the file is not a usable table.
pub fn load(
    project: &mut Project,
    channel: &str,
    sample: &crate::media::Imported,
) -> Result<(), String> {
    let data = crate::media::sample_data(&sample.media_ref)
        .ok_or_else(|| "the file could not be decoded".to_string())?;
    let mono: Vec<f32> = data
        .samples
        .iter()
        .step_by(data.channels.max(1))
        .copied()
        .collect();
    Wavetable::from_samples(&mono)?;
    let c = project
        .channels
        .iter_mut()
        .find(|c| c.id == channel)
        .ok_or_else(|| "no such channel".to_string())?;
    c.preset = PRESET.into();
    c.extra.insert(
        KEY.into(),
        json!({"name": sample.name, "media_ref": sample.media_ref}),
    );
    Ok(())
}

/// Back to the built-in table.
pub fn use_builtin(project: &mut Project, channel: &str) {
    if let Some(c) = project.channels.iter_mut().find(|c| c.id == channel) {
        c.extra.remove(KEY);
    }
}

/// Media references of every channel's own table, for bundles and relinking.
pub fn media_refs(project: &Project) -> impl Iterator<Item = &Value> {
    project
        .channels
        .iter()
        .filter_map(|c| c.extra.get(KEY).map(|w| &w["media_ref"]))
}
