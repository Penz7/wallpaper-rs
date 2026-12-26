//! Texts in the languages the app speaks.

use std::sync::atomic::{AtomicU8, Ordering};

use windows::Win32::Globalization::GetUserDefaultUILanguage;

/// Saved names and what each language calls itself.
pub const LANGUAGES: [(&str, &str); 3] =
    [("vi", "Tiếng Việt"), ("en", "English"), ("zh", "简体中文")];

/// Index into `LANGUAGES`.
static CURRENT: AtomicU8 = AtomicU8::new(1);

/// The language for a saved name; anything else follows Windows.
fn index(choice: &str, windows: u16) -> u8 {
    if let Some(i) = LANGUAGES.iter().position(|l| l.0 == choice) {
        return i as u8;
    }
    // The low ten bits are the language, the rest its region.
    match windows & 0x3ff {
        0x2a => 0,
        0x04 => 2,
        _ => 1,
    }
}

pub fn set(choice: &str) {
    let windows = unsafe { GetUserDefaultUILanguage() };
    CURRENT.store(index(choice, windows), Ordering::Relaxed);
}

/// Picks the text for the current language.
pub fn t<'a>(vi: &'a str, en: &'a str, zh: &'a str) -> &'a str {
    [vi, en, zh][CURRENT.load(Ordering::Relaxed) as usize]
}

/// What the tray program is doing. These names are stored in `status.txt`.
pub mod status {
    pub const PLAYING: &str = "playing";
    pub const PAUSED: &str = "paused";
    pub const STILL: &str = "still";
    pub const LOCKED: &str = "locked";
    pub const DISPLAY_OFF: &str = "display-off";
    pub const BATTERY: &str = "battery";
    pub const FULLSCREEN: &str = "fullscreen";
    pub const HIDDEN: &str = "hidden";
    pub const CHANGING: &str = "changing";
    pub const CONVERTING: &str = "converting";
    pub const EMPTY: &str = "empty";
    pub const FAILED: &str = "failed";
    pub const OFF: &str = "off";

    /// The status in the current language.
    pub fn text(status: &str) -> &str {
        use super::t;
        match status {
            PLAYING => t("Đang phát", "Playing", "正在播放"),
            PAUSED => t("Đã tạm dừng", "Paused", "已暂停"),
            STILL => t("Đang hiện ảnh", "Showing a picture", "正在显示图片"),
            LOCKED => t(
                "Nghỉ: máy đang khóa",
                "Resting: PC is locked",
                "休息中：电脑已锁定",
            ),
            DISPLAY_OFF => t(
                "Nghỉ: màn hình tắt",
                "Resting: display is off",
                "休息中：显示器已关闭",
            ),
            BATTERY => t(
                "Nghỉ: đang dùng pin",
                "Resting: on battery",
                "休息中：正在使用电池",
            ),
            FULLSCREEN => t(
                "Nghỉ: có app toàn màn hình",
                "Resting: full-screen app",
                "休息中：有全屏应用",
            ),
            HIDDEN => t(
                "Nghỉ: desktop bị che",
                "Resting: desktop is covered",
                "休息中：桌面被遮住",
            ),
            CHANGING => t("Đang đổi ảnh...", "Changing picture...", "正在更换图片..."),
            CONVERTING => t(
                "Đang tối ưu video cho màn hình...",
                "Optimizing the video for your screen...",
                "正在为屏幕优化视频...",
            ),
            EMPTY => t("Chưa chọn hình nền", "No wallpaper chosen", "尚未选择壁纸"),
            FAILED => t(
                "Không phát được video",
                "Cannot play the video",
                "无法播放视频",
            ),
            OFF => t("Đang tắt", "Off", "已关闭"),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_wins_over_windows() {
        assert_eq!(index("vi", 0x0409), 0);
        assert_eq!(index("zh", 0x042a), 2);
    }

    #[test]
    fn follows_windows() {
        assert_eq!(index("", 0x042a), 0);
        assert_eq!(index("", 0x0409), 1);
        assert_eq!(index("", 0x0804), 2);
        assert_eq!(index("??", 0x040c), 1);
    }
}
