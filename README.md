# Hatem's Lucent

**An unofficial, modified version of [Lucent Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian), the glass taskbar for Windows 10 and 11 made by [Ayoub-Yone](https://github.com/Ayoub-Yone).**

> [!IMPORTANT]
> The app itself is Ayoub-Yone's work, together with the [contributors of the original project](docs/README-original.md#contributors). This version only adds the features and fixes listed below. It is not made, reviewed or supported by the original author.
>
> - Want the official app? [Get it here](https://github.com/Ayoub-Yone/Lucent-Obsidian/releases/latest).
> - Like the app? [Support its author on Ko-fi](https://ko-fi.com/ayoubyone).
> - Found a problem in this version? Report it **here**, not to the original project.

Based on Lucent Obsidian **3.0.21**. Everything the original does is still here: the music player with lyrics, themes, widgets, search, tray icons, 17 languages and the rest. Its full description is in [the original README](docs/README-original.md).

## What this version adds

Everything below is in **Settings › Extras**, and each feature has its own switch.

### A Start button that eats files

![The Start picture turns into a creature that swallows files and shows how many it holds](docs/file-pocket.png)

Drag one or more files over the bar and the Start button's picture turns into a small creature that watches them. Drop them on it and it swallows them.

- **Take them out in one go.** Drag from the button into a chat, an email or a folder: all the files land together, even if they came from different folders.
- **Right-click the button** to copy all the files (then paste with Ctrl+V) or to empty it.
- **Your files never move.** Only their locations are remembered, so do not delete or move a file before you have sent it.
- It empties itself after you send the files. Turn that off to send the same files to several people.

On by default. Nothing shows until you drag a file over the bar.

### Rounded screen corners

Black, smooth corners that make the whole screen look rounded.

- Choose all four, only the top, only the bottom, or any mix.
- Radius from 4 to 96 px.
- They hide in fullscreen games and videos, clicks go through them, and they do not appear in screenshots or screen sharing.

Off by default.

### Stone across the whole bar

The polished stone behind the Start button can cover the whole bar instead of a flat colour. It works with the colour themes and Liquid Glass, and it stays when you use your own picture or GIF as the Start button.

Off by default.

### Small things

- Opening Lucent while it is already running shows its Settings. The original does nothing in that case.
- An animated Start picture rests while the bar is hidden, and its frames are kept in memory once instead of twice.
- Lucent's invisible helper windows no longer show up as blank entries when you share a window in Discord or a browser.

## Install

1. Download `HatemsLucent_<version>_x64-setup.exe` from the [latest release](https://github.com/Hatem9899/hatems-lucent/releases/latest).
2. Run it. The app is not signed, so SmartScreen may warn you: click **More info**, then **Run anyway**.
3. Press **Ctrl + Alt + Shift + R** at any time to get the Windows taskbar back.

**It replaces the official Lucent Obsidian.** It keeps that name for its folder, its shortcut and its settings, so you can have one or the other, not both. Your settings, pinned apps and widgets are kept. To go back, run the official installer.

## Good to know

- Windows 10 or 11, 64-bit.
- These additions were tested on one Windows 11 PC with one screen. If something is wrong on yours, please open an issue and say which Windows version and how many screens you have.
- Updates: the app looks for new versions in this repository, not in the original one, and installs one only when you ask for it. Each update is checked against a SHA-256 hash and our own signature before it runs.
- The additions themselves send nothing over the network.
- Each release lists the SHA-256 hash of its installer. To compare:

```powershell
Get-FileHash .\HatemsLucent_*_x64-setup.exe -Algorithm SHA256
```

## Build from source

You need Windows 10 or 11 x64, Rust stable (MSVC) and NSIS 3 for the installer.

```powershell
cargo test --workspace
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
```

The main files of this version's additions:

| Feature | Code |
|---|---|
| File pocket | `crates/lucent-app/src/pocket.rs`, `crates/lucent-core/src/storage/pocket.rs` |
| Screen corners | `crates/lucent-app/src/corners.rs` |
| Stone bar | `crates/lucent-app/src/dock.rs`, `crates/lucent-render/src/ui.rs` |

## Credits

- **Hatem** made this modified version.
- **[Ayoub-Yone](https://github.com/Ayoub-Yone)** created Lucent and [Lucent Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian). The contributors and testers of the original project are listed in [its README](docs/README-original.md#contributors).
- **[Coucou](https://github.com/Louis-CFM/coucou)** by Louis Raillé inspired the file pocket, and the timing of its swallowing animation comes from Coucou's code (MIT). The creature is our own drawing; Coucou's character, sounds and artwork are not used.
- The additions were written with the help of [Claude Code](https://claude.com/claude-code).

More in [CREDITS.md](CREDITS.md).

## License

[MIT](LICENSE), the same as the original. Copyright (c) 2026 Ayoub-Yone for the original work; modifications by Hatem.
