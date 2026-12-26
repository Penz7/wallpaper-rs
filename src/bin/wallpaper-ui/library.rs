//! The page with all pictures and videos.

use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::Sender;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Rect, RichText, Sense, Ui, Vec2, pos2, vec2,
};
use wallpaper_rs::config::{self, Kind};
use wallpaper_rs::lang::t;

use crate::theme::{
    self, CARD, LINE, MUTED, RAISED, TEXT, accent, bold, icon, icons, picture, regular,
};

const GAP: f32 = 10.0;

pub enum Thumb {
    Loading,
    Missing,
    Ready(egui::TextureHandle),
}

pub enum Action {
    Pick,
    Apply(String),
    Reveal(String),
    Remove(String),
}

pub struct Page {
    pub items: Vec<String>,
    pub current: Option<String>,
    pub thumbs: HashMap<String, Thumb>,
    pub picking: bool,
    filter: Option<Kind>,
    wanted: Sender<String>,
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// One line of text, shortened with "..." if needed.
fn line(
    ui: &Ui,
    text: String,
    font: egui::FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

impl Page {
    pub fn new(wanted: Sender<String>) -> Self {
        let mut p = Self {
            items: Vec::new(),
            current: None,
            thumbs: HashMap::new(),
            picking: false,
            filter: None,
            wanted,
        };
        p.sync();
        p
    }

    /// Picks up changes made by the tray program.
    pub fn sync(&mut self) {
        self.current = config::chosen();
        self.items = config::library();
        if let Some(c) = &self.current {
            let before = self.items.len();
            config::merge(&mut self.items, std::slice::from_ref(c));
            if self.items.len() != before {
                config::set_library(&self.items);
            }
        }
    }

    fn thumb(&mut self, path: &str) -> &Thumb {
        if !self.thumbs.contains_key(path) {
            let _ = self.wanted.send(path.to_owned());
        }
        self.thumbs.entry(path.to_owned()).or_insert(Thumb::Loading)
    }

    /// The wallpaper in use, larger than the rest.
    fn hero(&mut self, ui: &mut Ui, status: &str) {
        let Some(path) = self.current.clone() else {
            return;
        };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 92.0), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(rect, 10.0, CARD);
        let image = Rect::from_min_size(rect.min, vec2(164.0, rect.height()));
        let left = CornerRadius {
            nw: 10,
            sw: 10,
            ne: 0,
            se: 0,
        };
        p.rect_filled(image, left, RAISED);
        if let Thumb::Ready(t) = self.thumb(&path) {
            picture(&p, t, image, left, Color32::WHITE);
        }
        p.rect_stroke(
            rect,
            10.0,
            egui::Stroke::new(1.0, LINE),
            egui::StrokeKind::Inside,
        );
        let x = image.right() + 16.0;
        let width = rect.right() - x - 20.0;
        p.text(
            pos2(x, rect.top() + 19.0),
            Align2::LEFT_CENTER,
            t("ĐANG DÙNG", "IN USE", "正在使用"),
            bold(10.0),
            accent(),
        );
        let name = line(ui, file_name(&path), bold(16.0), TEXT, width);
        p.galley(pos2(x, rect.top() + 27.0), name, TEXT);
        let kind = if config::kind(&path) == Some(Kind::Video) {
            t("Video", "Video", "视频")
        } else {
            t("Ảnh", "Picture", "图片")
        };
        let info = line(
            ui,
            format!("{kind}  ·  {status}"),
            regular(12.5),
            MUTED,
            width,
        );
        p.galley(pos2(x, rect.top() + 50.0), info, MUTED);
        let place = line(ui, path, regular(11.0), MUTED, width);
        p.galley(pos2(x, rect.top() + 68.0), place, MUTED);
    }

    fn card(&mut self, ui: &mut Ui, path: &str, size: Vec2) -> Option<Action> {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        if ui.is_rect_visible(rect) {
            let hover = ui.ctx().animate_bool(response.id, response.hovered());
            let p = ui.painter().clone();
            let image = Rect::from_min_size(rect.min, vec2(size.x, size.y - 30.0));
            let top = CornerRadius {
                nw: 8,
                ne: 8,
                sw: 0,
                se: 0,
            };
            p.rect_filled(rect, 8.0, CARD.lerp_to_gamma(RAISED, hover));
            match self.thumb(path) {
                Thumb::Ready(t) => {
                    let tint = Color32::WHITE.lerp_to_gamma(Color32::from_gray(150), hover);
                    picture(&p, t, image, top, tint);
                }
                state => {
                    p.rect_filled(image, top, RAISED);
                    if matches!(state, Thumb::Missing) {
                        let c = image.center();
                        p.text(
                            c,
                            Align2::CENTER_CENTER,
                            t("Không có ảnh xem trước", "No preview", "没有预览"),
                            regular(12.5),
                            MUTED,
                        );
                    }
                }
            }
            let selected = self.current.as_deref() == Some(path);
            if hover > 0.0 && !selected {
                let white = Color32::WHITE.gamma_multiply(hover);
                p.circle_filled(image.center(), 17.0, theme::fill().gamma_multiply(hover));
                p.text(
                    image.center(),
                    Align2::CENTER_CENTER,
                    icon::PLAY,
                    icons(13.0),
                    white,
                );
            }
            if selected {
                let c = image.right_top() + vec2(-14.0, 14.0);
                p.circle_filled(c, 9.0, theme::fill());
                p.text(
                    c,
                    Align2::CENTER_CENTER,
                    icon::CHECK,
                    icons(10.0),
                    Color32::WHITE,
                );
            }
            let y = (image.bottom() + rect.bottom()) / 2.0;
            let video = config::kind(path) == Some(Kind::Video);
            let glyph = if video { icon::VIDEO } else { icon::PICTURE };
            p.text(
                pos2(rect.left() + 16.0, y),
                Align2::CENTER_CENTER,
                glyph,
                icons(12.0),
                MUTED,
            );
            let name = line(ui, file_name(path), regular(12.5), TEXT, size.x - 38.0);
            p.galley(
                pos2(rect.left() + 29.0, y - name.size().y / 2.0),
                name,
                TEXT,
            );
            let (width, color) = if selected {
                (2.5, accent())
            } else {
                (1.0, LINE)
            };
            theme::outline(&p, rect, 8.0, width, color);
        }

        let mut action = None;
        response.context_menu(|ui| {
            for (text, a) in [
                (
                    t("Dùng làm hình nền", "Use as wallpaper", "设为壁纸"),
                    Action::Apply as fn(String) -> Action,
                ),
                (
                    t(
                        "Mở thư mục chứa file",
                        "Open file location",
                        "打开文件所在位置",
                    ),
                    Action::Reveal,
                ),
                (
                    t(
                        "Gỡ khỏi thư viện (không xóa file)",
                        "Remove from library (keeps the file)",
                        "从库中移除（不删除文件）",
                    ),
                    Action::Remove,
                ),
            ] {
                if ui.button(text).clicked() {
                    action = Some(a(path.to_owned()));
                    ui.close();
                }
            }
        });
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            action = Some(Action::Apply(path.to_owned()));
        }
        action
    }

