# Taccvis changelog

## 0.4.1
- Rounded window corners (square again in fullscreen) and a seamless title bar that matches the window body.

## 0.4.0
- Profiles: save, load and delete named profiles for Display and for Audio (type a name, press Save).
- Update checker: looks at the GitHub releases on start (and on click) and offers the download.
- Tooltips on every slider (hover the label or track).
- Keyboard: click a slider, then use the arrow keys to fine-tune (Shift = x10, Home = reset). On the EQ, Left/Right pick a band and Up/Down move its gain by 0.1 (Shift = 1.0).
- The selected slider is highlighted.
- Custom title bar: minimise, fullscreen and close; drag to move, double-click to toggle fullscreen.
- Close now hides to the system tray (right-click it to Quit); colours and EQ stay applied.
- Removed auto headroom; the preamp is exactly what you set.

## 0.3.0
- Settings are saved and restored: all Display sliders, the display Mode, the open tab, and the whole Audio setup (bands, effects, on/off). Stored in %APPDATA%\Taccvis\settings.txt.
- Saved colours are applied again when the app starts.

## 0.2.5
- Fixed display control on NVIDIA (and other) cards: monitors are now opened with the "DISPLAY" driver name, as Windows expects. Before, only the primary monitor's fallback path worked.
- New Display "Mode" button: Auto / Ramp / Matrix. Matrix mode does everything through the colour matrix, for setups where the driver ignores Windows gamma ramps.
- Equalizer APO setup no longer flickers: status checks are read-only and the config file is only rewritten when its content changes, so Equalizer APO is not made to reload every few seconds.

## 0.2.4
- Detects the graphics card (shown on the Display tab); on NVIDIA cards, colours are re-applied automatically when the driver resets them (mode change, game exit, control-panel change).
- Checks for Equalizer APO at startup and every 2 seconds, so installing or setting it up while Taccvis is open is picked up without a restart. The status turns amber when it is missing or needs setup.

## 0.2.3
- EQ curve is aligned to the faders: each band's frequency sits directly above its fader.
- Curve runs edge to edge; highlight and line are now one shape so they always match.
- Bands stay sorted by frequency when you change one.

## 0.2.2
- EQ curve and highlight now span the full width of the graph.
- Band faders keep the knob inside the box (it no longer covers the frequency label at +12 dB).

## 0.2.1
- EQ curve now has a highlighted fill underneath it.
- Audio tab fits the window (the status row and Set up button were cut off).

## 0.2.0
- New Audio tab: parametric EQ (2-16 bands, per-band type / frequency / Q / gain), response curve, presets,
  preamp, bass boost, clarity, stereo width, high/low-pass, auto headroom, Equalizer APO import,
  one-time Equalizer APO setup button.
- Version number shown in the sidebar.
- Fixed slider fill drawing in the middle of the track.

## 0.1.0
- Display tab: colour (saturation, vibrance, hue) and ten fine-tune sliders; gamma ramps with
  readback check and colour-matrix fallback.
