# Releasing Synthra

Everything below happens on a branch, in a pull request, or in a workflow
dispatch run. Nothing here creates a tag or publishes a GitHub Release: that is a
separate, explicit decision made after testers sign off.

## 1. Land the code

- Work on a branch, open a PR, keep it small enough to review.
- Required checks (`.github/workflows/pr.yml`): **Format, docs and tooling**
  (`cargo fmt --check`, `cargo xtask docs-check`, `cargo xtask plugins-check`,
  `cargo test -p xtask`), **Engine tests** on Linux, Windows and both macOS
  architectures, the **Audio smoke** jobs, and the **Synthra app** jobs (model
  and playback tests plus a window build on every platform).
- `cargo xtask docs-check` enforces that the crates, `packaging/Packager.toml`,
  `CHANGELOG.md`, `README.md` and `docs/INSTALL.md` agree on the version and on
  the installer asset names.

## 2. Bump the version (no tag yet)

Update, all to the same version:

- `crates/openbeats-app/Cargo.toml`, `crates/openbeats-audio/Cargo.toml`,
  `crates/openbeats-clap-helper/Cargo.toml`
- `packaging/Packager.toml`
- `CHANGELOG.md` (the app's Changelog tab reads it directly)
- `README.md`, `docs/INSTALL.md`, `docs/PLUGINS.md`, `plugins/README.md`

Then run `cargo xtask docs-check` and `cargo check` (the second one refreshes
`Cargo.lock`).

## 3. Build a release candidate

Trigger the Release workflow by hand (`workflow_dispatch`) on the release branch.
It builds Linux, Windows and macOS installers and uploads them as workflow
artifacts without creating a release. Report the run URL and the artifact names to
testers.

The release job in that workflow is tag-gated and does nothing on a dispatch run.

## 4. Tester gate

Nothing ships until real hardware confirms it. For an audio release that means at
least one PipeWire and one PulseAudio machine on Linux plus a Windows machine,
with the Test tone verdict, project playback, sample preview and the settings
dialog read back to us. Any failure is diagnosed from the Stream health row, Last
error, the opened-output log line and `pactl`/`aplay` output, fixed on the branch,
and rebuilt as a new candidate.

### Checking a capture on a test machine

When a tester reports "the meters move but I hear nothing", record the sink and
measure it rather than guessing. On PulseAudio or PipeWire with the Pulse bridge:

```bash
pactl load-module module-null-sink sink_name=smoke     # or use the real sink
parec --device=smoke.monitor --file-format=wav /tmp/capture.wav &
# play the test tone, then stop the recording
cargo xtask wav-rms /tmp/capture.wav 0.001
```

The command prints peak and RMS and exits non-zero below the threshold. It is also
used by the Linux live-capture check in `.github/workflows/pr.yml`, which starts
PulseAudio with a null sink, verifies that CPAL enumerates and opens the ALSA
Pulse bridge, and requires captured RMS of at least `0.001`. The offline render
remains a separate cross-platform check.

## 5. Shipping

Only after the gate passes, and only with explicit approval:

1. Create the tag from the reviewed commit and push it.
2. The Release workflow publishes the artifacts for that tag.
3. Verify the release page and the `releases/latest` response. The in-app update
   checker reads `/releases/latest` and ignores drafts and pre-releases, so a
   pre-release tag does not notify stable users; a pre-release stays invisible to
   them until a normal release exists.

### Arch package checksums

`packaging/arch/PKGBUILD` still installs the retired Tauri AppImage. With the
first GPUI release it should repackage that release's `.deb` (`/usr/bin/synthra`,
`/usr/lib/openbeats/openbeats-clap-helper`, the desktop entry and icons) with
dependencies `alsa-lib libxkbcommon libxkbcommon-x11 wayland libxcb freetype2
fontconfig vulkan-icd-loader pipewire-alsa`. Its `sha256sums` cannot be known
before the release assets exist, so they are **not** guessed here:

1. Publish the release.
2. Download the `.deb` for the published version.
3. Replace the `sha256sums` line with the real hash.
4. Regenerate `.SRCINFO` (`makepkg --printsrcinfo > .SRCINFO`) and open the PR.

The Linux release job checks that the deb declares the ALSA bridge
(`pipewire-alsa | libasound2-plugins`) and ships the CLAP helper, so a
packaging edit that drops them fails the build instead of shipping a silent app.

## Automatic updates (signed feed)

