//! Colours, fonts and the small set of widgets every page uses.

use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Rect, Response, RichText,
    Sense, Stroke, StrokeKind, Ui, epaint::RectShape, pos2, vec2,
};
use wallpaper_rs::lang::t;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY,
};

pub const BG: Color32 = Color32::from_rgb(18, 20, 23);
pub const SIDE: Color32 = Color32::from_rgb(23, 25, 29);
pub const CARD: Color32 = Color32::from_rgb(27, 30, 34);
pub const RAISED: Color32 = Color32::from_rgb(40, 44, 50);
pub const LINE: Color32 = Color32::from_rgb(44, 48, 54);
pub const TEXT: Color32 = Color32::from_rgb(234, 237, 240);
pub const MUTED: Color32 = Color32::from_rgb(155, 162, 170);
pub const GOOD: Color32 = Color32::from_rgb(62, 190, 120);
pub const BAD: Color32 = Color32::from_rgb(240, 110, 100);

/// A main colour: its saved name, one shade for marks on dark surfaces, and a
/// darker one that keeps white text readable.
pub struct Accent {
    pub id: &'static str,
    /// In the order `lang::t` expects.
    name: [&'static str; 3],
    mark: Color32,
    fill: Color32,
}

const fn accent_of(
    id: &'static str,
    name: [&'static str; 3],
    mark: [u8; 3],
    fill: [u8; 3],
) -> Accent {
    Accent {
        id,
        name,
        mark: Color32::from_rgb(mark[0], mark[1], mark[2]),
        fill: Color32::from_rgb(fill[0], fill[1], fill[2]),
    }
}

pub const ACCENTS: [Accent; 5] = [
    accent_of(
        "teal",
        ["Xanh ngọc", "Teal", "青绿"],
        [26, 163, 148],
        [15, 118, 110],
    ),
    accent_of(
        "violet",
        ["Tím", "Violet", "紫色"],
        [144, 133, 233],
        [109, 79, 209],
    ),
    accent_of(
        "pink",
        ["Hồng", "Pink", "粉色"],
        [213, 81, 129],
        [190, 47, 102],
    ),
    accent_of(
        "orange",
        ["Cam", "Orange", "橙色"],
        [217, 89, 38],
        [184, 70, 15],
    ),
    accent_of(
        "blue",
        ["Xanh dương", "Blue", "蓝色"],
        [57, 135, 229],
        [37, 99, 205],
    ),
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn accent() -> Color32 {
    ACCENTS[CURRENT.load(Ordering::Relaxed)].mark
}

pub fn fill() -> Color32 {
    ACCENTS[CURRENT.load(Ordering::Relaxed)].fill
}

/// Switches the main colour; unknown names use the first one.
pub fn set_accent(ctx: &egui::Context, id: &str) {
    let i = ACCENTS.iter().position(|a| a.id == id).unwrap_or(0);
    CURRENT.store(i, Ordering::Relaxed);
    ctx.all_styles_mut(|s| s.visuals.selection.bg_fill = fill());
}

/// Glyphs of the Windows icon font.
pub mod icon {
    pub const LIBRARY: &str = "\u{E8B9}";
    pub const ACTIVITY: &str = "\u{E9D9}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const ADD: &str = "\u{E710}";
    pub const PLAY: &str = "\u{E768}";
    pub const PAUSE: &str = "\u{E769}";
    pub const VIDEO: &str = "\u{E714}";
    pub const PICTURE: &str = "\u{EB9F}";
    pub const CHECK: &str = "\u{E73E}";
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn icons(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

/// A file as memory that Windows reads on demand. Fonts can be 20 MB, of which
/// only a little is used. Never unmapped: fonts last as long as the program.
fn map_file(path: &str) -> Option<&'static [u8]> {
    let file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len() as usize;
    unsafe {
        let handle = HANDLE(file.as_raw_handle());
        let mapping = CreateFileMappingW(handle, None, PAGE_READONLY, 0, 0, None).ok()?;
        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        let _ = CloseHandle(mapping); // The view keeps it alive.
        (!view.Value.is_null()).then(|| std::slice::from_raw_parts(view.Value as *const u8, len))
    }
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::empty();
    // All of these ship with Windows. Segoe covers Vietnamese, YaHei Chinese.
    let mut load = |family: FontFamily, files: &[&str]| {
        let mut names = Vec::new();
        for f in files {
            if let Some(data) = map_file(&format!(r"C:\Windows\Fonts\{f}")) {
                let font = egui::FontData::from_static(data);
                fonts.font_data.insert((*f).to_owned(), font.into());
                names.push((*f).to_owned());
            }
        }
        fonts.families.insert(family, names);
    };
    load(FontFamily::Proportional, &["segoeui.ttf", "msyh.ttc"]);
    load(FontFamily::Monospace, &["segoeui.ttf", "msyh.ttc"]);
    load(
        FontFamily::Name("bold".into()),
        &["seguisb.ttf", "segoeui.ttf", "msyhbd.ttc", "msyh.ttc"],
    );
    load(
        FontFamily::Name("icons".into()),
        &["SegoeIcons.ttf", "segmdl2.ttf", "segoeui.ttf"],
    );
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        for (style, size) in [
            (egui::TextStyle::Body, 13.0),
            (egui::TextStyle::Button, 13.0),
            (egui::TextStyle::Small, 11.0),
        ] {
            s.text_styles.insert(style, regular(size));
        }
        s.interaction.selectable_labels = false;
        s.spacing.button_padding = vec2(10.0, 4.0);
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = RAISED;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.extreme_bg_color = BG;
        v.selection.bg_fill = fill();
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        let w = &mut v.widgets;
        for (state, fill) in [
            (&mut w.noninteractive, CARD),
            (&mut w.inactive, RAISED),
            (&mut w.hovered, Color32::from_rgb(47, 52, 67)),
            (&mut w.active, Color32::from_rgb(56, 62, 79)),
            (&mut w.open, RAISED),
        ] {
            state.corner_radius = CornerRadius::same(7);
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::NONE;
            state.expansion = 0.0;
            state.fg_stroke = Stroke::new(1.0, TEXT);
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    });
}

pub fn title(ui: &mut Ui, text: &str, sub: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(RichText::new(text).font(bold(18.0)).color(TEXT));
        ui.label(RichText::new(sub).size(12.0).color(MUTED));
    });
}

pub fn section(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).font(bold(13.0)).color(TEXT));
}

