//! The app window: library, live measurements and settings.
//! A separate program, so closing it returns all of its memory.
#![windows_subsystem = "windows"]

mod library;
mod monitor;
mod settings;
mod shell;
mod sysmon;
mod theme;

use std::collections::VecDeque;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Margin, Rect, RichText, Sense, Ui, pos2, vec2,
};
use library::{Action, Thumb};
use theme::{BAD, BG, GOOD, MUTED, RAISED, SIDE, TEXT, accent, bold, icon, icons, regular};
use wallpaper_rs::config;
use wallpaper_rs::ipc::{self, LIBRARY_TITLE, WM_LIBRARY_CLOSED, WM_TOGGLE_PAUSE};
use wallpaper_rs::lang::{self, status, t};

enum Message {
    Added(Vec<String>),
    Thumbnail(String, Option<([usize; 2], Vec<u8>)>),
    Problem(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Library,
    Monitor,
    Settings,
}

struct App {
    tab: Tab,
    library: library::Page,
    settings: settings::Page,
    history: VecDeque<sysmon::Sample>,
    samples: Receiver<sysmon::Sample>,
    results: Receiver<Message>,
    sender: Sender<Message>,
    logo: egui::TextureHandle,
    problem: Option<String>,
    running: bool,
    status: String,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        shell::init_thread();
        let ctx = cc.egui_ctx.clone();
        theme::install(&ctx);
        let settings = config::Settings::load();
        lang::set(&settings.language);
        theme::set_accent(&ctx, &settings.accent);
        let logo =
            egui::ColorImage::from_rgba_unmultiplied([96, 96], &wallpaper_rs::icon::rgba(96));
        let logo = ctx.load_texture("logo", logo, egui::TextureOptions::LINEAR);

        let (sender, results) = channel();
        let (wanted, requests) = channel::<String>();
        let (out, repaint) = (sender.clone(), ctx.clone());
        std::thread::spawn(move || {
            shell::init_thread();
            for path in requests {
                let t = shell::thumbnail(&path).ok();
                if out.send(Message::Thumbnail(path, t)).is_err() {
                    break;
                }
                repaint.request_repaint();
            }
        });
        let (measured, samples) = channel();
        std::thread::spawn(move || sysmon::run(measured, || ctx.request_repaint()));

        let tab = match std::env::args().nth(1).as_deref() {
            Some("--monitor") => Tab::Monitor,
            Some("--settings") => Tab::Settings,
            _ => Tab::Library,
        };
        Self {
            tab,
            library: library::Page::new(wanted),
            settings: settings::Page::new(),
            history: VecDeque::new(),
            samples,
            results,
            sender,
            logo,
            problem: None,
            running: false,
            status: String::new(),
        }
    }

    fn add(&mut self, files: Vec<String>) {
        let (good, bad): (Vec<_>, Vec<_>) =
            files.into_iter().partition(|f| config::kind(f).is_some());
        config::add_to_library(&good);
        self.problem = (!bad.is_empty()).then(|| {
            t(
                "Không hỗ trợ {} file. Chỉ nhận ảnh JPG, PNG, BMP và video MP4, MOV, WMV, MKV.",
                "{} file(s) not supported. Use JPG, PNG, BMP pictures or MP4, MOV, WMV, MKV videos.",
                "{} 个文件不受支持。仅支持 JPG、PNG、BMP 图片和 MP4、MOV、WMV、MKV 视频。",
            )
            .replace("{}", &bad.len().to_string())
        });
        self.library.sync();
    }

    fn pick(&mut self, ctx: &egui::Context) {
        self.library.picking = true;
        let (out, ctx) = (self.sender.clone(), ctx.clone());
        // The dialog runs its own message loop, so it needs its own thread.
        std::thread::spawn(move || {
            shell::init_thread();
            let files = shell::pick_files().unwrap_or_else(|e| {
                let _ = out.send(Message::Problem(format!(
                    "{}: {e}",
                    t(
                        "Không mở được hộp chọn file",
                        "Cannot open the file picker",
                        "无法打开文件选择窗口"
                    )
                )));
                Vec::new()
            });
            let _ = out.send(Message::Added(files));
            ctx.request_repaint();
        });
    }

