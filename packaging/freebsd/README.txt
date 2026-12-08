Synthra for FreeBSD (x86_64)
============================

A portable build: unpack it anywhere and run ./synthra.

Runtime packages (install once):

    pkg install alsa-lib libxkbcommon libX11 libxcb vulkan-loader wayland fontconfig freetype2

Synthra draws with Vulkan, so the GPU driver needs Vulkan support. For
example, install drm-kmod and mesa-dri for Intel and AMD graphics, or the
nvidia-driver package for NVIDIA.

Sound goes through ALSA, which FreeBSD provides on top of OSS with the
alsa-plugins package:

    pkg install alsa-plugins

What differs from Linux, Windows and macOS:

- No automatic updates. Download the newest tarball from the Releases page.
- No MIDI keyboard input (the MIDI library has no FreeBSD backend yet).
- CLAP plugin inserts are not hosted.

Files:

    synthra                 the app
    synthra.png             icon for a desktop entry

Report problems at https://github.com/blsphmicwillow/Synthra/issues