/// A rounded surface as wide as the page.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(9)
        .inner_margin(egui::Margin::symmetric(14, 3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A button with an optional icon. `main` marks the most important one on a page.
pub fn button(ui: &mut Ui, glyph: &str, text: &str, main: bool) -> Response {
    let ink = Color32::WHITE;
    let t = ui
        .painter()
        .layout_no_wrap(text.to_owned(), bold(13.0), ink);
    let lead = if glyph.is_empty() { 0.0 } else { 19.0 };
    let (rect, r) = ui.allocate_exact_size(vec2(t.size().x + lead + 24.0, 28.0), Sense::click());
    let hover = ui.ctx().animate_bool(r.id, r.hovered() && ui.is_enabled());
    let base = if main { fill() } else { RAISED };
    let fill = base.lerp_to_gamma(Color32::WHITE, hover * 0.10);
    let p = ui.painter();
    p.rect_filled(rect, 7.0, fill);
    if !glyph.is_empty() {
        let at = pos2(rect.left() + 19.0, rect.center().y);
        p.text(at, Align2::CENTER_CENTER, glyph, icons(12.0), ink);
    }
    let at = pos2(
        rect.left() + 12.0 + lead,
        rect.center().y - t.size().y / 2.0,
    );
    p.galley(at, t, ink);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn switch(ui: &mut Ui, on: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(34.0, 19.0), Sense::click());
    let t = ui.ctx().animate_bool(r.id, on);
    let track = Color32::from_rgb(62, 68, 86).lerp_to_gamma(fill(), t);
    let p = ui.painter();
    p.rect_filled(rect, 9.5, track);
    let x = egui::lerp(rect.left() + 9.5..=rect.right() - 9.5, t);
    p.circle_filled(pos2(x, rect.center().y), 6.5, Color32::WHITE);
    r.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A round sample of a main colour.
pub fn swatch(ui: &mut Ui, a: &Accent, on: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let p = ui.painter();
    p.circle_filled(rect.center(), 8.0, a.mark);
    if on || r.hovered() {
        let ink = if on { TEXT } else { MUTED };
        p.circle_stroke(rect.center(), 10.5, Stroke::new(1.5, ink));
    }
    r.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(t(a.name[0], a.name[1], a.name[2]))
        .clicked()
}

/// One choice out of a few, all visible. Returns the newly picked value.
pub fn choice<T: Copy + PartialEq>(ui: &mut Ui, current: T, options: &[(T, &str)]) -> Option<T> {
    let mut picked = None;
    // Laid out right to left inside a settings row.
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, t)| {
            ui.painter()
                .layout_no_wrap((*t).to_owned(), regular(12.0), TEXT)
                .size()
                .x
                + 18.0
        })
        .collect();
    let (rect, _) =
        ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 4.0, 26.0), Sense::hover());
    ui.painter().rect_filled(rect, 7.0, BG);
    let mut x = rect.left() + 2.0;
    for (i, ((value, text), w)) in options.iter().zip(widths).enumerate() {
        let part = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(w, 22.0));
        x += w;
        let r = ui.interact(part, ui.scope_id().with((options[0].1, i)), Sense::click());
        let on = *value == current;
        if on {
            ui.painter().rect_filled(part, 5.0, fill());
        }
        let ink = if on || r.hovered() {
            Color32::WHITE
        } else {
            MUTED
        };
        ui.painter().text(
            part.center(),
            Align2::CENTER_CENTER,
            *text,
            regular(12.0),
            ink,
        );
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
            picked = Some(*value);
        }
    }
    picked
}

