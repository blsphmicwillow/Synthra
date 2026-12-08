//! `synthra <command>`: read, edit and render a project from a terminal or a
//! script without opening the window. Everything a command prints on stdout
//! is JSON, so another program (an AI agent included) can read the song,
//! change notes and settings, and bounce it.
//!
//! Commands that change a project write it back in place, through a temporary
//! file so a failed write never leaves half a project. An `.obeats` file is
//! not overwritten: the result goes to the `.synthra` file beside it, as the
//! app does when it saves one.

use crate::files;
use crate::model::{Note, Project, ProjectFile, STEPS_PER_BAR};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
Synthra command line. Prints JSON on stdout; errors go to stderr.

  synthra info FILE
      Name, tempo, patterns, channels and playlist of a project.
  synthra notes FILE [--pattern ID] [--channel ID|NAME]
      The notes of a pattern (the current one unless --pattern is given).
  synthra add-note FILE --channel ID|NAME --pitch MIDI --start STEP --len STEPS
                   [--vel 0..1] [--pattern ID]
      Adds a note. Steps are sixteenth notes from the start of the pattern.
  synthra clear-notes FILE --channel ID|NAME [--pattern ID]
      Removes every note of a channel in a pattern.
  synthra set FILE KEY VALUE
      KEY is bpm (20-400), swing (0-1), master-gain (0-1.5), name, or
      loop (on/off).
  synthra render FILE OUT [--song|--pattern] [--rate 44100|48000]
      Bounces to OUT; the extension picks the format (.wav, .flac, .mp3,
      .ogg and .m4a, the last two through ffmpeg). Default: the whole song,
      or the current pattern when the playlist is empty.
  synthra help
      This text.

FILE is a .synthra project (older .obeats files are read too; changes to one
are saved as a .synthra beside it). .synthrapack bundles can be read but not
changed here.
";

/// The words that make `synthra` act as a command line instead of opening
/// its window.
const COMMANDS: &[&str] = &[
    "info",
    "notes",
    "add-note",
    "clear-notes",
    "set",
    "render",
    "help",
    "--help",
    "-h",
];

/// Whether these arguments (without the program name) are a command.
pub fn is_command(args: &[String]) -> bool {
    args.first().is_some_and(|a| COMMANDS.contains(&a.as_str()))
}

/// Runs a command. Returns the process exit code: 0 on success, 1 when the
/// command failed, 2 when it was used wrongly.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match dispatch(args, out) {
        Ok(()) => 0,
        Err(Failure::Usage(msg)) => {
            let _ = writeln!(err, "synthra: {msg}\n\n{USAGE}");
            2
        }
        Err(Failure::Failed(msg)) => {
            let _ = writeln!(err, "synthra: {msg}");
            1
        }
    }
}

enum Failure {
    Usage(String),
    Failed(String),
}

fn usage(msg: impl Into<String>) -> Failure {
    Failure::Usage(msg.into())
}

fn failed(msg: impl Into<String>) -> Failure {
    Failure::Failed(msg.into())
}

/// Positional arguments and `--key value` / `--flag` options.
struct Args<'a> {
    positional: Vec<&'a str>,
    options: Vec<(&'a str, Option<&'a str>)>,
}

const FLAGS: &[&str] = &["song", "pattern-range"];

impl<'a> Args<'a> {
    fn parse(args: &'a [String]) -> Result<Self, Failure> {
        let mut positional = Vec::new();
        let mut options = Vec::new();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if let Some(key) = a.strip_prefix("--") {
                // `--pattern` is a flag for render and an option elsewhere;
                // render reads it as a flag when it has no value.
                if FLAGS.contains(&key) {
                    options.push((key, None));
                } else {
                    let value = it
                        .next()
                        .ok_or_else(|| usage(format!("--{key} needs a value")))?;
                    options.push((key, Some(value.as_str())));
                }
            } else {
                positional.push(a.as_str());
            }
        }
        Ok(Self {
            positional,
            options,
        })
    }

    fn get(&self, key: &str) -> Option<&'a str> {
        self.options
            .iter()
            .rev()
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| *v)
    }

    fn has(&self, key: &str) -> bool {
        self.options.iter().any(|(k, _)| *k == key)
    }

    fn need(&self, key: &str) -> Result<&'a str, Failure> {
        self.get(key)
            .ok_or_else(|| usage(format!("--{key} is required")))
    }

    fn number(&self, key: &str) -> Result<Option<f64>, Failure> {
        self.get(key)
            .map(|v| {
                v.parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .ok_or_else(|| usage(format!("--{key} must be a number, not '{v}'")))
            })
            .transpose()
    }

    fn file(&self) -> Result<&'a Path, Failure> {
        self.positional
            .get(1)
            .map(|p| Path::new(*p))
            .ok_or_else(|| usage("a project file is required"))
    }
}