    pub fn show(&mut self, ui: &mut Ui, status: &str) -> Option<Action> {
        let mut action = None;
        ui.horizontal(|ui| {
            theme::title(
                ui,
                t("Thư viện", "Library", "壁纸库"),
                t(
                    "Bấm để đổi, chuột phải để xem thêm",
                    "Click to apply, right-click for more",
                    "点击应用，右键查看更多",
                ),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let add = |ui: &mut Ui| {
                    theme::button(ui, icon::ADD, t("Thêm", "Add", "添加"), true).clicked()
                };
                if ui.add_enabled_ui(!self.picking, add).inner {
                    action = Some(Action::Pick);
                }
            });
        });
        ui.add_space(4.0);
        self.hero(ui, status);
        ui.add_space(4.0);
        let options = [
            (None, t("Tất cả", "All", "全部")),
            (Some(Kind::Video), t("Video", "Video", "视频")),
            (Some(Kind::Image), t("Ảnh", "Picture", "图片")),
        ];
        ui.horizontal(|ui| {
            if let Some(f) = theme::choice(ui, self.filter, &options) {
                self.filter = f;
            }
        });

        let items: Vec<String> = self
            .items
            .iter()
            .filter(|i| self.filter.is_none() || config::kind(i) == self.filter)
            .cloned()
            .collect();
        if items.is_empty() {
            ui.add_space(50.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(icon::LIBRARY).font(icons(42.0)).color(LINE));
                ui.add_space(6.0);
                ui.label(
                    RichText::new(t(
                        "Chưa có hình nào ở đây",
                        "Nothing here yet",
                        "这里还没有内容",
                    ))
                    .font(bold(16.0))
                    .color(TEXT),
                );
                ui.label(
                    RichText::new(t(
                        "Bấm nút thêm ở trên, hoặc kéo thả file vào cửa sổ",
                        "Use the Add button above, or drop files into this window",
                        "点击上方的“添加”按钮，或将文件拖入窗口",
                    ))
                    .color(MUTED),
                );
            });
            return action;
        }
        // Cards grow to fill the row evenly.
        let room = ui.available_width() - 4.0;
        let columns = (((room + GAP) / (160.0 + GAP)) as usize).max(1);
        let width = (room - GAP * (columns - 1) as f32) / columns as f32;
        let size = vec2(width, width * 9.0 / 16.0 + 30.0);
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        for row in items.chunks(columns) {
            ui.horizontal(|ui| {
                for path in row {
                    if let Some(a) = self.card(ui, path, size) {
                        action = Some(a);
                    }
                }
            });
        }
        action
    }
}