Every push to `main` builds all four platforms and, once signing is set up,
publishes signed update packages plus `latest-gpui.json` to the rolling
pre-release tagged **`updates`**. Installed apps read
`https://github.com/blsphmicwillow/Synthra/releases/download/updates/latest-gpui.json`
on launch. A package is the gzip-compressed `synthra` executable for one
platform (`synthra-gpui-<os>-<arch>.gz`); the app checks its signature against
the public key it was built with, swaps its executable and restarts. Each build
is stamped with `OPENBEATS_BUILD` (the workflow run number) and advertised as
`<version>+build.<n>`, so a fix with no version bump still reaches everyone.
Version tags (`v*`) publish the downloadable installers and do not touch the
feed.

The feed's version comes from `crates/openbeats-app/Cargo.toml` (`cargo xtask
version`). Each publish keeps the two previous builds' packages, so a download
that started against an older feed still completes.

### Moving installs of the retired Tauri app

The retired Tauri app reads `latest.json` from the same release, and its
updater can only install its own formats. So each build also publishes this
app's installers in those formats, as `synthra-bridge-<target>.<ext>`, and
`cargo xtask feed` writes `latest.json` naming them:

| Old app's target | Gets |
| --- | --- |
| `windows-x86_64-nsis` (and bare `windows-x86_64`) | the per-user setup `.exe`, run with `/P /UPDATE /R`, which cargo-packager's installer understands |
| `windows-x86_64-msi` | the `.msi`; `packaging/windows/main.wxs` gives it the old MSI's upgrade code, so it replaces the old install |
| `darwin-aarch64-app`, `darwin-x86_64-app` (and bare keys) | a `.tar.gz` of `Synthra.app`, swapped in for the old bundle |
| `linux-x86_64-appimage` | the AppImage, written over the old one |
| `linux-x86_64-deb` | the `.deb` (same package name, `synthra`), installed with `pkexec dpkg -i` |

There is no entry for RPM installs (or a bare `linux-x86_64`): there is no RPM
of this app, and the old updater would fail to install anything else on every
launch. Those users install the AppImage or deb by hand.

The feed is `<version>+build.<run number>`, the same as `latest-gpui.json`.
The old app takes a higher build of the same version as newer, and the bridge
signatures carry that version in their trusted comment (`cargo xtask sign
--app-version`), which the old app checks.

The old app kept its Projects list inside its web view. On first launch this
app copies it into its own library (`crates/openbeats-app/src/old_app`): it
reads WebKit's SQLite localStorage on Linux and macOS and WebView2's LevelDB
on Windows, read-only, once. On Windows it also removes the old
`openbeats.exe` the update leaves beside `synthra.exe`.

Packages are signed with `cargo xtask sign`, a Rust port of the Tauri signer
that reads the same secrets and writes the same `.sig` format. It refuses to
write a signature that does not verify against `packaging/updater.pub`, so a
mismatched secret fails the build instead of publishing updates nobody can
install.

### One-time setup (the repository owner, on your own computer)

The existing key pair (made with the Tauri CLI) keeps working; skip this unless
you are rotating the key.

1. Generate the key pair. Choose a password when asked and keep both files safe:

   ```bash
   cargo xtask keygen ~/.synthra/updater.key
   ```

2. In GitHub → Settings → Secrets and variables → Actions, set:
   - `TAURI_SIGNING_PRIVATE_KEY`: the full contents of `~/.synthra/updater.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: the password you chose
3. Put the **public** key (the contents of `~/.synthra/updater.key.pub`) into
   `packaging/updater.pub` and `PUBLIC_KEY` in
   `crates/openbeats-app/src/updater.rs` (a test keeps the two equal), and
   merge that change to `main`.

Apps built with the old public key cannot verify packages signed with a new
one, so after a rotation everyone installs the next build once by hand.

Never commit or share the private key. If it is lost or leaked, rotate as above.

### Stopping a bad update (kill switch)

Delete `latest-gpui.json` from the `updates` release (Releases → *Auto-update feed* →
delete the asset). Apps that find no feed do nothing. Then push a fix, or re-run
the Release workflow on a good commit to publish a new feed.

### What users get

- On launch: check, background download, signature check, install, reopen.
- Already working (edited, playing or more than 20 s in): a **Restart now**
  banner; the update installs on quit.
- A build that fails to start twice pauses automatic installs and says so.
- Settings → Updates → **Install updates automatically** turns it off.
