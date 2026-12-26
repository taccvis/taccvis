Taccvis
A small Windows tuner for your screen colour and your system audio, in one window.
Written in Rust with the Slint UI toolkit.
> Early version (v0.2.x). Display and Audio are working; the Mixer tab is a placeholder.
Features
Display
Saturation, vibrance and hue
Fine tune: brightness, contrast, gamma, temperature, highlights, shadows, blacks, whites, shadow tint, highlight tint
Applied through per-monitor gamma ramps, with a colour-matrix fallback when Windows refuses ramps
Double-click any slider to reset it; Reset puts everything back
Your screen is returned to normal when you close the app
Audio
Parametric equaliser with 2 to 16 bands (type, frequency, Q and gain per band)
Live response curve, presets (Flat, Bass, Vocal, Treble, Loudness, Night)
Preamp, bass boost, clarity, stereo width, high-pass and low-pass, automatic headroom
Imports Equalizer APO / AutoEq text files
Needs the free Equalizer APO engine, which does the actual processing
Mixer - coming next.
Install
Easiest: download the exe
Go to the Releases page and download `Taccvis-vX.Y.Z.exe`.
Run it. Windows SmartScreen may warn because the exe is not code-signed: click More info, then Run anyway.
Or build it yourself
Download this repo and double-click `Install.bat`.
It installs the C++ build tools and Rust if they are missing (a large one-time download), builds the app, and adds Desktop and Start Menu shortcuts.
`Uninstall.bat` removes it.
Manual build: install Rust and the Visual Studio C++ Build Tools, then:
    cd app
    cargo build --release

The exe is `app\target\release\taccvis.exe`.
Audio setup (Equalizer APO)
Install Equalizer APO and, in its Configurator, tick the playback device(s) you want to process. Restart if it asks.
Open Taccvis > Audio. If it says needs a one-time setup, click Set up (admin) and accept the prompt. This lets the app write its own config file (`taccvis.txt`) and adds one `Include:` line to Equalizer APO's `config.txt`.
Changes apply as you move the controls.
Requirements
Windows 10 or 11
Equalizer APO for the Audio tab
Known limitations
Settings are not saved between launches yet.
Some drivers or remote-desktop sessions block gamma ramps; the app then uses the colour-matrix fallback, which is an approximation for gamma, shadows, highlights and the tints.
The window is a fixed size.
Development
    cd app
    cargo test                       # colour and audio maths, checked against reference values
    cargo check --features typecheck # type-check the Windows layer on Linux/macOS

Layout: `app/src/fx.rs` (colour maths), `app/src/audio.rs` (EQ maths and config text), `app/src/win.rs` (display),
`app/src/apo.rs` (Equalizer APO), `app/ui/app.slint` (interface).
Releasing
Bump `version` in `app/Cargo.toml`, add a line to `CHANGELOG.md`, then:
    git tag vX.Y.Z
    git push origin vX.Y.Z

GitHub Actions builds the exe and attaches it to a new release. You can also run Build Taccvis manually from the Actions tab.
See CHANGELOG.md for what changed in each version.
