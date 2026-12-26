//! Small text files in `%LOCALAPPDATA%\wallpaper-rs`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Creates (if needed) and returns the data folder.
pub fn dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    let d = base.join("wallpaper-rs");
    let _ = fs::create_dir_all(&d);
    d
}

fn read(name: &str) -> Option<String> {
    let s = fs::read_to_string(dir().join(name)).ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Video,
    Image,
}

pub const VIDEO_EXT: &[&str] = &["mp4", "m4v", "mov", "wmv", "mkv"];
pub const IMAGE_EXT: &[&str] = &["jpg", "jpeg", "jfif", "png", "bmp"];

/// What a file is, judged by its extension; `None` if unsupported.
pub fn kind(path: &str) -> Option<Kind> {
    let ext = Path::new(path).extension()?.to_str()?.to_lowercase();
    if VIDEO_EXT.contains(&ext.as_str()) {
        Some(Kind::Video)
    } else if IMAGE_EXT.contains(&ext.as_str()) {
        Some(Kind::Image)
    } else {
        None
    }
}

/// How a picture or video is placed on a screen of another shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    /// Fills the screen, cutting off what sticks out.
    Fill,
    /// Shows everything, with black bars.
    Whole,
    Stretch,
}

/// The same picture on every monitor.
pub const MONITOR_ALL: &str = "all";
/// One picture across all monitors.
pub const MONITOR_SPAN: &str = "span";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Settings {
    pub pause_fullscreen: bool,
    pub pause_hidden: bool,
    pub pause_battery: bool,
    /// Seconds a hidden player keeps its memory.
    pub release_secs: u32,
    /// Highest frame rate shown; 0 keeps the video's own.
    pub fps: u32,
    /// Use the most powerful GPU instead of the most economical one.
    pub fast_gpu: bool,
    pub fit: Fit,
    /// Make screen-sized copies of larger videos.
    pub shrink: bool,
    /// `MONITOR_ALL`, `MONITOR_SPAN`, a device name, or empty for the primary monitor.
    pub monitor: String,
    /// Name of the window's main colour.
    pub accent: String,
    /// One of `lang::LANGUAGES`, or empty to follow Windows.
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pause_fullscreen: true,
            pause_hidden: true,
            pause_battery: true,
            release_secs: 5,
            fps: 0,
            fast_gpu: false,
            fit: Fit::Fill,
            shrink: true,
            monitor: MONITOR_ALL.to_owned(),
            accent: "teal".to_owned(),
            language: String::new(),
        }
    }
}

impl Settings {
    /// Unknown or damaged lines keep their default.
    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let flag = |old: bool| v.parse().unwrap_or(old);
            match k {
                "pause_fullscreen" => s.pause_fullscreen = flag(s.pause_fullscreen),
                "pause_hidden" => s.pause_hidden = flag(s.pause_hidden),
                "pause_battery" => s.pause_battery = flag(s.pause_battery),
                "release_secs" => s.release_secs = v.parse().unwrap_or(s.release_secs),
                "fps" => s.fps = v.parse().unwrap_or(s.fps),
                "fast_gpu" => s.fast_gpu = flag(s.fast_gpu),
                "fit" => {
                    s.fit = match v {
                        "whole" => Fit::Whole,
                        "stretch" => Fit::Stretch,
                        _ => Fit::Fill,
                    }
                }
                "shrink" => s.shrink = flag(s.shrink),
                "monitor" => s.monitor = v.to_owned(),
                "accent" => s.accent = v.to_owned(),
                "language" => s.language = v.to_owned(),
                _ => {}
            }
        }
        s
    }

    fn to_text(&self) -> String {
        let fit = match self.fit {
            Fit::Fill => "fill",
            Fit::Whole => "whole",
            Fit::Stretch => "stretch",
        };
        format!(
            "pause_fullscreen={}\npause_hidden={}\npause_battery={}\nrelease_secs={}\nfps={}\nfast_gpu={}\nfit={fit}\nshrink={}\nmonitor={}\naccent={}\nlanguage={}\n",
            self.pause_fullscreen,
            self.pause_hidden,
            self.pause_battery,
            self.release_secs,
            self.fps,
            self.fast_gpu,
            self.shrink,
            self.monitor,
            self.accent,
            self.language
        )
    }

    pub fn load() -> Self {
        Self::parse(&read("settings.txt").unwrap_or_default())
    }

    pub fn save(&self) {
        if let Err(e) = fs::write(dir().join("settings.txt"), self.to_text()) {
            log(&format!("cannot save settings.txt: {e}"));
        }
    }
}