fn dispatch(args: &[String], out: &mut dyn Write) -> Result<(), Failure> {
    // `render` takes `--pattern` as a flag; rename it before parsing so
    // `--pattern ID` keeps working for the other commands.
    let renamed: Vec<String>;
    let args = if args.first().map(String::as_str) == Some("render") {
        renamed = args
            .iter()
            .map(|a| {
                if a == "--pattern" {
                    "--pattern-range".to_string()
                } else {
                    a.clone()
                }
            })
            .collect();
        &renamed[..]
    } else {
        args
    };
    let parsed = Args::parse(args)?;
    let command = parsed.positional.first().copied().unwrap_or("help");
    let print = |out: &mut dyn Write, v: Value| -> Result<(), Failure> {
        writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&v).expect("JSON serializes")
        )
        .map_err(|e| failed(e.to_string()))
    };
    match command {
        "help" | "--help" | "-h" => {
            write!(out, "{USAGE}").map_err(|e| failed(e.to_string()))?;
            Ok(())
        }
        "info" => {
            let (_, project) = read(parsed.file()?)?;
            print(out, info(&project))
        }
        "notes" => {
            let (_, project) = read(parsed.file()?)?;
            let pattern = pattern_id(&project, parsed.get("pattern"))?;
            let channel = match parsed.get("channel") {
                Some(c) => Some(channel_id(&project, c)?),
                None => None,
            };
            print(out, notes(&project, &pattern, channel.as_deref()))
        }
        "add-note" => {
            let path = parsed.file()?;
            let (file, mut project) = read(path)?;
            let pattern = pattern_id(&project, parsed.get("pattern"))?;
            let channel = channel_id(&project, parsed.need("channel")?)?;
            let pitch = parsed
                .number("pitch")?
                .ok_or_else(|| usage("--pitch is required"))?;
            let start = parsed
                .number("start")?
                .ok_or_else(|| usage("--start is required"))?;
            let len = parsed
                .number("len")?
                .ok_or_else(|| usage("--len is required"))?;
            let vel = parsed.number("vel")?.unwrap_or(0.8);
            if !(0.0..=127.0).contains(&pitch) {
                return Err(usage("--pitch must be a MIDI note, 0 to 127"));
            }
            if start < 0.0 || len <= 0.0 {
                return Err(usage(
                    "--start must be 0 or more and --len more than 0 (in steps)",
                ));
            }
            if !(0.0..=1.0).contains(&vel) {
                return Err(usage("--vel must be between 0 and 1"));
            }
            let id = with_pattern(&mut project, &pattern, |p| {
                p.add_note(&channel, pitch.round(), start, len, vel)
            });
            let saved = write(path, file, project)?;
            print(
                out,
                json!({"added": id, "pattern": pattern, "channel": channel, "saved": saved}),
            )
        }
        "clear-notes" => {
            let path = parsed.file()?;
            let (file, mut project) = read(path)?;
            let pattern = pattern_id(&project, parsed.get("pattern"))?;
            let channel = channel_id(&project, parsed.need("channel")?)?;
            let removed = with_pattern(&mut project, &pattern, |p| {
                let n = p.notes(&channel).len();
                p.clear_channel_steps(&channel);
                n
            });
            let saved = write(path, file, project)?;
            print(
                out,
                json!({"removed": removed, "pattern": pattern, "channel": channel, "saved": saved}),
            )
        }
        "set" => {
            let path = parsed.file()?;
            let (key, value) = match parsed.positional.get(2..4) {
                Some([k, v]) => (*k, *v),
                _ => return Err(usage("set needs a KEY and a VALUE")),
            };
            let (file, mut project) = read(path)?;
            set(&mut project, key, value)?;
            let saved = write(path, file, project)?;
            print(out, json!({"set": key, "value": value, "saved": saved}))
        }
        "render" => {
            let path = parsed.file()?;
            let target = parsed
                .positional
                .get(2)
                .map(PathBuf::from)
                .ok_or_else(|| usage("render needs an output file"))?;
            let format = crate::render::format_for(&target).map_err(usage)?;
            let rate = match parsed.number("rate")? {
                None => crate::render::SAMPLE_RATE,
                Some(r) if r == 44_100.0 || r == 48_000.0 => r as u32,
                Some(r) => return Err(usage(format!("--rate must be 44100 or 48000, not {r}"))),
            };
            let (_, project) = read(path)?;
            let range = if parsed.has("pattern-range") {
                crate::render::Range::Pattern
            } else if parsed.has("song") || !project.clips.is_empty() {
                crate::render::Range::Song
            } else {
                crate::render::Range::Pattern
            };
            let samples =
                crate::render::render_at(&project, range, rate, |_| true).map_err(failed)?;
            crate::render::write_encoded(&samples, rate, format, 7, &target).map_err(failed)?;
            print(
                out,
                json!({
                    "rendered": target.display().to_string(),
                    "seconds": samples.len() as f64 / 2.0 / rate as f64,
                    "sample_rate": rate,
                    "peak": crate::render::peak(&samples),
                }),
            )
        }
        other => Err(usage(format!("unknown command '{other}'"))),
    }
}

