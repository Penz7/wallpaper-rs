# Wallpaper RS

[English](README.md) · [Tiếng Việt](README.vi.md) · **简体中文**

一款使用 Rust 编写的 Windows 11 超轻量动态壁纸应用。它在桌面图标后面播放视频，并在您需要电脑性能时自动让出资源。

![壁纸库](docs/library.png)

## 功能

- **视频和图片**：支持 MP4、M4V、MOV、WMV、MKV 视频，以及 JPG、PNG、BMP 图片。不播放声音。
- **多显示器**：所有屏幕显示相同画面、一幅画面跨屏延展，或仅使用一个屏幕。
- **自动休息**：有全屏应用、桌面被遮住、电脑锁定、显示器关闭或笔记本使用电池时自动停止，并释放内存。
- **优化过大的视频**：在 1080p 屏幕上使用 4K 视频时，会生成适合屏幕的副本，大幅减少内存占用。原文件保持不变。
- **实时监控**：查看本应用和整机的 CPU、内存和 GPU 占用。
- **自由设置**：帧率上限、GPU、放置方式、主题颜色、开机启动和快捷方式。
- **三种语言**：简体中文、英语和越南语。

| 监控 | 设置 |
|---|---|
| ![监控](docs/monitor.png) | ![设置](docs/settings.png) |

## 有多轻量？

在一台连接两个 1080p 屏幕的笔记本上，使用 AMD 集成显卡播放 60 FPS 视频时测得：

| 情况 | 内存 | GPU（3D） |
|---|---|---|
| 休息中，仅有托盘图标 | 约 1.5 MB | 0% |
| 一个屏幕 | 66 MB | 7% |
| 两个屏幕，相同画面 | 66 MB | 12% |
| 两个屏幕，跨屏延展 | 185 MB | 13% |

内存指专用工作集。Windows 单独统计的硬件视频解码另占 17% 到 26%。设置窗口约占 150 MB，但仅在打开时占用。结果因电脑和视频而异。

## 安装

1. 从[最新版本](https://github.com/Penz7/wallpaper-rs/releases/latest)下载 `WallpaperRS-Setup-x.y.z.exe`。
2. 运行安装程序，无需管理员权限。

安装程序没有数字签名，Windows 可能会显示“Windows 已保护你的电脑”。请点击**更多信息**，然后点击**仍要运行**。

**系统要求：** 64 位 Windows 11 24H2 或更高版本。部分视频（例如 HEVC）需要从 Microsoft Store 安装解码器。

## 使用

- 点击**添加**或将文件拖入窗口，然后点击卡片即可应用。
- 关闭窗口后壁纸会继续运行。点击托盘图标可重新打开窗口，右键点击可暂停或退出。
- 选择图片会替换 Windows 的普通壁纸，因此 Windows 的幻灯片放映也会关闭。

设置和优化后的副本保存在 `%LOCALAPPDATA%\wallpaper-rs`。

### 命令行

```text
wallpaper-rs                 启动并打开窗口
wallpaper-rs --tray          启动但不打开窗口
wallpaper-rs FILE            使用此图片或视频
wallpaper-rs --quit          停止
```

## 从源代码构建

需要 MSVC 版 [Rust](https://rustup.rs) 和 Visual Studio C++ 生成工具。

```powershell
git clone https://github.com/Penz7/wallpaper-rs
cd wallpaper-rs
cargo test
cargo build --release
```

请将 `target\release` 中的 `wallpaper-rs.exe` 和 `wallpaper-ui.exe` 放在同一文件夹中。

要制作安装程序，请安装 [Inno Setup 6](https://jrsoftware.org/isinfo.php)（`winget install JRSoftware.InnoSetup`），然后运行：

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

## 工作原理

| 进程 | 作用 | 运行时间 |
|---|---|---|
| `wallpaper-rs --tray` | 托盘图标；决定何时播放或休息 | 始终 |
| `wallpaper-rs --play` | 解码并绘制视频 | 仅播放时 |
| `wallpaper-rs --prepare` | 生成优化副本、设置图片 | 数秒 |
| `wallpaper-ui` | 壁纸库、监控和设置 | 窗口打开时 |

结束进程是归还内存最可靠的方式，因此所有占用较大的部分都放在短期运行的进程中。视频由 Media Foundation 在 GPU 上解码，并由 Direct3D 11 视频处理器绘制。无论有多少个屏幕，每一帧都只解码一次。

视频窗口位于桌面图标和壁纸之间。这依赖于 Windows 未公开的行为，未来的系统更新可能会使其失效。

## 许可证

[MIT](LICENSE) © 2026 DatC
