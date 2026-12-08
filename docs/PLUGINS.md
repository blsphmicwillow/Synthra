# Plugins — library, example, and hosting roadmap

> **1.1.0 status:** the source-verified Linux investigation is in
> [PLUGIN_HOST_REVERSE_ENGINEERING_1.0.7.md](PLUGIN_HOST_REVERSE_ENGINEERING_1.0.7.md).
> It records the exact compile-time gate and a CLAP-first implementation path.

## What ships in 1.0.6

Synthra 1.0.6 has a **plugin library**, not a plugin host.

- **Browse and download:** **View → Plugin library…** reads the GitHub-backed
  registry in [`plugins/registry.json`](../plugins/registry.json), resolves each
  project's GitHub Release, and opens the publisher's download URL.
- **Search and filter:** filter by VST3/CLAP and by vendor-style category
  (for example `Dynamics - Compressor`), inspect release notes, formats,
  platform, licence and asset size.
- **Offline fallback:** the same registry is bundled into the app, so the page
  still opens when GitHub is unavailable.
- **Proof plugin:** [`plugins/openbeats-gain`](../plugins/openbeats-gain) is a
  Rust `nice-plug` effect that exports **VST3 and CLAP** bundles. It is a real
  compiled plugin, not a mock, and can be loaded in Bitwig, REAPER, Ardour,
  Carla or another native host.
- **Community path:** submissions use the
  [plugin submission form](../.github/ISSUE_TEMPLATE/plugin-submission.yml), and
  maintainers update the registry after checking the repository, licence and
  release provenance.

The library never executes a downloaded binary. It does not silently install
anything, and “reviewed” means provenance was checked, not that the plugin was
security-audited.

## Native hosting status

Linux can load a CLAP effect on each channel strip for live CPAL playback. Each
instance runs in a supervised helper, and the callback communicates through
preallocated bounded queues; a stopped helper falls back to delayed dry audio.
Other strips are delayed to match the hosted path. This is an experimental first
milestone, not full plugin support.

CLAP state blobs and host-visible parameter values are captured into `.synthra`
project files and restored before playback. The Mixer provides a generic
parameter editor, and parameter changes are sent to the helper through a
bounded lock-free queue rather than a callback control path. Linux exports also
render mixer strips through their CLAP inserts before routing; a load or
processing failure aborts the export instead of silently bypassing the insert.
These paths remain experimental. Parameter automation is not implemented.
VST3 and AU are not hosted on Linux. Windows/macOS plugin helper support is not
routed into the mixer.

## Why plugins run out of process

A plugin is native code from a third party. Loading it into the studio would
let one badly behaved plugin crash or hang the whole app, and its scanning,
message loop and editor window all need care. So Synthra hosts plugins in a
separate helper process and talks to it over bounded queues; the audio
callback never waits on the helper. Each platform also needs its own host
interfaces (CLAP `clap_plugin`, VST3 `IComponent`/`IEditController`, AU
`AudioUnit`), editor windows and code-signing rules, so support arrives one
platform at a time.

## Hosting architecture and remaining milestones

1. **CLAP live insert (implemented experimentally):** the Linux sidecar loads
   the plugin before playback; the callback uses a lock-free bounded SPSC bridge
   and never makes helper protocol calls. A watchdog kills a helper that exits
   or stops making progress. Plugin latency is queried and compensated.
2. **Offline rendering (experimental):** render strips in routing order and
   process each CLAP insert in the isolated helper before strip faders, sends
   and routing. Plugin latency is aligned with the other strip paths.
3. **Parameter controls and native editor (implemented experimentally):** edit
   host-visible CLAP parameters from the Mixer and persist values with the
   project. The Mixer can open and close a supported floating CLAP GUI in the
   supervised helper while playback is active. Embedded editors and parameter
   automation remain out of scope.
4. **Additional formats/platforms:** evaluate Linux VST3 and integrate the
   existing Windows/macOS helpers into their audio paths.

## Linux hosting verification

The Linux PR workflow builds Synthra Gain and the helper, then runs:

- helper protocol tests for load, parameter changes, state restore and offline
  audio, plus native X11 GUI create/show/hide under Xvfb;
- a separate local compatibility smoke opened and closed the Dragonfly Room
  Reverb CLAP editor under Xvfb; it is not a CI package dependency;