/// Reads a project file or bundle.
fn read(path: &Path) -> Result<(Option<ProjectFile>, Project), Failure> {
    let bytes = std::fs::read(path).map_err(|e| failed(format!("{}: {e}", path.display())))?;
    if crate::bundle::is_zip(&bytes) {
        let (project, _) = crate::bundle::open(&bytes).map_err(failed)?;
        return Ok((None, project));
    }
    let file = ProjectFile::parse(&String::from_utf8_lossy(&bytes))
        .map_err(|e| failed(format!("{}: {e}", path.display())))?;
    let project = file.project.clone();
    Ok((Some(file), project))
}

/// Writes a changed project back; returns the path it went to.
fn write(path: &Path, file: Option<ProjectFile>, project: Project) -> Result<String, Failure> {
    let Some(mut file) = file else {
        return Err(failed(
            "bundles (.synthrapack) cannot be changed from the command line; open the bundle in Synthra and save it as a project first",
        ));
    };
    file.project = project;
    let target = files::save_path(path);
    let tmp = target.with_extension("synthra.tmp");
    std::fs::write(&tmp, file.to_text())
        .and_then(|_| std::fs::rename(&tmp, &target))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            failed(format!("{}: {e}", target.display()))
        })?;
    Ok(target.display().to_string())
}

/// Runs an edit with `pattern` as the current pattern, then puts the
/// project's own current pattern back.
fn with_pattern<T>(project: &mut Project, pattern: &str, f: impl FnOnce(&mut Project) -> T) -> T {
    let before = std::mem::replace(&mut project.current_pattern, pattern.to_string());
    let result = f(project);
    project.current_pattern = before;
    result
}

fn pattern_id(project: &Project, wanted: Option<&str>) -> Result<String, Failure> {
    match wanted {
        None => project
            .current_pattern()
            .map(|p| p.id.clone())
            .ok_or_else(|| failed("the project has no patterns")),
        Some(w) => project
            .patterns
            .iter()
            .find(|p| p.id == w)
            .or_else(|| {
                project
                    .patterns
                    .iter()
                    .find(|p| p.name.eq_ignore_ascii_case(w))
            })
            .map(|p| p.id.clone())
            .ok_or_else(|| failed(format!("no pattern '{w}'; `synthra info` lists them"))),
    }
}

fn channel_id(project: &Project, wanted: &str) -> Result<String, Failure> {
    project
        .channels
        .iter()
        .find(|c| c.id == wanted)
        .or_else(|| {
            project
                .channels
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(wanted))
        })
        .map(|c| c.id.clone())
        .ok_or_else(|| failed(format!("no channel '{wanted}'; `synthra info` lists them")))
}