pub fn cache_dir() -> PathBuf {
    dir().join("cache")
}

/// True only the first time it is called on this computer.
pub fn first_time(what: &str) -> bool {
    let f = dir().join(format!("{what}.done"));
    !f.exists() && fs::write(f, "").is_ok()
}

/// Files shown in the library window, one path per line.
pub fn library() -> Vec<String> {
    read("library.txt").map_or_else(Vec::new, |s| s.lines().map(str::to_owned).collect())
}

pub fn set_library(items: &[String]) {
    if let Err(e) = fs::write(dir().join("library.txt"), items.join("\n")) {
        log(&format!("cannot save library.txt: {e}"));
    }
}

/// Appends files not listed yet. Windows paths ignore case.
pub fn merge(items: &mut Vec<String>, new: &[String]) {
    for n in new {
        if !items.iter().any(|i| i.to_lowercase() == n.to_lowercase()) {
            items.push(n.clone());
        }
    }
}

pub fn add_to_library(new: &[String]) {
    let mut items = library();
    merge(&mut items, new);
    set_library(&items);
}

/// What the tray program is doing, for the library window.
pub fn status() -> Option<String> {
    read("status.txt")
}

pub fn set_status(s: &str) {
    let _ = fs::write(dir().join("status.txt"), s);
}

/// The video or picture the user chose.
pub fn chosen() -> Option<String> {
    read("chosen.txt").or_else(|| read("video.txt"))
}

pub fn set_chosen(path: &str) {
    if let Err(e) = fs::write(dir().join("chosen.txt"), path) {
        log(&format!("cannot save chosen.txt: {e}"));
    }
}

/// The file to actually play: the chosen video or its screen-sized copy.
pub fn prepared() -> Option<String> {
    read("prepared.txt")
}

pub fn set_prepared(path: &str) -> std::io::Result<()> {
    fs::write(dir().join("prepared.txt"), path)
}

/// Starts a fresh log, so it never grows across runs.
pub fn reset_log() {
    let _ = fs::write(dir().join("log.txt"), "");
}

pub fn log(line: &str) {
    if let Ok(mut f) = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(dir().join("log.txt"))
    {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        let _ = writeln!(f, "{t:.1} {line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_ignores_case_and_rejects_others() {
        assert_eq!(kind(r"C:\a\Clip.MP4"), Some(Kind::Video));
        assert_eq!(kind(r"C:\a\ảnh nền.Png"), Some(Kind::Image));
        assert_eq!(kind(r"C:\a\notes.txt"), None);
        assert_eq!(kind(r"C:\a\noext"), None);
    }

    #[test]
    fn settings_survive_saving_and_bad_lines() {
        let s = Settings {
            pause_battery: false,
            release_secs: 30,
            fps: 30,
            fast_gpu: true,
            fit: Fit::Whole,
            shrink: false,
            monitor: r"\\.\DISPLAY1".into(),
            ..Default::default()
        };
        assert_eq!(Settings::parse(&s.to_text()), s);
        assert_eq!(
            Settings::parse("fps=abc\nnonsense\nshrink=maybe"),
            Settings::default()
        );
    }

    #[test]
    fn merge_skips_duplicates() {
        let mut v = vec![r"C:\A.mp4".to_owned()];
        merge(
            &mut v,
            &[r"c:\a.MP4".into(), r"C:\b.png".into(), r"C:\B.png".into()],
        );
        assert_eq!(v, [r"C:\A.mp4", r"C:\b.png"]);
    }
}
