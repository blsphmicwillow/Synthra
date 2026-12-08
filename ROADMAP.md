# Roadmap

Ordered by impact, not by promise. Nothing here has a date.

## Next
- **Plugin windows on macOS** — CLAP inserts play on macOS, but their own windows need the helper to run AppKit on its main thread; until then their parameters are edited in Synthra's editor.
## Done
- **Non-destructive per-clip effects and clip automation** — audio clips take transpose, stereo width, polarity and a volume curve (flat, swell, fade away, dip, pump) on top of gain, pan, fades, reverse and normalize, all applied while playing and exporting without touching the media.
- **Side-by-side project comparison** — History's Compare shows a snapshot and the current song in two columns (song settings, channels, patterns, playlist, mixer), with changes highlighted.
- **MPE input** — per-note pitch bend and pressure from MPE controllers (member channels, ±48 semitones, master-channel bend on top), and the ordinary pitch wheel, channel and polyphonic aftertouch on any keyboard.
- **Dockable panels and a second window for the mixer** — View docks the Browser and the Channel rack to either side of the main view or hides the rack, workspace layouts remember it, and the Mixer and Piano roll open in windows of their own.
- **Plugin delay compensation and a latency readout** — plugin latency is compensated along every routing path (a plugin on a channel feeding a bus with its own plugin included), playlist audio clips are held back to match, and Audio settings shows output + plugin latency.
- **Wavetable synth** — a native, band-limited Wavetable instrument with a built-in morphing table and user wavetable import (2048-sample frames or any single cycle). It sits beside the other voices rather than replacing them, and costs nothing in songs that do not use it.
- **Plugin hosting on Windows and macOS** — the CLAP helper, its scanning and its mixer and export routing run on all three systems, tested in CI against a real plugin on each; plugin windows open on Linux and Windows.
- **Signed updates** — live: every push to `main` publishes a signed feed, and installs of the retired Tauri app move to this one through the same feed ([docs/RELEASING.md](docs/RELEASING.md#automatic-updates-signed-feed)).
- **Fully abandoning Tauri for GPUI** — the GPUI app is the only Synthra; the Tauri + React app, the browser build and the npm toolchain are gone, installers come from cargo-packager, and the release tooling is Rust (`cargo xtask`).
- **Native GPUI desktop app** — the whole studio rebuilt in Rust on GPUI, with signed in-place updates (1.1.3).
- **Pan automation in the native engine and exports** (1.1.3).
- **Recording count-in** — one or two bars of metronome before a MIDI or audio take, cancelled by Play or Stop.
- **Session view (clip launcher)** — a scenes × tracks grid of pattern slots with bar-, beat- or 1/16-quantized launching, scene launch and per-track stop.
- **Mixer folders and strip freeze** — group strips under collapsible folders; freeze a channel-fed strip in Song mode so its instruments and inserts stop running while its fader, pan, mute, solo, sends, routing and automation stay live.

## Later
- Drawing clip volume curves point by point on the clip itself, and per-clip filters and EQ (they need per-clip state in the playback engine).
- Non-destructive per-clip effects and clip automation (1.1.1 has destructive clip processing with undo: stretch, pitch, noise reduction, spectral edits).
- Dockable panels and a second window for the mixer.
- Side-by-side project comparison (1.1.1 lists the changes between a snapshot and the current project).
- Dockable panels and a second window for the mixer.
- Native MIDI 2.0 (UMP) input, for high-resolution velocity and controllers. MIDI 2.0 devices already work through their MIDI 1.0 fallback; reading UMP needs the operating systems' newer MIDI APIs, which the MIDI library Synthra uses does not offer yet.
- Recording MPE expression into notes (per-note bend and pressure curves); today it plays live.
- MIDI 2.0 input and MPE.
- ARA-style integration is **not** planned: it depends on closed host APIs.
- Model-based stem separation is **not** planned: a separation model and its runtime would add tens of megabytes to a deliberately small app. The built-in on-device separation (drums, bass, vocals, other) stays.
- Native-speaker review of the translations (Spanish, French, German, Italian, Brazilian Portuguese, Dutch, Polish, Japanese, Simplified Chinese).

## Known gaps
- Installers are unsigned unless signing secrets are configured; macOS and Windows will warn.
- No cloud sync, accounts or telemetry. Projects are local JSON.
- Assistants are local heuristics, not generative models; they explain and correct, they do not compose full songs.

## How to help

Pick an item above, or a [good first issue](https://github.com/blsphmicwillow/Synthra/contribute). A hardware report for Windows or macOS audio, or for plugin routing, is as useful as a patch. See [CONTRIBUTING.md](CONTRIBUTING.md).
