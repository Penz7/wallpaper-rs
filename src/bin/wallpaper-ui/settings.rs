//! The settings page. Every change is saved and applied at once.

use eframe::egui::{self, RichText, Ui};
use wallpaper_rs::config::{self, Fit, MONITOR_ALL, MONITOR_SPAN, Settings};
use wallpaper_rs::ipc::{self, WM_SETTINGS};
use wallpaper_rs::lang::{self, LANGUAGES, t};
use wallpaper_rs::monitors::{self, Monitor};
use windows::Win32::UI::WindowsAndMessaging::WM_CLOSE;

use crate::shell::{self, Place};
use crate::theme::{self, MUTED, button, card, choice, divider, row, section, switch};

pub struct Page {
    pub settings: Settings,
    monitors: Vec<Monitor>,
    autostart: bool,
    desktop: bool,
    start_menu: bool,
    cache: (usize, u64),
}

/// Converted videos other than the one in use: how many, and their size.
fn unused_copies() -> Vec<(std::path::PathBuf, u64)> {
    let used = config::prepared().map(std::path::PathBuf::from);
    let files = std::fs::read_dir(config::cache_dir());
    files
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| Some(f.path()) != used && f.path().extension().is_some_and(|e| e == "mp4"))
        // An unfinished conversion ends in .part.mp4.
        .filter(|f| !f.file_name().to_string_lossy().contains(".part."))
        .filter_map(|f| Some((f.path(), f.metadata().ok()?.len())))
        .collect()
}

fn measure_cache() -> (usize, u64) {
    let files = unused_copies();
    (files.len(), files.iter().map(|f| f.1).sum())
}

impl Page {
    pub fn new() -> Self {
        let mut p = Self {
            settings: Settings::load(),
            monitors: Vec::new(),
            autostart: false,
            desktop: false,
            start_menu: false,
            cache: (0, 0),
        };
        p.refresh();
        p
    }

    /// Called whenever the page is opened.
    pub fn refresh(&mut self) {
        self.monitors = monitors::list();
        self.autostart = shell::starts_with_windows();
        self.desktop = shell::has_shortcut(Place::Desktop);
        self.start_menu = shell::has_shortcut(Place::StartMenu);
        self.cache = measure_cache();
    }

