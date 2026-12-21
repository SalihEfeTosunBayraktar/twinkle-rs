# Notice

RustyTwinkles is a native Rust rewrite of **[Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray)** by
**[Xander Frangos](https://github.com/xanderfrangos)**.

- The idea, the user-facing behaviour (tray flyout with per-monitor brightness sliders, linked
  brightness, and the other controls described in the README) come from Twinkle Tray.
- No Twinkle Tray source code is included. RustyTwinkles is written from scratch in Rust with Win32 and
  Direct2D, to reduce memory use compared with the Electron-based original.
- The application logo and tray icon (`assets/logo.png`, `assets/RustyTwinkles.ico`) are not
  byte-identical to any file in the Twinkle Tray repository. The preset glyphs in `assets/preset_icons.txt`
  are from Fluent UI System Icons by Microsoft, released under the MIT License.
- Twinkle Tray is released under the MIT License, Copyright (c) 2019 Xander Frangos. See the
  [Twinkle Tray repository](https://github.com/xanderfrangos/twinkle-tray/blob/master/LICENSE) for the license text.

If you like the idea, please star and support the original project.
