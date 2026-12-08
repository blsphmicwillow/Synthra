# Architecture

Synthra is one Cargo workspace. Everything the user sees and hears is Rust.

```
┌──────────────────────── crates/openbeats-app (binary `synthra`) ─────────────────────────┐
│  ui/*            GPUI views: shell, rack, piano roll + tool windows, playlist, mixer,     │
│                  session, analyzer, dialogs, palette, tour                                │
│  model, edit,    the .synthra project, editing operations, undo/redo, note tools,         │
│  history, …      groove, session, folders, automation, presets, themes, i18n              │
│  playback        project → engine snapshot                                                │
│  render, stems,  offline export, stem export, freeze, analysis, assistants                │
│  clap, updater   Linux CLAP hosting (through the helper), signed in-place updates         │
└──────────────────────────────────────────┬───────────────────────────────────────────────┘
                                           │ snapshots, transport commands, meters
┌──────────────────────────── crates/openbeats-audio ──────────────────────────────────────┐
│  sequencer, 29 procedural voices, mixer graph (inserts, routing, sends, sidechain),       │
│  automation, master EQ → compressor → limiter, decoding, CPAL device layer                │
└──────────────────────────────────────────┬───────────────────────────────────────────────┘
                                           │ stdin/stdout protocol (Linux)
┌──────────────────────── crates/openbeats-clap-helper ────────────────────────────────────┐
│  out-of-process CLAP host: scans, loads and runs plugins away from the audio callback     │
└───────────────────────────────────────────────────────────────────────────────────────────┘

crates/xtask   `cargo xtask`: docs check, update signing and feed, plugin registry, WAV check
packaging/     cargo-packager config, icons, the updater public key
```

## Data model

`crates/openbeats-app/src/model.rs` holds the `.obeats` project:

- **Channel**: one instrument (procedural preset or imported sample) with mixer routing, mute/solo and step logic.
- **Pattern**: notes per channel; the step grid and piano roll are two views of the same notes.
- **Playlist**: tracks containing **clips**; a clip references a pattern or an audio file and carries start/length/offset, gain, pan, pitch, stretch and fades.
- **Strip**: a mixer channel with inserts, sends, volume, pan, automation and routing to a bus or master.
- **Project**: channels, patterns, playlist, strips, tempo, swing, session grid and UI state.

Ids are stable strings. Undo and redo (`history.rs`) keep whole-project
snapshots, which keeps effect and automation edits simple and reliable at this
project size. In the UI, `Studio::edit` makes one undo step per gesture.

## Audio

The engine (`crates/openbeats-audio`) runs in the CPAL callback. The app sends it
a snapshot of the project (`playback.rs`) whenever the song changes; the
callback never allocates or locks on the hot path. Offline export (`render.rs`),
stems, freezes and the analyzer drive the same graph faster than real time, so a
bounce sounds like playback.

On Linux, CLAP inserts run in `openbeats-clap-helper`, a separate process, so a
crashing plugin cannot take the studio down. The helper is installed in
`/usr/lib/openbeats/` by the deb and AppImage, or found in `target/` during
development.

## Interface

GPUI draws the window on the GPU (Vulkan on Linux, Metal on macOS, DirectX on
Windows). `ui/app.rs` holds the `Studio` view: project, transport, selection,
dialogs and settings. Each area renders from that state; knobs and faders share
one drag/wheel path (`ValueTarget`). Strings go through `tr("…")` and the JSON
files in `assets/i18n-gpui/`; `tests/i18n_coverage.rs` fails when a key is
missing from a language.

## Persistence

Projects, autosave and crash-recovery snapshots, media and settings live under
the platform data folder in `studio.openbeats.app` (see
[INSTALL.md](INSTALL.md#where-data-lives)). Media files are stored under their
SHA-256 hash.

## Updates

`updater.rs` reads `latest-gpui.json` from the `updates` release, checks the
package's minisign signature against the public key compiled into the app
(`packaging/updater.pub`), swaps the executable and restarts. CI signs the
packages with `cargo xtask sign`; see [RELEASING.md](RELEASING.md).

## History

Until 1.1.4 Synthra also shipped a Tauri + React app with a Web Audio engine.
Many module comments still name the TypeScript file a module was ported from
(`src/store.ts`, `Mixer.tsx`, …); those files are in the git history at the
`v1.1.4` tag.
