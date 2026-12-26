//! The page with live CPU, memory and GPU use.

use std::collections::VecDeque;

use eframe::egui::{
    self, Align2, Mesh, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, pos2, vec2,
};

use wallpaper_rs::lang::t;

use crate::sysmon::{Part, Sample, Usage};
use crate::theme::{self, CARD, LINE, MUTED, TEXT, accent, bold, regular};

/// Seconds of history.
pub const HISTORY: usize = 60;

struct Chart<'a> {
    name: &'a str,
    note: String,
    /// Top of the scale.
    max: f32,
    show: fn(f32) -> String,
}

fn percent(v: f32) -> String {
    if v < 10.0 {
        format!("{v:.1}%")
    } else {
        format!("{v:.0}%")
    }
}

/// The next round number, so the scale does not jump around.
fn round_up(v: f32, steps: &[f32]) -> f32 {
    steps.iter().copied().find(|s| v <= *s).unwrap_or(v * 1.1)
}

fn chart(ui: &mut Ui, size: egui::Vec2, c: &Chart, data: &[f32]) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 9.0, CARD);
    p.rect_stroke(rect, 12.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let inner = rect.shrink2(vec2(12.0, 9.0));
    p.text(
        inner.left_top(),
        Align2::LEFT_TOP,
        c.name,
        regular(12.0),
        MUTED,
    );
    p.text(
        inner.right_top(),
        Align2::RIGHT_TOP,
        &c.note,
        regular(11.0),
        MUTED,
    );
    let value = data.last().map_or("--".to_owned(), |v| (c.show)(*v));
    p.text(
        inner.left_top() + vec2(0.0, 14.0),
        Align2::LEFT_TOP,
        value,
        bold(18.0),
        TEXT,
    );

    let plot = Rect::from_min_max(pos2(inner.left(), inner.top() + 44.0), inner.max);
    for f in [0.0, 0.5, 1.0] {
        let y = egui::lerp(plot.bottom()..=plot.top(), f);
        p.hline(plot.x_range(), y, Stroke::new(1.0, LINE));
    }
    let top = (c.show)(c.max);
    p.text(
        plot.right_top() - vec2(0.0, 2.0),
        Align2::RIGHT_BOTTOM,
        top,
        regular(10.0),
        MUTED,
    );
    if data.len() < 2 {
        return;
    }
    let step = plot.width() / (HISTORY - 1) as f32;
    let points: Vec<Pos2> = data
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = plot.right() - (data.len() - 1 - i) as f32 * step;
            pos2(
                x,
                egui::lerp(plot.bottom()..=plot.top(), (v / c.max).clamp(0.0, 1.0)),
            )
        })
        .collect();
    let mut wash = Mesh::default();
    let tint = accent().gamma_multiply(0.14);
    for q in &points {
        wash.colored_vertex(*q, tint);
        wash.colored_vertex(pos2(q.x, plot.bottom()), tint);
    }
    for i in 0..points.len() as u32 - 1 {
        wash.add_triangle(2 * i, 2 * i + 1, 2 * i + 2);
        wash.add_triangle(2 * i + 1, 2 * i + 2, 2 * i + 3);
    }
    p.add(wash);
    p.add(Shape::line(points.clone(), Stroke::new(2.0, accent())));

    if let Some(mouse) = response.hover_pos() {
        let nearest = points
            .iter()
            .enumerate()
            .min_by(|a, b| (a.1.x - mouse.x).abs().total_cmp(&(b.1.x - mouse.x).abs()));
        if let Some((i, q)) = nearest {
            p.vline(q.x, plot.y_range(), Stroke::new(1.0, MUTED));
            p.circle(*q, 4.5, accent(), Stroke::new(2.0, CARD));
            let ago = data.len() - 1 - i;
            let when = if ago == 0 {
                t("bây giờ", "now", "现在").to_owned()
            } else {
                t("{} giây trước", "{} s ago", "{} 秒前").replace("{}", &ago.to_string())
            };
            let text = format!("{}  ·  {when}", (c.show)(data[i]));
            response.on_hover_text_at_pointer(text);
        }
    }
}

fn charts(ui: &mut Ui, list: &[(Chart, Vec<f32>)]) {
    let gap = 10.0;
    let columns = if ui.available_width() < 460.0 { 1 } else { 3 };
    let width = (ui.available_width() - gap * (columns - 1) as f32) / columns as f32;
    ui.spacing_mut().item_spacing = vec2(gap, gap);
    for line in list.chunks(columns) {
        ui.horizontal(|ui| {
            for (c, data) in line {
                chart(ui, vec2(width, 112.0), c, data);
            }
        });
    }
}