fn info(project: &Project) -> Value {
    let song_steps = project
        .clips
        .iter()
        .map(|c| c.start + c.len)
        .fold(0.0, f64::max);
    json!({
        "name": project.name,
        "bpm": project.bpm,
        "swing": project.swing,
        "time_signature": format!("{}/{}", project.beats_per_bar, project.beat_unit),
        "steps_per_bar": STEPS_PER_BAR,
        "current_pattern": project.current_pattern,
        "song_steps": song_steps,
        "song_seconds": song_steps / (project.bpm.max(1.0) * 4.0 / 60.0),
        "loop": {"on": project.loop_enabled, "start": project.loop_start, "end": project.loop_end},
        "patterns": project.patterns.iter().map(|p| json!({
            "id": p.id,
            "name": p.name,
            "bars": p.bars,
            "notes": p.notes.values().map(Vec::len).sum::<usize>(),
        })).collect::<Vec<_>>(),
        "channels": project.channels.iter().map(|c| {
            let mut v = json!({
                "id": c.id,
                "name": c.name,
                "preset": c.preset,
                "mixer": c.mixer,
                "gain": c.gain,
                "pan": c.pan,
                "mute": c.mute,
            });
            if let Some(t) = crate::tuning::of(c) {
                v["tuning"] = t.name.into();
            }
            v
        }).collect::<Vec<_>>(),
        "tracks": project.tracks.iter().map(|t| json!({"name": t.name, "mute": t.mute})).collect::<Vec<_>>(),
        "clips": project.clips.iter().map(|c| json!({
            "pattern": c.pattern, "track": c.track, "start": c.start, "len": c.len,
        })).collect::<Vec<_>>(),
        "audio_clips": project.audio_clips.len(),
        "mixer": project.strips.iter().map(|s| json!({
            "id": s.id,
            "name": s.name,
            "effects": s.effects.iter().map(|e| e.kind.clone()).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

fn note_json(n: &Note) -> Value {
    json!({"id": n.id, "pitch": n.pitch, "start": n.start, "len": n.len, "vel": n.vel})
}

fn notes(project: &Project, pattern: &str, channel: Option<&str>) -> Value {
    let Some(p) = project.pattern(pattern) else {
        return json!({});
    };
    let mut by_channel = serde_json::Map::new();
    for c in &project.channels {
        if channel.is_some_and(|w| w != c.id) {
            continue;
        }
        let mut list: Vec<&Note> = p
            .notes
            .get(&c.id)
            .map(|v| v.iter().collect())
            .unwrap_or_default();
        list.sort_by(|a, b| {
            a.start
                .total_cmp(&b.start)
                .then(a.pitch.total_cmp(&b.pitch))
        });
        by_channel.insert(
            c.id.clone(),
            json!({"name": c.name, "notes": list.into_iter().map(note_json).collect::<Vec<_>>()}),
        );
    }
    json!({"pattern": p.id, "bars": p.bars, "channels": by_channel})
}

fn set(project: &mut Project, key: &str, value: &str) -> Result<(), Failure> {
    let number = |lo: f64, hi: f64| -> Result<f64, Failure> {
        value
            .parse::<f64>()
            .ok()
            .filter(|v| (lo..=hi).contains(v))
            .ok_or_else(|| usage(format!("{key} must be a number from {lo} to {hi}")))
    };
    match key {
        "bpm" | "tempo" => project.bpm = number(20.0, 400.0)?,
        "swing" => project.swing = number(0.0, 1.0)?,
        "master-gain" => project.master_gain = number(0.0, 1.5)?,
        "name" => {
            let name = value.trim();
            if name.is_empty() {
                return Err(usage("the name cannot be empty"));
            }
            project.name = name.to_string();
        }
        "loop" => {
            project.loop_enabled = match value {
                "on" | "true" | "1" => true,
                "off" | "false" | "0" => false,
                _ => return Err(usage("loop is on or off")),
            }
        }
        other => {
            return Err(usage(format!(
                "unknown setting '{other}' (bpm, swing, master-gain, name, loop)"
            )))
        }
    }
    Ok(())
}
