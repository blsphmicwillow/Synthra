# Building Synthra

Synthra is one Cargo workspace. The desktop app (`crates/openbeats-app`, binary
`synthra`) draws its interface on the GPU with [GPUI](https://www.gpui.rs/) and
plays through the native audio engine (`crates/openbeats-audio`). There is no web
view, no Node and no npm: a Rust toolchain and the platform's window and audio
headers are all you need.

## Prerequisites

### All platforms
- Rust stable 1.92+ (`rustup default stable`)

### Linux (Debian/Ubuntu)
```bash
sudo apt update
sudo apt install -y build-essential pkg-config libasound2-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev libxcb1-dev libfreetype6-dev \
  libfontconfig1-dev libvulkan-dev
```
At run time the window needs a Vulkan driver (`mesa-vulkan-drivers` on most
machines) and the engine needs the ALSA bridge to your sound server
(`pipewire-alsa`, or `libasound2-plugins` for PulseAudio).

### Arch Linux
```bash
sudo pacman -S --needed base-devel alsa-lib libxkbcommon libxkbcommon-x11 \
  wayland libxcb freetype2 fontconfig vulkan-icd-loader pipewire-alsa
```

The complete end-user guide is [INSTALL.md](INSTALL.md).

### Windows
- Visual Studio Build Tools with the **Desktop development with C++** workload (MSVC + Windows SDK).

### macOS
- Xcode command line tools (`xcode-select --install`). Intel builds from an
  Apple silicon Mac need `rustup target add x86_64-apple-darwin`.

## Run and test

```bash
cargo run --release                                 # the desktop app
cargo test -p openbeats-app --no-default-features   # model, playback, updater; no window
cargo test -p openbeats-audio                       # the engine
cargo test -p xtask                                 # release tooling
cargo fmt --all --check
```

`cargo run` with no `-p` starts the app (it is the workspace's default member).
The window feature (`ui`) is on by default; `--no-default-features` builds the
model and playback code without GPU or windowing libraries, which is how the
tests run on headless machines.

On Linux, CLAP plugins load through a helper process:
`cargo build -p openbeats-clap-helper`. In a development checkout the app finds
it in `target/debug` or `target/release`; set `OPENBEATS_CLAP_HELPER` to use
another copy.

## Performance checks

```bash
cargo run --release -p openbeats-app --no-default-features --example render_speed
```

renders the demo song offline and prints how fast the engine runs, as a share
of one CPU core, plus a fingerprint of every output sample. An engine change
that should not alter the sound must leave the fingerprint unchanged.

For profilers, `cargo build --profile profiling` builds release code with
symbols kept (`target/profiling/synthra`), which `perf record` and
`valgrind --tool=massif` can read.

The release profile (root `Cargo.toml`) uses fat LTO and builds a short list
of rarely-run dependencies (D-Bus, the keyring, shader translation, regex,
SVG, the FLAC encoder) at `opt-level = "s"`; everything on the audio and
drawing paths stays at `opt-level = 3`. To see where the size goes, install
`cargo-bloat` and run `cargo bloat --release -p openbeats-app --bin synthra
--crates`. Before adding a crate to the size list, check that the demo still
renders the same (`synthra render`, compare the files) and no slower.

## Repository tooling (`cargo xtask`)

The tools that used to be Node scripts are a Rust crate (`crates/xtask`), run
through a Cargo alias:

| Command | What it does |
| --- | --- |
| `cargo xtask version` | Prints the app version |
| `cargo xtask docs-check` | Versions agree across crates, `packaging/Packager.toml` and CHANGELOG; release links and relative links in README and INSTALL resolve |
| `cargo xtask plugins-check` | Validates `plugins/registry.json` |
| `cargo xtask plugins-fetch` | Resolves the registry's GitHub releases into `plugins/registry.lock.json` (set `GITHUB_TOKEN` to avoid the rate limit) |
| `cargo xtask sign <file>…` | Writes `<file>.sig` with the updater key (CI only; see [RELEASING.md](RELEASING.md)) |
| `cargo xtask feed …` | Builds `latest-gpui.json`, the in-app update feed, and `latest.json`, which moves installs of the retired Tauri app to this one |
| `cargo xtask wav-rms <file> [threshold]` | Fails unless a captured WAV holds audio (used by the audio smoke test) |

## Building installers

Installers are made with [cargo-packager](https://github.com/crabnebula-dev/cargo-packager)
from [`packaging/Packager.toml`](../packaging/Packager.toml):

```bash
cargo install cargo-packager --locked --version 0.11.8
cargo build --release -p openbeats-app -p openbeats-clap-helper   # the helper is Linux-only
mkdir -p target/stage && cp target/release/synthra target/release/openbeats-clap-helper target/stage/
cargo packager -c packaging/Packager.toml --release --formats deb,appimage
```

| Platform | Formats | Output (`target/packages/`) |
| --- | --- | --- |
| Linux | `deb,appimage` | `synthra_<version>_amd64.deb`, `synthra_<version>_x86_64.AppImage` |
| Windows | `nsis,wix` | `Synthra_<version>_x64-setup.exe`, `Synthra_<version>_x64_en-US.msi` |
| macOS | `app,dmg` | `Synthra.app`, `Synthra_<version>_<arch>.dmg` |

Only the current platform can be packaged; CI uses native runners for each.
Without FUSE (containers, CI), set `APPIMAGE_EXTRACT_AND_RUN=1` so linuxdeploy
unpacks itself. cargo-packager saves its AppImage tools in
`~/.cache/.cargo-packager/AppImage` with mode 0764, which current appimagetool
rejects ("AppRun … cannot execute"): run `chmod 755` on that folder's files and
package again. CI fetches them ahead with the right mode.

The deb installs `/usr/bin/synthra` and the CLAP helper in
`/usr/lib/openbeats/`, and depends on the Vulkan, Wayland, X11 and ALSA runtime
plus `pipewire-alsa | libasound2-plugins`. The Windows setup installs per user,
so the in-app updater can replace the executable without administrator rights.

### Versioning

The version must stay in sync across `crates/openbeats-app`,
`crates/openbeats-audio` and `crates/openbeats-clap-helper` (`Cargo.toml` and
`Cargo.lock`), `packaging/Packager.toml`, and a `## <version>` heading in
`CHANGELOG.md`. `cargo xtask docs-check` fails when they drift. The app's
Changelog tab reads `CHANGELOG.md` directly.

## Releases

See [RELEASING.md](RELEASING.md) for the workflow, the update feed and signing.

## Plugin example

The first-party proof plugin is a separate Rust crate with its own workspace:

```bash
cd plugins/openbeats-gain
./build.sh
```

Requirements: Rust 1.88+ and a C toolchain. The script builds both export targets
and writes `OpenBeatsGain.clap` plus `OpenBeatsGain.vst3/Contents/<platform>/`.
On Linux it also creates `OpenBeatsGain-0.1.0-linux-x86_64.tar.gz`.

Validate the plugin library entries with `cargo xtask plugins-check`. See
[PLUGINS.md](PLUGINS.md) for the registry and the native-hosting boundary.

## Verifying a build

```bash
cargo fmt --all --check
cargo test -p openbeats-app --no-default-features
cargo xtask docs-check
cargo run --release
```

Then check: audio starts, the demo song plays, save/open round-trips a project,
the Changelog tab opens, and Settings → Appearance applies a theme.
