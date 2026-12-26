# Wallpaper RS

**English** · [Tiếng Việt](README.vi.md) · [简体中文](README.zh-CN.md)

An ultra-light live wallpaper app for Windows 11, written in Rust. It plays videos behind your desktop icons and gets out of the way when you need your PC for something else.

![Library](docs/library.png)

## Features

- **Videos and pictures**: MP4, M4V, MOV, WMV and MKV videos; JPG, PNG and BMP pictures. Sound is never played.
- **Multiple monitors**: the same picture on every monitor, one picture spanning all of them, or a single monitor.
- **Rests by itself** when a full-screen app is running, windows cover the desktop, the PC is locked, the display is off, or a laptop runs on battery. Its memory is then given back.
- **Optimizes oversized videos**: a 4K video on a 1080p screen gets a screen-sized copy, which needs far less memory. The original is not touched.
- **Live measurements** of CPU, RAM and GPU use, for the app and for the whole PC.
- **Your choice** of frame rate limit, GPU, placement, main colour, startup and shortcuts.
- **Three languages**: English, Vietnamese and Simplified Chinese.

| Monitor | Settings |
|---|---|
| ![Monitor](docs/monitor.png) | ![Settings](docs/settings.png) |

## How light is it?

Measured on one laptop with two 1080p monitors, playing a 60 FPS video on the integrated AMD GPU:

| Situation | RAM | GPU (3D) |
|---|---|---|
| Resting, only the tray icon | about 1.5 MB | 0% |
| One monitor | 66 MB | 7% |
| Two monitors, same picture | 66 MB | 12% |
| Two monitors, one spanning picture | 185 MB | 13% |

RAM is private working set. Hardware video decoding, shown separately by Windows, took another 17 to 26%. The settings window uses about 150 MB, but only while it is open. Results differ between PCs and videos.

## Install

1. Download `WallpaperRS-Setup-x.y.z.exe` from the [latest release](https://github.com/Penz7/wallpaper-rs/releases/latest).
2. Run it. Administrator rights are not needed.

The installer is not signed, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**.

**Requirements:** 64-bit Windows 11, version 24H2 or later. Some videos, such as HEVC, need a codec from the Microsoft Store.

## Use

- Click **Add**, or drop files into the window, then click a card to apply it.
- Closing the window keeps the wallpaper running. Click the tray icon to open it again; right-click it to pause or exit.
- Choosing a picture replaces the normal Windows wallpaper, which also turns off a Windows slideshow.

Settings and optimized copies are kept in `%LOCALAPPDATA%\wallpaper-rs`.

### Command line

```text
wallpaper-rs                 start and open the window
wallpaper-rs --tray          start without a window
wallpaper-rs FILE            use this picture or video
wallpaper-rs --quit          stop
```

## Build from source

You need [Rust](https://rustup.rs) with the MSVC toolchain and the Visual Studio C++ Build Tools.

```powershell
git clone https://github.com/Penz7/wallpaper-rs
cd wallpaper-rs
cargo test
cargo build --release
```

Keep `wallpaper-rs.exe` and `wallpaper-ui.exe` from `target\release` in the same folder.

To make the installer, get [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`winget install JRSoftware.InnoSetup`) and run:

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

## How it works

| Process | Role | Lifetime |
|---|---|---|
| `wallpaper-rs --tray` | Tray icon; decides when to play or rest | Always |
| `wallpaper-rs --play` | Decodes and draws the video | Only while playing |
| `wallpaper-rs --prepare` | Makes optimized copies, sets pictures | A few seconds |
| `wallpaper-ui` | Library, measurements and settings | While the window is open |

Ending a process is the surest way to return its memory, so everything heavy lives in a short-lived one. Videos are decoded by Media Foundation on the GPU and drawn by the Direct3D 11 video processor. Each frame is decoded once, however many monitors show it.

The window sits between the desktop icons and the wallpaper. This relies on undocumented Windows behaviour, so a future Windows update could break it.

## License

[MIT](LICENSE) © 2026 DatC
