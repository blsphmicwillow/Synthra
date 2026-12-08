# Installing Synthra 1.1.4

Synthra is a native desktop app for Linux, Windows and macOS. Every installer
on this page is built and tested by GitHub Actions and attached to the
[v1.1.4 release](https://github.com/blsphmicwillow/Synthra/releases/tag/v1.1.4).

| Platform | Release file | Install |
| --- | --- | --- |
| Arch Linux | `openbeats-bin` (local package) | `cd packaging/arch && yay -Bi .` |
| Linux (any x86_64) | `Synthra_1.1.4_amd64.AppImage` | `chmod +x`, then run |
| Debian / Ubuntu | `Synthra_1.1.4_amd64.deb` | `sudo apt install ./Synthra_1.1.4_amd64.deb` |
| Fedora / RHEL | `Synthra-1.1.4-1.x86_64.rpm` | `sudo dnf install ./Synthra-1.1.4-1.x86_64.rpm` |
| Windows 10/11 | `Synthra_1.1.4_x64-setup.exe` or `.msi` | Run the installer |
| macOS (Apple silicon) | `Synthra_1.1.4_aarch64.dmg` | Open the DMG, drag to Applications |
| macOS (Intel) | `Synthra_1.1.4_x64.dmg` | Open the DMG, drag to Applications |
| Source | `git clone` | [Build from source](#build-from-source) |

**New desktop app (GPUI):** the release also carries `synthra-gpui-linux-x86_64.gz`,
`synthra-gpui-windows-x86_64.gz`, `synthra-gpui-darwin-aarch64.gz` and
`synthra-gpui-darwin-x86_64.gz`. Each is one compressed program: unpack it
(`gunzip`, or 7-Zip on Windows), make it executable on Linux and macOS
(`chmod +x`) and run it. It updates itself from then on.


1.1.1 is the first release with an Intel-Mac installer.
No account or internet connection is required.

> **Fully abandoning Tauri for GPUI.** 1.1.4 is the last release whose
> installers are the Tauri app. From the next release, every installer is the
> GPUI app: `synthra_<version>_amd64.deb` (installs `/usr/bin/synthra`),
> `synthra_<version>_x86_64.AppImage`, a per-user Windows setup `.exe` and an
> `.msi`, and macOS DMGs. There is no RPM after 1.1.4. Coming from the Tauri
> app: installs of it update to the new app by themselves (RPM installs
> excepted: install the AppImage or deb by hand). The old Projects list is
> copied into the new one on first launch, and `.obeats` files (they open as
> they are; saving writes the new `.synthra` format), crash-recovery snapshots
> and imported media carry over.

## Verify downloads

Every release includes `SHA256SUMS.txt`. Download it next to the installer and
check the file before running it.

Linux and macOS:

```bash
curl -L -O https://github.com/blsphmicwillow/Synthra/releases/download/v1.1.4/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt --ignore-missing
```

Windows PowerShell:

```powershell
Get-FileHash .\Synthra_1.1.4_x64-setup.exe -Algorithm SHA256
```

Compare the printed hash with the matching line in `SHA256SUMS.txt`. Download
assets from the release page over HTTPS rather than a mirror.

## Arch Linux

The package lives in [`packaging/arch`](../packaging/arch) and is named
`openbeats-bin`. It installs the official 1.1.4 AppImage under `/opt/openbeats`,
creates `/usr/bin/openbeats`, and installs the desktop entry and icon.

### Install from this repository

```bash
sudo pacman -S --needed base-devel git

git clone https://github.com/blsphmicwillow/Synthra.git
cd Synthra/packaging/arch

yay -Bi .
```

`yay -Bi` builds and installs the local `PKGBUILD` and offers to install missing
dependencies. To install them yourself first:

```bash
sudo pacman -S --needed gtk3 gstreamer gst-plugins-base gst-plugins-good \
  gst-plugins-bad gst-plugins-ugly gst-libav libpulse alsa-lib \
  libayatana-appindicator librsvg openssl xdg-utils hicolor-icon-theme

# Choose the audio server you actually use:
sudo pacman -S --needed pipewire-pulse   # PipeWire (recommended)
# sudo pacman -S --needed pulseaudio     # PulseAudio instead
```

The package declares `pulse-native-provider`, so `pacman` requires either
`pipewire-pulse` or `pulseaudio`. Do not install both; they conflict. Log out
and back in after switching audio servers.

### AUR status

`yay -S openbeats-bin` works only after the package is published to the AUR.
It is **not published yet**. Use the local build above; the maintainer steps are
in [`packaging/arch/README.md`](../packaging/arch/README.md).

### Verify and uninstall

```bash
command -v openbeats
openbeats
yay -Rns openbeats-bin
```

## AppImage (portable Linux)

```bash
curl -L -o Synthra.AppImage \
  https://github.com/blsphmicwillow/Synthra/releases/download/v1.1.4/Synthra_1.1.4_amd64.AppImage
chmod +x Synthra.AppImage
./Synthra.AppImage
```

The AppImage bundles WebKitGTK, GTK 3, GStreamer and the audio plugins Web Audio
needs. The host must provide:

- a working X11 or Wayland session;
- a PulseAudio-compatible server (`pipewire-pulse` or `pulseaudio`);
- FUSE 3 (`sudo pacman -S fuse3` on Arch, `libfuse2` on Ubuntu 22.04+), **or**
  launch with `--appimage-extract-and-run`.

If a file manager or older Shelly reports `InvalidExe`, update the frontend and
install FUSE 3, or bypass the mount:

```bash
./Synthra.AppImage --appimage-extract-and-run
```

## Debian / Ubuntu

```bash
curl -L -O https://github.com/blsphmicwillow/Synthra/releases/download/v1.1.4/Synthra_1.1.4_amd64.deb
sudo apt install ./Synthra_1.1.4_amd64.deb
openbeats
```

Use `apt install ./file.deb` rather than `dpkg -i` so dependencies resolve.
CI builds this package on Ubuntu 22.04 (glibc 2.35), so it runs on 22.04 and
newer. A locally built package follows the host's glibc and may not start on
older distributions.

The package declares WebKitGTK 4.1, the GStreamer audio stack and a
PulseAudio-compatible server. Uninstall with `sudo apt remove open-beats`.

## Fedora / RHEL

```bash
sudo dnf install ./Synthra-1.1.4-1.x86_64.rpm
openbeats
```

The RPM declares the GStreamer audio plugins and a PipeWire-Pulse/PulseAudio
server, so no separate multimedia package list is required. Uninstall with
`sudo dnf remove open-beats`.

## Windows 10/11

1. Download `Synthra_1.1.4_x64-setup.exe` (or the `.msi`) from the release.
2. Run the installer. Administrators can deploy the `.msi` instead.
3. The installer uses the WebView2 download bootstrapper. If WebView2 is
   missing, setup downloads the Evergreen Runtime once; allow network access on
   the first install.
4. SmartScreen may warn because the build is not code-signed: **More info →
   Run anyway**, but only for a file downloaded from the release page.

Desktop playback uses the native Rust/CPAL engine and the default Windows output
device; the browser build falls back to Web Audio. No extra audio driver is
required. Uninstall from **Settings → Apps → Synthra**.

## macOS (Apple silicon and Intel)

1. Download `Synthra_1.1.4_aarch64.dmg` (Apple silicon) or `Synthra_1.1.4_x64.dmg` (Intel).
2. Open the DMG and drag **Synthra** to **Applications**.
3. The build is not notarised. On first launch, Control-click the app, choose
   **Open**, then confirm. Alternatively clear the quarantine flag:

```bash
xattr -dr com.apple.quarantine /Applications/Synthra.app
open /Applications/Synthra.app
```

`Synthra_aarch64.app.zip` and `Synthra_x64.app.zip` contain the same app bundles. Desktop playback uses the
native Rust/CPAL engine (CoreAudio); no extra audio install is needed. Uninstall by moving the app to the Trash.

## FreeBSD (x86_64)

Download `synthra_<version>_freebsd-x86_64.tar.gz` from the release, unpack
it and run `./synthra`. It needs FreeBSD 14 or newer, a GPU driver with Vulkan
support and these packages:

```bash
pkg install alsa-lib alsa-plugins libxkbcommon libX11 libxcb vulkan-loader wayland fontconfig freetype2
```

The FreeBSD build has no automatic updates, no MIDI keyboard input and no
CLAP plugin hosting yet. The `README.txt` in the tarball has the details.

## Build from source

Use this when your distribution or architecture has no package, or when you want
to test a change. Full platform notes are in [BUILDING.md](BUILDING.md).

Requirements: Rust 1.92+ and, on Linux, the window and ALSA headers below.
No Node or npm.

```bash
git clone https://github.com/blsphmicwillow/Synthra.git
cd Synthra
cargo run --release
```

Installers are built with cargo-packager; see
[BUILDING.md](BUILDING.md#building-installers). Only the current platform can be
packaged: build Windows on Windows and macOS on macOS.

### Linux build dependencies

Arch:

```bash
sudo pacman -S --needed base-devel alsa-lib libxkbcommon libxkbcommon-x11 \
  wayland libxcb freetype2 fontconfig vulkan-icd-loader \
  pipewire-alsa   # or pulseaudio-alsa
```

Debian/Ubuntu:

```bash
sudo apt install build-essential pkg-config libasound2-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev libxcb1-dev libfreetype6-dev \
  libfontconfig1-dev libvulkan-dev
```

Fedora:

```bash
sudo dnf install @development-tools alsa-lib-devel libxkbcommon-devel \
  libxkbcommon-x11-devel wayland-devel libxcb-devel freetype-devel \
  fontconfig-devel vulkan-loader-devel
```

Run the checks before opening a pull request:

```bash
cargo fmt --all --check
cargo test -p openbeats-app --no-default-features
cargo xtask docs-check
```

## Common problems

| Symptom | Fix |
| --- | --- |
| Transport runs but nothing is heard on Linux | The engine reaches the sound server through ALSA: install `pipewire-alsa` (or `pulseaudio-alsa` / `libasound2-plugins`), then pick the output in Settings → Audio. |
| AppImage says `dlopen(): error loading libfuse.so.2` | Install FUSE 3, or run `./Synthra.AppImage --appimage-extract-and-run`. |
| Blank or no window on Linux | The window draws with Vulkan: install or repair your GPU's Vulkan driver (`mesa-vulkan-drivers`, `vulkan-radeon`, `vulkan-intel` or the NVIDIA driver). 1.1.4 Tauri installs: try `WEBKIT_DISABLE_COMPOSITING_MODE=1 openbeats`. |
| Blank window on Windows (1.1.4 Tauri installs) | Reinstall with the current installer so the WebView2 bootstrapper can run, and allow network access during setup. |
| macOS says the app is damaged | Clear quarantine with the `xattr` command above; do not disable Gatekeeper globally. |
| App is already running / an old version opens | Close every Synthra window and relaunch. Remove an old extracted AppImage if you installed both forms. |
| Plugins do not appear in a mixer strip | Only CLAP plugins are hosted. Install them in the standard CLAP folder for your system (see [PLUGINS.md](PLUGINS.md)), then rescan in the Plugins panel. |
| No sound on Linux | Confirm `pactl info` lists a sink and that `pipewire-pulse` or `pulseaudio` is running; the AppImage cannot bundle the system sound server. |

## Where data lives

The app keeps projects, autosave and crash-recovery snapshots, imported media and
settings in one folder for your user account:

| Platform | Folder |
| --- | --- |
| Linux | `~/.local/share/studio.openbeats.app` (or `$XDG_DATA_HOME/studio.openbeats.app`) |
| Windows | `%APPDATA%\studio.openbeats.app` |
| macOS | `~/Library/Application Support/studio.openbeats.app` |

Use **File → Projects…** to open or delete songs. Exports go wherever you choose
in the save dialog. The 1.1.4 Tauri app kept its Projects list in its WebKit data
store instead; save those songs as `.obeats` files before switching. Synthra opens them and
saves them as `.synthra` from then on.

## Uninstall

| Platform | Command |
| --- | --- |
| Arch | `yay -Rns openbeats-bin` |
| Debian/Ubuntu | `sudo apt remove synthra` (1.1.4 Tauri installs: `open-beats`) |
| Fedora (1.1.4 RPM) | `sudo dnf remove open-beats` |
| AppImage | delete the file |
| Windows | Settings → Apps → Synthra → Uninstall |
| macOS | move `Synthra.app` to the Trash |
| Source build | delete the cloned directory and `target/` |

Uninstalling does not delete your projects.