/// A settings line: name and explanation on the left, the control on the right.
pub fn row<R>(ui: &mut Ui, name: &str, help: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let height = 41.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    let mut y = rect.center().y;
    if !help.is_empty() {
        p.text(
            pos2(rect.left(), y + 8.0),
            Align2::LEFT_CENTER,
            help,
            regular(11.5),
            MUTED,
        );
        y -= 7.5;
    }
    p.text(
        pos2(rect.left(), y),
        Align2::LEFT_CENTER,
        name,
        regular(13.0),
        TEXT,
    );
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(layout), add)
        .inner
}

pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, LINE);
}

/// Draws a picture cropped to fill `rect`.
pub fn picture(
    p: &egui::Painter,
    t: &egui::TextureHandle,
    rect: Rect,
    radius: CornerRadius,
    tint: Color32,
) {
    let uv = cover_uv(t.resolution_vec2(), rect.size());
    p.add(RectShape::filled(rect, radius, tint).with_texture(t.id(), uv));
}

fn cover_uv(size: egui::Vec2, card: egui::Vec2) -> Rect {
    let scale = (card.x / size.x).max(card.y / size.y);
    let shown = vec2(card.x / (size.x * scale), card.y / (size.y * scale));
    Rect::from_center_size(pos2(0.5, 0.5), shown)
}

pub fn outline(p: &egui::Painter, rect: Rect, radius: f32, width: f32, color: Color32) {
    p.rect_stroke(rect, radius, Stroke::new(width, color), StrokeKind::Outside);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_uv_crops_the_longer_side() {
        let card = vec2(240.0, 135.0);
        let r = cover_uv(vec2(1920.0, 1080.0), card);
        assert!((r.width() - 1.0).abs() < 1e-4 && (r.height() - 1.0).abs() < 1e-4);
        let r = cover_uv(vec2(100.0, 400.0), card);
        assert!((r.width() - 1.0).abs() < 1e-4 && r.height() < 0.15);
    }
}
