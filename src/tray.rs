//! The resident process: tray icon, and starting or stopping the player.

use std::cell::RefCell;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, CreateMutexW, GetCurrentProcess,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, GUID, HSTRING, Result, w};

use wallpaper_rs::config::{self, Kind, Settings};
use wallpaper_rs::icon;
use wallpaper_rs::ipc::{
    self, TRAY_CLASS, WM_LIBRARY_CLOSED, WM_RELOAD, WM_SETTINGS, WM_TOGGLE_PAUSE,
};
use wallpaper_rs::lang::{self, status, t};
use wallpaper_rs::layout::{self, Target};

use crate::{cover, desktop};

const WM_TRAY: u32 = WM_APP + 1;
const WM_CHECK: u32 = WM_APP + 2;
/// GUID_CONSOLE_DISPLAY_STATE
const DISPLAY_STATE: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);

enum Event {
    Check,
    Menu,
    Library,
    LibraryClosed,
    Settings(bool),
    TogglePause,
    Reload,
    Locked(bool),
    DisplayOff(bool),
    ScreenChanged,
    ShellRestarted,
}

thread_local! {
    // The window procedure only queues events: it can be re-entered while a menu is open.
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static SHELL_RESTARTED: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let event = match msg {
        WM_TIMER | WM_CHECK => Some(Event::Check),
        WM_TRAY if lp.0 as u32 == WM_RBUTTONUP => Some(Event::Menu),
        WM_TRAY if lp.0 as u32 == WM_LBUTTONUP => Some(Event::Library),
        WM_RELOAD => Some(Event::Reload),
        WM_SETTINGS => Some(Event::Settings(wp.0 != 0)),
        WM_TOGGLE_PAUSE => Some(Event::TogglePause),
        WM_LIBRARY_CLOSED => Some(Event::LibraryClosed),
        WM_WTSSESSION_CHANGE => match wp.0 as u32 {
            WTS_SESSION_LOCK => Some(Event::Locked(true)),
            WTS_SESSION_UNLOCK => Some(Event::Locked(false)),
            _ => None,
        },
        WM_POWERBROADCAST if wp.0 as u32 == PBT_POWERSETTINGCHANGE => {
            let s = unsafe { &*(lp.0 as *const POWERBROADCAST_SETTING) };
            (s.PowerSetting == DISPLAY_STATE).then_some(Event::DisplayOff(s.Data[0] == 0))
        }
        WM_DISPLAYCHANGE => Some(Event::ScreenChanged),
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            None
        }
        m if m == SHELL_RESTARTED.with(|v| *v) => Some(Event::ShellRestarted),
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    };
    if let Some(e) = event {
        EVENTS.with_borrow_mut(|q| q.push(e));
    }
    LRESULT(if msg == WM_POWERBROADCAST { 1 } else { 0 })
}

unsafe extern "system" fn window_event(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    ipc::post_tray(WM_CHECK, 0);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hold {
    Paused,
    Locked,
    DisplayOff,
    Battery,
    Fullscreen,
    Hidden,
}

impl Hold {
    fn status(self) -> &'static str {
        match self {
            Hold::Paused => status::PAUSED,
            Hold::Locked => status::LOCKED,
            Hold::DisplayOff => status::DISPLAY_OFF,
            Hold::Battery => status::BATTERY,
            Hold::Fullscreen => status::FULLSCREEN,
            Hold::Hidden => status::HIDDEN,
        }
    }

    /// These come and go quickly, so the player is first only frozen.
    fn brief(self) -> bool {
        matches!(self, Hold::Fullscreen | Hold::Hidden)
    }
}

fn on_battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0
}

fn copy_text(dst: &mut [u16], s: &str) {
    let end = dst.len() - 1;
    let mut n = 0;
    for (d, c) in dst[..end].iter_mut().zip(s.encode_utf16()) {
        *d = c;
        n += 1;
    }
    dst[n] = 0;
}

fn make_icon() -> Result<HICON> {
    const N: usize = 32;
    let mut px = icon::rgba(N);
    for p in px.as_chunks_mut::<4>().0 {
        p.swap(0, 2); // Windows wants BGRA
    }
    let mask = [0u8; N * N / 8];
    unsafe { CreateIcon(None, N as i32, N as i32, 1, 32, mask.as_ptr(), px.as_ptr()) }
}

struct App {
    hwnd: HWND,
    icon: HICON,
    tip: String,
    settings: Settings,
    targets: Vec<Target>,
    paused: bool,
    locked: bool,
    display_off: bool,
    player: Option<(Child, Instant)>,
    frozen_since: Option<Instant>,
    failures: u32,
    /// The chosen file is a picture, which Windows shows by itself.
    still: bool,
    preparer: Option<Child>,
    file: Option<String>,
}

