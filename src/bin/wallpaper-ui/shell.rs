//! Windows shell services: file dialog, thumbnails, and starting with Windows.

use std::path::{Path, PathBuf};
use std::process::Command;

use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, ReleaseDC,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, IPersistFile,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, FOS_ALLOWMULTISELECT, FileOpenDialog, IFileOpenDialog,
    IShellItemImageFactory, IShellLinkW, KF_FLAG_DEFAULT, SHCreateItemFromParsingName,
    SHGetKnownFolderPath, SIGDN_FILESYSPATH, SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

use wallpaper_rs::config::{IMAGE_EXT, VIDEO_EXT};
use wallpaper_rs::ipc::LIBRARY_TITLE;
use wallpaper_rs::lang::t;

/// Each thread that uses the shell must call this once.
pub fn init_thread() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
}

/// Lets the user pick files; empty if cancelled.
pub fn pick_files() -> Result<Vec<String>> {
    let list = |e: &[&str]| {
        e.iter()
            .map(|x| format!("*.{x}"))
            .collect::<Vec<_>>()
            .join(";")
    };
    let (videos, images) = (list(VIDEO_EXT), list(IMAGE_EXT));
    let all = HSTRING::from(format!("{images};{videos}"));
    let (videos, images) = (HSTRING::from(videos), HSTRING::from(images));
    let names = [
        t("Ảnh và video", "Pictures and videos", "图片和视频"),
        t("Ảnh", "Pictures", "图片"),
        t("Video", "Videos", "视频"),
    ]
    .map(HSTRING::from);
    let filter = |name: &HSTRING, spec: &HSTRING| COMDLG_FILTERSPEC {
        pszName: PCWSTR(name.as_ptr()),
        pszSpec: PCWSTR(spec.as_ptr()),
    };
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetTitle(&HSTRING::from(t(
            "Thêm ảnh hoặc video",
            "Add pictures or videos",
            "添加图片或视频",
        )))?;
        d.SetFileTypes(&[
            filter(&names[0], &all),
            filter(&names[1], &images),
            filter(&names[2], &videos),
        ])?;
        d.SetOptions(d.GetOptions()? | FOS_ALLOWMULTISELECT)?;
        if d.Show(FindWindowW(None, LIBRARY_TITLE).ok()).is_err() {
            return Ok(Vec::new());
        }
        let items = d.GetResults()?;
        let mut out = Vec::new();
        for i in 0..items.GetCount()? {
            let name = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            if let Ok(s) = name.to_string() {
                out.push(s);
            }
            CoTaskMemFree(Some(name.0 as *const _));
        }
        Ok(out)
    }
}

/// The same thumbnail Explorer shows, as RGBA pixels.
pub fn thumbnail(path: &str) -> Result<([usize; 2], Vec<u8>)> {
    unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let bmp = item.GetImage(
            SIZE { cx: 480, cy: 270 },
            SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK,
        )?;
        let mut info = BITMAP::default();
        GetObjectW(
            bmp.into(),
            size_of::<BITMAP>() as i32,
            Some((&raw mut info).cast()),
        );
        let (w, h) = (info.bmWidth, info.bmHeight);
        let mut px = vec![0u8; (w * h * 4) as usize];
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top row first
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = GetDC(None);
        let rows = GetDIBits(
            dc,
            bmp,
            0,
            h as u32,
            Some(px.as_mut_ptr().cast()),
            &mut bi,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        let _ = DeleteObject(bmp.into());
        if rows != h {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        for p in px.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255;
        }
        Ok(([w as usize, h as usize], px))
    }
}

pub fn show_in_explorer(path: &str) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn();
}

/// The tray program, installed next to this one.
pub fn tray_exe() -> PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .with_file_name("wallpaper-rs.exe")
}

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_NAME: PCWSTR = w!("WallpaperRS");

pub fn starts_with_windows() -> bool {
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_NAME,
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
        .is_ok()
    }
}

pub fn set_starts_with_windows(on: bool, exe: &Path) -> Result<()> {
    unsafe {
        if !on {
            return RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_NAME).ok();
        }
        let v = HSTRING::from(format!("\"{}\" --tray", exe.display()));
        // The size includes the terminating null.
        let bytes = (v.len() as u32 + 1) * 2;
        let data = Some(v.as_ptr().cast());
        RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_NAME, REG_SZ.0, data, bytes).ok()
    }
}

#[derive(Clone, Copy)]
pub enum Place {
    Desktop,
    StartMenu,
}

fn shortcut(place: Place) -> Option<PathBuf> {
    let id = match place {
        Place::Desktop => &FOLDERID_Desktop,
        Place::StartMenu => &FOLDERID_Programs,
    };
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let dir = p.to_string();
        CoTaskMemFree(Some(p.0 as *const _));
        Some(PathBuf::from(dir.ok()?).join("Wallpaper RS.lnk"))
    }
}

pub fn has_shortcut(place: Place) -> bool {
    shortcut(place).is_some_and(|p| p.is_file())
}

pub fn set_shortcut(place: Place, on: bool) -> std::result::Result<(), String> {
    let file = shortcut(place).ok_or(t(
        "không tìm thấy thư mục",
        "folder not found",
        "找不到文件夹",
    ))?;
    if !on {
        return std::fs::remove_file(file).map_err(|e| e.to_string());
    }
    let exe = tray_exe();
    let make = || -> Result<()> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(exe.as_os_str()))?;
            if let Some(dir) = exe.parent() {
                link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
            }
            link.SetDescription(&HSTRING::from(t(
                "Hình nền động",
                "Live wallpaper",
                "动态壁纸",
            )))?;
            link.cast::<IPersistFile>()?
                .Save(&HSTRING::from(file.as_os_str()), true)
        }
    };
    make().map_err(|e| e.to_string())
}