    fn start_tray(&mut self, arg: &str) -> bool {
        match Command::new(shell::tray_exe()).arg(arg).spawn() {
            Ok(_) => {
                self.problem = None;
                true
            }
            Err(e) => {
                self.problem = Some(format!(
                    "{} wallpaper-rs.exe: {e}",
                    t("Không chạy được", "Cannot start", "无法启动")
                ));
                false
            }
        }
    }

    fn act(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Pick => self.pick(ctx),
            Action::Apply(p) if !Path::new(&p).is_file() => {
                self.problem = Some(
                    t(
                        "File này không còn tồn tại.",
                        "This file no longer exists.",
                        "此文件已不存在。",
                    )
                    .into(),
                );
            }
            // Starts the tray program, or passes the file to the running one.
            Action::Apply(p) => {
                if self.start_tray(&p) {
                    self.library.current = Some(p);
                }
            }
            Action::Reveal(p) => shell::show_in_explorer(&p),
            Action::Remove(p) if self.library.current.as_ref() == Some(&p) => {
                self.problem = Some(
                    t(
                        "Hình này đang được dùng. Hãy đổi sang hình khác trước.",
                        "This one is in use. Switch to another wallpaper first.",
                        "此壁纸正在使用，请先更换其他壁纸。",
                    )
                    .into(),
                );
            }
            Action::Remove(p) => {
                self.library.items.retain(|i| *i != p);
                config::set_library(&self.library.items);
                self.library.thumbs.remove(&p);
            }
        }
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(s) = self.samples.try_recv() {
            self.history.push_back(s);
            if self.history.len() > monitor::HISTORY {
                self.history.pop_front();
            }
        }
        while let Ok(m) = self.results.try_recv() {
            match m {
                Message::Added(files) => {
                    self.library.picking = false;
                    if !files.is_empty() {
                        self.add(files);
                    }
                }
                Message::Thumbnail(path, Some((size, px))) => {
                    let image = egui::ColorImage::from_rgba_unmultiplied(size, &px);
                    let t = ctx.load_texture(&path, image, egui::TextureOptions::LINEAR);
                    self.library.thumbs.insert(path, Thumb::Ready(t));
                }
                Message::Thumbnail(path, None) => {
                    self.library.thumbs.insert(path, Thumb::Missing);
                }
                Message::Problem(p) => self.problem = Some(p),
            }
        }
        let dropped: Vec<String> = ctx.input(|i| {
            let files = i.raw.dropped_files.iter();
            files
                .map(|f| f.path().to_string_lossy().into_owned())
                .collect()
        });
        if !dropped.is_empty() {
            self.add(dropped);
        }
        self.library.sync();
        self.running = ipc::tray().is_some();
        self.status = config::status()
            .filter(|_| self.running)
            .unwrap_or_else(|| status::OFF.into());
    }

    fn tab_button(&mut self, ui: &mut Ui, tab: Tab, glyph: &str, name: &str) {
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
        let on = self.tab == tab;
        let hover = ui.ctx().animate_bool(r.id, r.hovered() || on);
        let p = ui.painter();
        p.rect_filled(rect, 7.0, RAISED.gamma_multiply(hover));
        if on {
            let bar =
                Rect::from_center_size(pos2(rect.left() + 2.0, rect.center().y), vec2(3.0, 14.0));
            p.rect_filled(bar, 2.0, accent());
        }
        let ink = if on { TEXT } else { MUTED };
        let y = rect.center().y;
        p.text(
            pos2(rect.left() + 19.0, y),
            Align2::CENTER_CENTER,
            glyph,
            icons(14.0),
            ink,
        );
        let font = if on { bold(13.0) } else { regular(13.0) };
        p.text(
            pos2(rect.left() + 36.0, y),
            Align2::LEFT_CENTER,
            name,
            font,
            ink,
        );
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
            self.tab = tab;
            if tab == Tab::Settings {
                self.settings.refresh();
            }
        }
    }

    fn side(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
            theme::picture(ui.painter(), &self.logo, rect, 0.into(), Color32::WHITE);
            ui.label(RichText::new("Wallpaper RS").font(bold(14.5)).color(TEXT));
        });
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.y = 3.0;
        self.tab_button(
            ui,
            Tab::Library,
            icon::LIBRARY,
            t("Thư viện", "Library", "壁纸库"),
        );
        self.tab_button(
            ui,
            Tab::Monitor,
            icon::ACTIVITY,
            t("Theo dõi", "Monitor", "监控"),
        );
        self.tab_button(
            ui,
            Tab::Settings,
            icon::SETTINGS,
            t("Cài đặt", "Settings", "设置"),
        );

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            egui::Frame::new()
                .fill(theme::CARD)
                .corner_radius(9)
                .inner_margin(Margin::same(10))
                .show(ui, |ui| self.status_card(ui));
        });
    }

    fn status_card(&mut self, ui: &mut Ui) {
        // Built from the bottom up.
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 7.0;
        if !self.running {
            if theme::button(
                ui,
                icon::PLAY,
                t("Bật hình nền", "Turn on", "开启壁纸"),
                true,
            )
            .clicked()
            {
                self.start_tray("--tray");
            }
        } else if self.status == status::PAUSED {
            if theme::button(ui, icon::PLAY, t("Tiếp tục", "Resume", "继续"), true).clicked()
            {
                ipc::post_tray(WM_TOGGLE_PAUSE, 0);
            }
        } else if self.status != status::STILL
            && theme::button(ui, icon::PAUSE, t("Tạm dừng", "Pause", "暂停"), false).clicked()
        {
            ipc::post_tray(WM_TOGGLE_PAUSE, 0);
        }
        let color = match self.status.as_str() {
            status::PLAYING | status::STILL => GOOD,
            status::FAILED => BAD,
            _ => MUTED,
        };
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, color);
                let text = RichText::new(status::text(&self.status))
                    .size(12.0)
                    .color(TEXT);
                ui.add(egui::Label::new(text).truncate());
            },
        );
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.receive(&ctx);

        let side = egui::Frame::new()
            .fill(SIDE)
            .inner_margin(Margin::symmetric(10, 12));
        egui::Panel::left("side")
            .exact_size(164.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(side)
            .show(ui, |ui| self.side(ui));

        let page = egui::Frame::new().fill(BG).inner_margin(Margin {
            left: 16,
            right: 6,
            top: 12,
            bottom: 0,
        });
        egui::CentralPanel::default().frame(page).show(ui, |ui| {
            if let Some(p) = self.problem.clone() {
                egui::Frame::new()
                    .fill(BAD.gamma_multiply(0.16))
                    .corner_radius(9)
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(p).color(TEXT));
                            if ui.button(t("Đóng", "Close", "关闭")).clicked() {
                                self.problem = None;
                            }
                        });
                    });
            }
            let current = self.status.clone();
            let status = status::text(&current);
            egui::ScrollArea::vertical()
                .id_salt(self.tab as u8)
                .auto_shrink(false)
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(Margin {
                            right: 10,
                            bottom: 14,
                            ..Margin::ZERO
                        })
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 7.0;
                            match self.tab {
                                Tab::Library => {
                                    if let Some(a) = self.library.show(ui, status) {
                                        self.act(a, &ctx);
                                    }
                                }
                                Tab::Monitor => monitor::show(ui, &self.history, status),
                                Tab::Settings => {
                                    if let Some(p) = self.settings.show(ui) {
                                        self.problem = Some(p);
                                    }
                                }
                            }
                        });
                });
        });
        // Keeps the status current even if measuring fails.
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}

fn main() {
    if ipc::show_library() {
        return;
    }
    let title = unsafe { LIBRARY_TITLE.to_string() }.unwrap_or_default();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                rgba: wallpaper_rs::icon::rgba(64),
                width: 64,
                height: 64,
            })
            .with_inner_size([760.0, 520.0])
            .with_min_inner_size([680.0, 400.0]),
        centered: true,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(&title, options, Box::new(|cc| Ok(Box::new(App::new(cc))))) {
        config::log(&format!("app window failed: {e}"));
        std::process::exit(1);
    }
    ipc::post_tray(WM_LIBRARY_CLOSED, 0);
}
