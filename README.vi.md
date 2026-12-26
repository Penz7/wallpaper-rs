# Wallpaper RS

[English](README.md) · **Tiếng Việt** · [简体中文](README.zh-CN.md)

Ứng dụng hình nền động siêu nhẹ cho Windows 11, viết bằng Rust. App phát video phía sau các icon desktop và tự nhường máy khi bạn cần hiệu năng cho việc khác.

![Thư viện](docs/library.png)

## Tính năng

- **Video và ảnh**: video MP4, M4V, MOV, WMV, MKV; ảnh JPG, PNG, BMP. Không phát âm thanh.
- **Nhiều màn hình**: cùng một hình trên mọi màn hình, một hình trải dài qua tất cả, hoặc chỉ một màn hình.
- **Tự nghỉ** khi có app toàn màn hình, desktop bị che, máy bị khóa, màn hình tắt hoặc laptop chạy bằng pin. Khi đó RAM được trả lại.
- **Tối ưu video quá lớn**: video 4K trên màn hình 1080p sẽ có một bản vừa với màn hình, tốn ít RAM hơn nhiều. File gốc giữ nguyên.
- **Theo dõi trực tiếp** CPU, RAM và GPU của app và của cả máy.
- **Tùy chỉnh** giới hạn FPS, GPU, cách đặt hình, màu chủ đạo, khởi động và lối tắt.
- **Ba ngôn ngữ**: tiếng Việt, tiếng Anh và tiếng Trung giản thể.

| Theo dõi | Cài đặt |
|---|---|
| ![Theo dõi](docs/monitor.png) | ![Cài đặt](docs/settings.png) |

## Nhẹ đến mức nào?

Đo trên một laptop có hai màn hình 1080p, phát video 60 FPS bằng GPU AMD tích hợp:

| Tình huống | RAM | GPU (3D) |
|---|---|---|
| Đang nghỉ, chỉ còn icon ở khay | khoảng 1,5 MB | 0% |
| Một màn hình | 66 MB | 7% |
| Hai màn hình, cùng một hình | 66 MB | 12% |
| Hai màn hình, một hình trải dài | 185 MB | 13% |

RAM là phần bộ nhớ riêng (private working set). Phần giải mã video bằng phần cứng được Windows tính riêng, tốn thêm 17 đến 26%. Cửa sổ cài đặt dùng khoảng 150 MB nhưng chỉ khi đang mở. Kết quả khác nhau tùy máy và video.

## Cài đặt

1. Tải `WallpaperRS-Setup-x.y.z.exe` từ [bản phát hành mới nhất](https://github.com/Penz7/wallpaper-rs/releases/latest).
2. Chạy file. Không cần quyền admin.

Bộ cài chưa có chữ ký số nên Windows có thể báo "Windows protected your PC". Bấm **More info**, rồi **Run anyway**.

**Yêu cầu:** Windows 11 64-bit, phiên bản 24H2 trở lên. Một số video, chẳng hạn HEVC, cần cài thêm codec từ Microsoft Store.

## Sử dụng

- Bấm **Thêm** hoặc kéo thả file vào cửa sổ, rồi bấm vào hình để dùng.
- Đóng cửa sổ thì hình nền vẫn chạy. Bấm icon ở khay hệ thống để mở lại, bấm chuột phải để tạm dừng hoặc thoát.
- Khi chọn ảnh, app thay hình nền thường của Windows, nên trình chiếu (slideshow) của Windows cũng bị tắt.

Cài đặt và các bản video đã tối ưu nằm trong `%LOCALAPPDATA%\wallpaper-rs`.

### Dòng lệnh

```text
wallpaper-rs                 chạy và mở cửa sổ
wallpaper-rs --tray          chạy, không mở cửa sổ
wallpaper-rs FILE            dùng ảnh hoặc video này
wallpaper-rs --quit          tắt
```

## Tự build

Cần [Rust](https://rustup.rs) bản MSVC và Visual Studio C++ Build Tools.

```powershell
git clone https://github.com/Penz7/wallpaper-rs
cd wallpaper-rs
cargo test
cargo build --release
```

Để `wallpaper-rs.exe` và `wallpaper-ui.exe` trong `target\release` ở cùng một thư mục.

Muốn tạo bộ cài, cài [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`winget install JRSoftware.InnoSetup`) rồi chạy:

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

## Cách hoạt động

| Tiến trình | Nhiệm vụ | Thời gian sống |
|---|---|---|
| `wallpaper-rs --tray` | Icon ở khay; quyết định lúc phát, lúc nghỉ | Luôn chạy |
| `wallpaper-rs --play` | Giải mã và vẽ video | Chỉ khi đang phát |
| `wallpaper-rs --prepare` | Tạo bản tối ưu, đặt ảnh nền | Vài giây |
| `wallpaper-ui` | Thư viện, theo dõi và cài đặt | Khi cửa sổ đang mở |

Kết thúc tiến trình là cách chắc chắn nhất để trả RAM, nên mọi phần nặng đều nằm trong tiến trình ngắn hạn. Video được Media Foundation giải mã trên GPU và vẽ bằng bộ xử lý video của Direct3D 11. Mỗi khung hình chỉ giải mã một lần, dù hiện trên bao nhiêu màn hình.

Cửa sổ video nằm giữa icon desktop và hình nền. Cách này dựa vào hành vi không được Microsoft công bố, nên một bản cập nhật Windows sau này có thể làm nó ngừng hoạt động.

## Giấy phép

[MIT](LICENSE) © 2026 DatC