impl App {
    fn icon_data(&self) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon,
            ..Default::default()
        };
        copy_text(&mut d.szTip, &self.tip);
        d
    }

    fn set_tip(&mut self, state: &str) {
        let tip = format!("Wallpaper RS: {}", status::text(state));
        if tip != self.tip {
            config::log(state);
            config::set_status(state);
            self.tip = tip;
            let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.icon_data()) };
        }
    }

    fn notify(&self, text: &str) {
        let mut d = self.icon_data();
        d.uFlags |= NIF_INFO;
        copy_text(&mut d.szInfoTitle, "Wallpaper RS");
        copy_text(&mut d.szInfo, text);
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
    }

    fn spawn(args: &[&str], low_priority: bool) -> Option<Child> {
        let mut c = Command::new(std::env::current_exe().ok()?);
        c.args(args);
        if low_priority {
            c.creation_flags(BELOW_NORMAL_PRIORITY_CLASS.0);
        }
        c.spawn()
            .inspect_err(|e| config::log(&format!("cannot start {args:?}: {e}")))
            .ok()
    }

    /// Ends the player process, which returns all of its memory.
    fn stop_player(&mut self) {
        self.frozen_since = None;
        let Some((mut child, _)) = self.player.take() else {
            return;
        };
        desktop::send_close();
        let deadline = Instant::now() + Duration::from_secs(1);
        while Instant::now() < deadline {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = child.kill();
        let _ = child.wait();
    }

    /// Chooses the file to play again, converting it first if needed.
    fn reload(&mut self) {
        self.stop_player();
        self.failures = 0;
        self.targets = layout::targets(&self.settings.monitor);
        self.file = None;
        if let Some(mut old) = self.preparer.take() {
            let _ = old.kill();
            let _ = old.wait();
        }
        let chosen = config::chosen();
        self.still = chosen.as_deref().and_then(config::kind) == Some(Kind::Image);
        if chosen.is_some() {
            self.preparer = Self::spawn(&["--prepare"], true);
        }
    }

    fn hold(&self) -> Option<Hold> {
        // Cheapest checks first.
        if self.paused {
            Some(Hold::Paused)
        } else if self.locked {
            Some(Hold::Locked)
        } else if self.display_off {
            Some(Hold::DisplayOff)
        } else if self.settings.pause_battery && on_battery() {
            Some(Hold::Battery)
        } else if self.settings.pause_fullscreen && cover::fullscreen_app() {
            Some(Hold::Fullscreen)
        } else if self.settings.pause_hidden
            && cover::desktop_hidden(self.targets.iter().map(|t| t.monitor.work))
        {
            Some(Hold::Hidden)
        } else {
            None
        }
    }

    fn check(&mut self) {
        if let Some(c) = &mut self.preparer {
            match c.try_wait() {
                Ok(Some(status)) => {
                    self.preparer = None;
                    // If conversion failed, the original may still play.
                    self.file = if status.success() && self.still {
                        None
                    } else if status.success() {
                        config::prepared()
                    } else {
                        config::chosen()
                            .filter(|v| !self.still && std::path::Path::new(v).is_file())
                    };
                    if self.file.is_none() && !(self.still && status.success()) {
                        self.still = false;
                        self.notify(t(
                            "Không mở được file này. Hãy chọn file khác.",
                            "This file cannot be opened. Please choose another one.",
                            "无法打开此文件，请选择其他文件。",
                        ));
                    }
                }
                _ => {
                    self.set_tip(if self.still {
                        status::CHANGING
                    } else {
                        status::CONVERTING
                    });
                    return;
                }
            }
        }
        if let Some((c, started)) = &mut self.player
            && let Ok(Some(status)) = c.try_wait()
        {
            config::log(&format!("player exited: {status}"));
            if started.elapsed() < Duration::from_secs(10) {
                self.failures += 1;
                if self.failures == 3 {
                    self.notify(t(
                        "Không phát được video này. Hãy chọn video khác.",
                        "This video cannot be played. Please choose another one.",
                        "无法播放此视频，请选择其他视频。",
                    ));
                }
            } else {
                self.failures = 0;
            }
            self.player = None;
            self.frozen_since = None;
        }
        let Some(file) = self.file.clone() else {
            self.set_tip(if self.still {
                status::STILL
            } else {
                status::EMPTY
            });
            return;
        };

        let hold = self.hold();
        match hold {
            None if self.failures >= 3 => {
                self.set_tip(status::FAILED);
                return;
            }
            None if self.player.is_none() => {
                self.player = Self::spawn(&["--play", &file], false).map(|c| (c, Instant::now()));
                if self.player.is_none() {
                    self.failures += 1;
                }
            }
            None => {
                if self.frozen_since.take().is_some() {
                    desktop::send_paused(false);
                }
            }
            Some(h) if self.player.is_some() => {
                let since = *self.frozen_since.get_or_insert_with(|| {
                    desktop::send_paused(true);
                    Instant::now()
                });
                if !h.brief()
                    || since.elapsed() >= Duration::from_secs(self.settings.release_secs as u64)
                {
                    self.stop_player();
                    config::log("player stopped, memory released");
                }
            }
            Some(_) => {}
        }
        self.set_tip(hold.map_or(status::PLAYING, Hold::status));
    }

    fn menu(&mut self) -> Result<()> {
        unsafe {
            let menu = CreatePopupMenu()?;
            let toggle = if self.paused {
                t("Tiếp tục", "Resume", "继续")
            } else {
                t("Tạm dừng", "Pause", "暂停")
            };
            AppendMenuW(menu, MF_STRING, 1, &HSTRING::from(toggle))?;
            AppendMenuW(
                menu,
                MF_STRING,
                2,
                &HSTRING::from(t(
                    "Mở Wallpaper RS",
                    "Open Wallpaper RS",
                    "打开 Wallpaper RS",
                )),
            )?;
            AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
            AppendMenuW(
                menu,
                MF_STRING,
                3,
                &HSTRING::from(t("Thoát", "Exit", "退出")),
            )?;
            let mut p = POINT::default();
            GetCursorPos(&mut p)?;
            // Without this the menu would not close when clicking elsewhere.
            let _ = SetForegroundWindow(self.hwnd);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN;
            let chosen = TrackPopupMenu(menu, flags, p.x, p.y, None, self.hwnd, None);
            let _ = DestroyMenu(menu);
            match chosen.0 {
                1 => {
                    self.paused = !self.paused;
                    self.failures = 0;
                }
                2 => open_library(),
                3 => DestroyWindow(self.hwnd)?,
                _ => {}
            }
            Ok(())
        }
    }

    fn handle(&mut self, e: Event) {
        match e {
            Event::Check => {}
            Event::Menu => {
                if let Err(e) = self.menu() {
                    config::log(&format!("menu failed: {e}"));
                }
            }
            Event::Library => open_library(),
            Event::LibraryClosed => {
                if config::first_time("tray-hint") {
                    self.notify(t(
                        "Hình nền vẫn chạy. Bấm vào icon này để mở lại cửa sổ.",
                        "Your wallpaper keeps running. Click this icon to open the window again.",
                        "壁纸仍在运行。点击此图标可重新打开窗口。",
                    ));
                }
            }
            Event::Settings(restart) => {
                self.settings = Settings::load();
                lang::set(&self.settings.language);
                if restart {
                    self.reload();
                }
            }
            Event::TogglePause => {
                self.paused = !self.paused;
                self.failures = 0;
            }
            Event::Reload => {
                self.paused = false;
                self.reload();
            }
            Event::Locked(v) => self.locked = v,
            Event::DisplayOff(v) => self.display_off = v,
            Event::ScreenChanged => self.reload(),
            Event::ShellRestarted => {
                let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &self.icon_data()) };
                self.stop_player();
                self.failures = 0;
            }
        }
    }
}