- engine tests for live mixer processing, callback allocation, non-zero
  latency alignment, and dry fallback after a hung helper;
- a CPAL smoke run against the PulseAudio null sink, exercising an inserted
  plugin, a live parameter change, project-state capture/JSON reload, and
  playback after reopening.

The Mixer parameter editor can open a plugin's native floating CLAP GUI while
the insert is active in playback. The GUI is created in the supervised helper,
not the CPAL callback. The helper also services CLAP host timers for editors
that require periodic callbacks. Plugins without a supported X11 or Wayland GUI
return an explicit error. A floating X11 editor is made transient to the
Synthra window when the active desktop exposes an X11 window handle. CI
exercises the host lifecycle with a minimal X11 fixture; embedded editors and
parameter automation remain out of scope.

## Registry and release path

The registry points at public GitHub Releases, so plugin authors do not need to
ship an Synthra build. `cargo xtask plugins-fetch` resolves the current release
metadata into `plugins/registry.lock.json` for reproducible site/CI checks, and
the app itself caches release lookups for 15 minutes. The registry is intentionally
small and reviewed; it is not an open executable marketplace.

The first release asset is
`OpenBeatsGain-0.1.0-linux-x86_64.tar.gz` under the
`openbeats-gain-v0.1.0` tag. Install the `.clap` file in `~/.clap/` or the `.vst3`
bundle in `~/.vst3/`, then rescan in a native host.

## Platform support

| Platform | VST3 | CLAP | Audio Units | State |
| --- | --- | --- | --- | --- |
| Windows 10/11 | — | live and offline effects (experimental) | — | state and parameter-value round-trip; generic and floating native (Win32) editors |
| macOS | — | live and offline effects (experimental) | — | state and parameter-value round-trip; generic editor only (no plugin windows yet) |
| Linux | — | live and offline effects (experimental) | — | state and parameter-value round-trip; generic and floating native (X11/Wayland) editors; automation incomplete |

Plugins load through `openbeats-clap-helper`, built on `clack-host 0.2`. It
scans the standard CLAP folders and `$CLAP_PATH`, including vendor
sub-folders a few levels deep:

| Platform | Folders |
| --- | --- |
| Linux | `~/.clap`, `/usr/lib/clap`, `/usr/local/lib/clap` |
| Windows | `%COMMONPROGRAMFILES%\CLAP`, `%LOCALAPPDATA%\Programs\Common\CLAP` |
| macOS | `~/Library/Audio/Plug-Ins/CLAP`, `/Library/Audio/Plug-Ins/CLAP` (`.clap` bundles) |

It loads an entry and processes stereo f32 blocks on a dedicated thread. Its
inserts are routed through the CPAL mixer and the offline export. VST3 is out
of scope for this helper.

Plugin windows open as floating windows the plugin owns: X11 or Wayland on
Linux, Win32 on Windows, where the helper pumps their window messages on the
plugin's thread. On macOS an AppKit window would need the helper's main thread
to run AppKit's event loop, which it does not yet, so there the plugin's
parameters are edited in Synthra's own editor.

Every installer puts the helper beside the `synthra` executable (`/usr/bin` in
the deb and AppImage, the install folder on Windows, `Contents/MacOS` in the
app bundle). In a development checkout, build it and the app finds it in
`target/`:

```bash
cargo build -p openbeats-clap-helper
```

(The retired Tauri app also had a Windows/macOS `plughost-helper`; it was never
routed into the mixer and was removed with Tauri.)

The helper is spawned by Rust with piped stdin/stdout for control and audio
blocks. The CPAL callback only reads/writes bounded in-memory queues; it never
waits on the helper.

### Latency and delay compensation

The helper reports each plugin's latency plus its bridge latency (two blocks
of the helper's quantum). The mixer compensates along the routing graph: a
strip's input latency is the largest output latency of the strips feeding
it, and each feeding strip is delayed by the difference, so every path
reaches a bus, and the master, at the same time. Playlist audio clips, which
join after the mixer, are delayed by the master's total. Each strip has one
delay, set for its main route, so a send to a different bus can arrive early
when the two paths differ. Audio settings shows output latency plus the
plugins' delay.

### Crash handling

CLAP instances load in a helper process, never in the app process. If the
helper crashes or stops making progress, the watchdog terminates it, the strip
reports “plugin stopped,” and playback continues through latency-matched dry
audio. Starting playback again creates a fresh helper.
