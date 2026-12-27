# Taccvis

A small Windows tuner for your **screen colour** and your **system audio**, in one window.
Written in Rust with the Slint UI toolkit.

> Early version (v0.2.x). Display and Audio are working; the Mixer tab is a placeholder.

## Features

**Display**
- Saturation, vibrance and hue
- Fine tune: brightness, contrast, gamma, temperature, highlights, shadows, blacks, whites, shadow tint, highlight tint
- Applied through per-monitor gamma ramps, with a colour-matrix fallback when Windows refuses ramps
- **Mode** button: Auto (default), Ramp or Matrix. If the sliders do nothing on your PC (some drivers ignore Windows gamma ramps, e.g. certain NVIDIA settings or HDR), switch to Matrix
- Double-click any slider to reset it; **Reset** puts everything back
- Your screen is returned to normal when you close the app
- Shows your graphics card; on NVIDIA cards the colours are re-applied automatically if the driver resets them

**Audio**
- Parametric equaliser with 2 to 16 bands (type, frequency, Q and gain per band)
- Live response curve, presets (Flat, Bass, Vocal, Treble, Loudness, Night)
- Preamp, bass boost, clarity, stereo width, high-pass and low-pass, automatic headroom
- Imports Equalizer APO / AutoEq text files
- Needs the free [Equalizer APO](https://sourceforge.net/projects/equalizerapo/) engine, which does the actual processing. Taccvis checks for it at startup and while running, and tells you if it is missing

**Mixer** - coming next.

**Everywhere**
- Named profiles for Display and Audio
- Hover tooltips; click a slider and use the arrow keys for fine steps (Shift = x10)
- Closes to the system tray so your colours and EQ stay applied (right-click the tray icon > Quit)
- Checks GitHub for new versions

## Install

**Easiest: download the exe**
1. Go to the [Releases](../../releases) page and download `Taccvis-vX.Y.Z.exe`.
2. Run it. Windows SmartScreen may warn because the exe is not code-signed: click **More info**, then **Run anyway**.

**Or build it yourself**
1. Download this repo and double-click `Install.bat`.
2. It installs the C++ build tools and Rust if they are missing (a large one-time download), builds the app, and adds Desktop and Start Menu shortcuts.
3. `Uninstall.bat` removes it.

Manual build: install [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools, then:

    cd app
    cargo build --release

The exe is `app\target\release\taccvis.exe`.

## Audio setup (Equalizer APO)

1. Install Equalizer APO and, in its Configurator, tick the playback device(s) you want to process. Restart if it asks.
2. Open Taccvis > Audio. If it says *needs a one-time setup*, click **Set up (admin)** and accept the prompt. This lets the app write its own config file (`taccvis.txt`) and adds one `Include:` line to Equalizer APO's `config.txt`.
3. Changes apply as you move the controls.

## Requirements

- Windows 10 or 11
- Equalizer APO for the Audio tab

## Settings

Everything is saved automatically to `%APPDATA%\Taccvis\settings.txt` and restored on launch (delete the file to start fresh).
Colours are not applied until Taccvis is running, so add it to Startup if you want them at sign-in.

## Known limitations

- Some drivers or remote-desktop sessions block gamma ramps; the app then uses the colour-matrix fallback, which is an approximation for gamma, shadows, highlights and the tints.
- The window is a fixed size.

## Development

    cd app
    cargo test                       # colour and audio maths, checked against reference values
    cargo check --features typecheck # type-check the Windows layer on Linux/macOS

Layout: `app/src/fx.rs` (colour maths), `app/src/audio.rs` (EQ maths and config text), `app/src/win.rs` (display),
`app/src/apo.rs` (Equalizer APO), `app/ui/app.slint` (interface).

## Releasing

Bump `version` in `app/Cargo.toml`, add a line to `CHANGELOG.md`, then:

    git tag vX.Y.Z
    git push origin vX.Y.Z

GitHub Actions builds the exe and attaches it to a new release. You can also run **Build Taccvis** manually from the Actions tab.

See [CHANGELOG.md](CHANGELOG.md) for what changed in each version.