/// Shows the library window, which is a separate program next to this one.
fn open_library() {
    if ipc::show_library() {
        return;
    }
    let started = std::env::current_exe()
        .and_then(|e| Command::new(e.with_file_name("wallpaper-ui.exe")).spawn());
    if let Err(e) = started {
        config::log(&format!("cannot open the library: {e}"));
    }
}

/// Tells a running tray process to exit.
pub fn quit_running() {
    ipc::post_tray(WM_CLOSE, 0);
}

/// Children end with this process, even if it crashes.
fn tie_children() -> Result<()> {
    unsafe {
        let job = CreateJobObjectW(None, None)?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const info).cast(),
            size_of_val(&info) as u32,
        )?;
        // The handle stays open on purpose until the process ends.
        AssignProcessToJobObject(job, GetCurrentProcess())
    }
}

/// `library`: also show the library window.
pub fn run(library: bool) -> Result<()> {
    unsafe {
        let _mutex = CreateMutexW(None, false, w!("Local\\WallpaperRsTray"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if library {
                open_library();
                return Ok(());
            }
            // Already running: let it pick up the new file.
            ipc::post_tray(WM_RELOAD, 0);
            return Ok(());
        }
        config::reset_log();
        if let Err(e) = tie_children() {
            config::log(&format!("no job object: {e}"));
        }

        let instance = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: TRAY_CLASS,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        // Hidden but top-level, so it receives broadcasts such as TaskbarCreated.
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            TRAY_CLASS,
            w!("Wallpaper RS"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION)?;
        RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            &DISPLAY_STATE,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        )?;
        let hook = |first, last| {
            SetWinEventHook(
                first,
                last,
                None,
                Some(window_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND);
        hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND);
        SetTimer(Some(hwnd), 1, 1000, None);

        let settings = Settings::load();
        lang::set(&settings.language);
        let mut app = App {
            hwnd,
            icon: make_icon()?,
            tip: "Wallpaper RS".into(),
            settings,
            targets: Vec::new(),
            paused: false,
            locked: false,
            display_off: false,
            player: None,
            frozen_since: None,
            failures: 0,
            still: false,
            preparer: None,
            file: None,
        };
        let _ = Shell_NotifyIconW(NIM_ADD, &app.icon_data());
        app.reload();
        if library || config::chosen().is_none() {
            open_library();
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
            let events = EVENTS.take();
            if !events.is_empty() {
                for e in events {
                    app.handle(e);
                }
                app.check();
            }
        }
        app.stop_player();
        let _ = Shell_NotifyIconW(NIM_DELETE, &app.icon_data());
        config::log("quit");
        Ok(())
    }
}