fn table(ui: &mut Ui, s: &Sample) {
    let describe = |p: Part| match p {
        Part::Tray => t(
            "Chạy nền ở khay hệ thống",
            "Background app in the tray",
            "托盘后台程序",
        ),
        Part::Player => t("Phát video", "Video player", "视频播放"),
        Part::Converter => t(
            "Tối ưu video (chỉ chạy một lần)",
            "Video optimizer (runs once)",
            "视频优化（仅运行一次）",
        ),
        Part::Window => t(
            "Cửa sổ này (đóng lại là hết)",
            "This window (gone once closed)",
            "本窗口（关闭后释放）",
        ),
    };
    let line = |ui: &mut Ui, cells: [&str; 4], head: bool, strong: bool| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::hover());
        let font = if strong {
            bold(12.5)
        } else {
            regular(if head { 11.5 } else { 12.5 })
        };
        let ink = if head { MUTED } else { TEXT };
        let y = rect.center().y;
        ui.painter().text(
            pos2(rect.left(), y),
            Align2::LEFT_CENTER,
            cells[0],
            font.clone(),
            ink,
        );
        for (i, c) in cells[1..].iter().enumerate() {
            let x = rect.right() - (2 - i) as f32 * 84.0;
            ui.painter()
                .text(pos2(x, y), Align2::RIGHT_CENTER, *c, font.clone(), ink);
        }
    };
    let numbers = |u: &Usage| {
        (
            percent(u.cpu),
            format!("{:.1} MB", u.ram_mb),
            percent(u.gpu),
        )
    };
    theme::card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        line(
            ui,
            [t("Thành phần", "Part", "组成部分"), "CPU", "RAM", "GPU"],
            true,
            false,
        );
        let mut parts = s.parts.clone();
        parts.sort_by_key(|(p, _)| *p as u8);
        for (p, u) in &parts {
            theme::divider(ui);
            let (cpu, ram, gpu) = numbers(u);
            line(ui, [describe(*p), &cpu, &ram, &gpu], false, false);
        }
        theme::divider(ui);
        let (cpu, ram, gpu) = numbers(&s.wallpaper());
        line(
            ui,
            [
                t(
                    "Tổng khi đóng cửa sổ này",
                    "Total with this window closed",
                    "关闭本窗口后的总计",
                ),
                &cpu,
                &ram,
                &gpu,
            ],
            false,
            true,
        );
    });
}

pub fn show(ui: &mut Ui, history: &VecDeque<Sample>, status: &str) {
    ui.horizontal(|ui| {
        theme::title(
            ui,
            t("Theo dõi", "Monitor", "监控"),
            t(
                "Mức dùng máy trong 60 giây gần nhất",
                "Usage over the last 60 seconds",
                "最近 60 秒的占用情况",
            ),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let fps = history.back().and_then(|s| s.fps);
            let text = match fps {
                Some(f) => format!("{status}  ·  {f:.0} FPS"),
                None => status.to_owned(),
            };
            egui::Frame::new()
                .fill(CARD)
                .corner_radius(9)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| ui.label(RichText::new(text).color(TEXT)));
        });
    });
    let Some(last) = history.back() else {
        ui.add_space(40.0);
        ui.label(RichText::new(t("Đang đo...", "Measuring...", "正在测量...")).color(MUTED));
        return;
    };
    let pick = |f: fn(&Sample) -> f32| history.iter().map(f).collect::<Vec<f32>>();
    let peak = |v: &[f32]| v.iter().copied().fold(0.0, f32::max);

    theme::section(
        ui,
        t(
            "Wallpaper RS (không tính cửa sổ này)",
            "Wallpaper RS (without this window)",
            "Wallpaper RS（不含本窗口）",
        ),
    );
    let cpu = pick(|s| s.wallpaper().cpu);
    let ram = pick(|s| s.wallpaper().ram_mb);
    let gpu = pick(|s| s.wallpaper().gpu);
    let small = [2.0, 5.0, 10.0, 25.0, 50.0, 100.0];
    let chart = |name, note: &str, max, show| Chart {
        name,
        note: note.to_owned(),
        max,
        show,
    };
    let ram_max = round_up(peak(&ram), &[10.0, 50.0, 100.0, 200.0, 400.0, 800.0]);
    let list = [
        (
            chart(
                "CPU",
                "",
                round_up(peak(&cpu), &small),
                percent as fn(f32) -> String,
            ),
            cpu,
        ),
        (chart("RAM", "", ram_max, |v| format!("{v:.1} MB")), ram),
        (chart("GPU", "", round_up(peak(&gpu), &small), percent), gpu),
    ];
    charts(ui, &list);

    theme::section(ui, t("Toàn máy", "Whole PC", "整机"));
    let total =
        t("trên {} GB", "of {} GB", "共 {} GB").replace("{}", &format!("{:.1}", last.ram_total_gb));
    let list = [
        (
            chart("CPU", "", 100.0, percent as fn(f32) -> String),
            pick(|s| s.cpu),
        ),
        (
            chart("RAM", &total, last.ram_total_gb, |v| format!("{v:.1} GB")),
            pick(|s| s.ram_gb),
        ),
        (chart("GPU", "", 100.0, percent), pick(|s| s.gpu)),
    ];
    charts(ui, &list);

    theme::section(ui, t("Chi tiết", "Details", "详细信息"));
    table(ui, last);
}

#[cfg(test)]
mod tests {
    use super::round_up;

    #[test]
    fn scale_uses_round_numbers() {
        assert_eq!(round_up(0.7, &[2.0, 5.0]), 2.0);
        assert_eq!(round_up(3.0, &[2.0, 5.0]), 5.0);
        assert!(round_up(9.0, &[2.0, 5.0]) > 9.0);
    }
}