    /// Returns a problem to show, if any.
    pub fn show(&mut self, ui: &mut Ui) -> Option<String> {
        let before = self.settings.clone();
        let mut problem = None;
        let s = &mut self.settings;
        theme::title(
            ui,
            t("Cài đặt", "Settings", "设置"),
            t(
                "Thay đổi được lưu và áp dụng ngay",
                "Changes are saved and applied right away",
                "更改会立即保存并生效",
            ),
        );

        section(
            ui,
            t(
                "Tự nghỉ để nhường máy",
                "Rest to free up your PC",
                "自动休息，释放性能",
            ),
        );
        card(ui, |ui| {
            let help = t(
                "Dừng video khi chơi game hoặc xem phim toàn màn hình",
                "Stop the video during full-screen games and movies",
                "玩全屏游戏或看全屏影片时停止视频",
            );
            if row(
                ui,
                t(
                    "Khi có app toàn màn hình",
                    "When an app is full screen",
                    "有全屏应用时",
                ),
                help,
                |ui| switch(ui, s.pause_fullscreen),
            ) {
                s.pause_fullscreen ^= true;
            }
            divider(ui);
            let help = t(
                "Dừng video khi các cửa sổ che kín hình nền",
                "Stop the video when windows cover the wallpaper",
                "窗口完全遮住壁纸时停止视频",
            );
            if row(
                ui,
                t(
                    "Khi desktop bị che",
                    "When the desktop is covered",
                    "桌面被遮住时",
                ),
                help,
                |ui| switch(ui, s.pause_hidden),
            ) {
                s.pause_hidden ^= true;
            }
            divider(ui);
            let help = t(
                "Tiết kiệm pin cho laptop",
                "Saves battery on laptops",
                "为笔记本电脑省电",
            );
            if row(
                ui,
                t("Khi dùng pin", "When on battery", "使用电池时"),
                help,
                |ui| switch(ui, s.pause_battery),
            ) {
                s.pause_battery ^= true;
            }
            divider(ui);
            let help = t(
                "Sớm thì nhẹ máy, muộn thì hiện lại nhanh hơn",
                "Sooner is lighter, later comes back faster",
                "越早越省内存，越晚恢复越快",
            );
            let options = [
                (0, t("Ngay", "At once", "立即")),
                (5, t("5 giây", "5 s", "5 秒")),
                (30, t("30 giây", "30 s", "30 秒")),
            ];
            if let Some(v) = row(
                ui,
                t(
                    "Trả RAM sau khi nghỉ",
                    "Free RAM after resting for",
                    "休息后释放内存",
                ),
                help,
                |ui| choice(ui, s.release_secs, &options),
            ) {
                s.release_secs = v;
            }
        });

        section(ui, t("Hiển thị", "Display", "显示"));
        card(ui, |ui| {
            let mut options = vec![
                (
                    MONITOR_ALL.to_owned(),
                    t(
                        "Cả hai, cùng một hình",
                        "Both, same picture",
                        "两个屏幕，相同画面",
                    )
                    .to_owned(),
                ),
                (
                    MONITOR_SPAN.to_owned(),
                    t(
                        "Trải dài qua các màn hình",
                        "Span across monitors",
                        "跨屏幕延展",
                    )
                    .to_owned(),
                ),
            ];
            if self.monitors.len() > 2 {
                options[0].1 = t(
                    "Tất cả, cùng một hình",
                    "All, same picture",
                    "所有屏幕，相同画面",
                )
                .to_owned();
            } else if self.monitors.len() < 2 {
                options.clear();
            }
            options.push((
                String::new(),
                t("Chỉ màn hình chính", "Main monitor only", "仅主屏幕").to_owned(),
            ));
            for (i, m) in self.monitors.iter().enumerate().filter(|(_, m)| !m.primary) {
                options.push((
                    m.name.clone(),
                    t("Chỉ màn hình {}", "Monitor {} only", "仅屏幕 {}")
                        .replace("{}", &(i + 1).to_string()),
                ));
            }
            let shown = options.iter().find(|o| o.0 == s.monitor);
            let shown = shown.map_or(
                t("Chỉ màn hình chính", "Main monitor only", "仅主屏幕"),
                |o| o.1.as_str(),
            );
            row(
                ui,
                t("Màn hình", "Monitors", "屏幕"),
                t(
                    "Nơi hiện hình nền",
                    "Where the wallpaper is shown",
                    "壁纸显示的位置",
                ),
                |ui| {
                    egui::ComboBox::from_id_salt("monitor")
                        .selected_text(shown)
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            for (value, name) in &options {
                                ui.selectable_value(&mut s.monitor, value.clone(), name);
                            }
                        });
                },
            );
            divider(ui);
            let options = [
                (Fit::Fill, t("Lấp đầy", "Fill", "填充")),
                (Fit::Whole, t("Vừa khít", "Fit", "适应")),
                (Fit::Stretch, t("Kéo giãn", "Stretch", "拉伸")),
            ];
            let help = t(
                "Khi hình khác tỉ lệ với màn hình",
                "When the shape differs from the screen",
                "画面与屏幕比例不同时",
            );
            if let Some(v) = row(
                ui,
                t("Cách đặt hình", "Placement", "放置方式"),
                help,
                |ui| choice(ui, s.fit, &options),
            ) {
                s.fit = v;
            }
        });

        section(ui, t("Hiệu năng video", "Video performance", "视频性能"));
        card(ui, |ui| {
            let options = [
                (0, t("Theo video", "As video", "跟随视频")),
                (60, "60"),
                (30, "30"),
                (15, "15"),
            ];
            let help = t(
                "Thấp hơn thì nhẹ GPU hơn nhưng kém mượt",
                "Lower is easier on the GPU but less smooth",
                "越低 GPU 占用越少，但不够流畅",
            );
            if let Some(v) = row(
                ui,
                t("Giới hạn FPS", "FPS limit", "帧率上限"),
                help,
                |ui| choice(ui, s.fps, &options),
            ) {
                s.fps = v;
            }
            divider(ui);
            let options = [
                (false, t("Tiết kiệm điện", "Power saving", "省电")),
                (true, t("Card rời", "Dedicated", "独立显卡")),
            ];
            let help = t(
                "Tiết kiệm điện để dành card rời cho game",
                "Power saving leaves the dedicated GPU to games",
                "省电模式可将独立显卡留给游戏",
            );
            if let Some(v) = row(
                ui,
                t("GPU phát video", "GPU for video", "播放视频的 GPU"),
                help,
                |ui| choice(ui, s.fast_gpu, &options),
            ) {
                s.fast_gpu = v;
            }
            divider(ui);
            let help = t(
                "Tạo bản vừa với màn hình để giảm RAM. File gốc giữ nguyên",
                "Makes a screen-sized copy to save RAM. Keeps the original",
                "生成适合屏幕的副本以节省内存，保留原文件",
            );
            if row(
                ui,
                t(
                    "Tối ưu video quá lớn",
                    "Optimize oversized videos",
                    "优化过大的视频",
                ),
                help,
                |ui| switch(ui, s.shrink),
            ) {
                s.shrink ^= true;
            }
            divider(ui);
            let (count, bytes) = self.cache;
            let help = if count == 0 {
                t(
                    "Không có bản nào đang thừa",
                    "No unused copies",
                    "没有多余的副本",
                )
                .to_owned()
            } else {
                t(
                    "{n} bản không dùng, chiếm {mb} MB",
                    "{n} unused, taking {mb} MB",
                    "{n} 个未使用，占用 {mb} MB",
                )
                .replace("{n}", &count.to_string())
                .replace("{mb}", &format!("{:.0}", bytes as f64 / 1048576.0))
            };
            let clear = row(
                ui,
                t("Bản video đã tối ưu", "Optimized copies", "已优化的副本"),
                &help,
                |ui| {
                    ui.add_enabled_ui(count > 0, |ui| {
                        button(ui, "", t("Dọn dẹp", "Clean up", "清理"), false).clicked()
                    })
                    .inner
                },
            );
            if clear {
                for (f, _) in unused_copies() {
                    if let Err(e) = std::fs::remove_file(&f) {
                        problem = Some(format!(
                            "{} {}: {e}",
                            t("Không xóa được", "Cannot delete", "无法删除"),
                            f.display()
                        ));
                    }
                }
                self.cache = measure_cache();
            }
        });

        section(ui, t("Giao diện", "Appearance", "外观"));
        card(ui, |ui| {
            let windows = t("Theo Windows", "Same as Windows", "跟随 Windows");
            let shown = LANGUAGES.iter().find(|l| l.0 == s.language);
            let help = t(
                "Ngôn ngữ của ứng dụng",
                "Language of this app",
                "本应用的语言",
            );
            row(ui, t("Ngôn ngữ", "Language", "语言"), help, |ui| {
                egui::ComboBox::from_id_salt("language")
                    .selected_text(shown.map_or(windows, |l| l.1))
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.language, String::new(), windows);
                        for (id, name) in LANGUAGES {
                            ui.selectable_value(&mut s.language, id.to_owned(), name);
                        }
                    });
            });
            divider(ui);
            row(
                ui,
                t("Màu chủ đạo", "Main colour", "主题颜色"),
                t(
                    "Màu của nút, biểu đồ và viền chọn",
                    "For buttons, charts and selection",
                    "用于按钮、图表和选中边框",
                ),
                |ui| {
                    // The row lays out from the right.
                    for a in theme::ACCENTS.iter().rev() {
                        if theme::swatch(ui, a, s.accent == a.id) {
                            s.accent = a.id.to_owned();
                        }
                    }
                },
            );
        });

        section(
            ui,
            t(
                "Khởi động và lối tắt",
                "Startup and shortcuts",
                "启动和快捷方式",
            ),
        );
        card(ui, |ui| {
            let help = t(
                "Tự bật hình nền khi đăng nhập, không hiện cửa sổ",
                "Starts the wallpaper at sign-in, without this window",
                "登录时自动启动壁纸，不显示窗口",
            );
            if row(
                ui,
                t(
                    "Khởi động cùng Windows",
                    "Start with Windows",
                    "开机自动启动",
                ),
                help,
                |ui| switch(ui, self.autostart),
            ) {
                match shell::set_starts_with_windows(!self.autostart, &shell::tray_exe()) {
                    Ok(()) => self.autostart ^= true,
                    Err(e) => {
                        problem = Some(format!(
                            "{}: {e}",
                            t("Không lưu được", "Cannot save", "无法保存")
                        ))
                    }
                }
            }
            for (name, help, place, on) in [
                (
                    t("Lối tắt ngoài desktop", "Desktop shortcut", "桌面快捷方式"),
                    t(
                        "Mở lại cửa sổ này bằng icon trên desktop",
                        "Open this window from the desktop",
                        "从桌面图标打开本窗口",
                    ),
                    Place::Desktop,
                    &mut self.desktop,
                ),
                (
                    t(
                        "Lối tắt trong Start Menu",
                        "Start menu shortcut",
                        "开始菜单快捷方式",
                    ),
                    t(
                        "Tìm \"Wallpaper RS\" trong Start để mở",
                        "Search for \"Wallpaper RS\" in Start",
                        "在“开始”中搜索 Wallpaper RS 即可打开",
                    ),
                    Place::StartMenu,
                    &mut self.start_menu,
                ),
            ] {
                divider(ui);
                if row(ui, name, help, |ui| switch(ui, *on)) {
                    match shell::set_shortcut(place, !*on) {
                        Ok(()) => *on = !*on,
                        Err(e) => {
                            problem = Some(format!(
                                "{}: {e}",
                                t(
                                    "Không đổi được lối tắt",
                                    "Cannot change the shortcut",
                                    "无法更改快捷方式"
                                )
                            ))
                        }
                    }
                }
            }
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if button(
                ui,
                "",
                t("Khôi phục mặc định", "Restore defaults", "恢复默认设置"),
                false,
            )
            .clicked()
            {
                // The language stays, so the page remains readable.
                self.settings = Settings {
                    language: std::mem::take(&mut self.settings.language),
                    ..Settings::default()
                };
            }
            if button(
                ui,
                "",
                t(
                    "Thoát hẳn Wallpaper RS",
                    "Exit Wallpaper RS",
                    "完全退出 Wallpaper RS",
                ),
                false,
            )
            .clicked()
            {
                ipc::post_tray(WM_CLOSE, 0);
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        ui.label(
            RichText::new(t(
                "Thoát hẳn sẽ tắt hình nền động. Đóng cửa sổ thì hình nền vẫn chạy.",
                "Exiting turns the live wallpaper off. Closing this window keeps it running.",
                "完全退出会关闭动态壁纸；仅关闭窗口时壁纸会继续运行。",
            ))
            .color(MUTED),
        );

        if self.settings != before {
            theme::set_accent(ui.ctx(), &self.settings.accent);
            lang::set(&self.settings.language);
            self.settings.save();
            let (a, b) = (&self.settings, &before);
            let restart = (a.fps, a.fast_gpu, a.fit, a.shrink, &a.monitor)
                != (b.fps, b.fast_gpu, b.fit, b.shrink, &b.monitor);
            ipc::post_tray(WM_SETTINGS, restart as usize);
        }
        problem
    }
}
