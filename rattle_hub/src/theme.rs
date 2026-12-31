//! Hệ thống thiết kế Apple Minimalist (Light + Dark Mode) cho Sổ tay Cuộc họp · Transcrible Hub.
//! Lấy cảm hứng từ Apple Notes / Things 3 (Light mặc định) và macOS Dark Mode.

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use std::fs;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg_canvas: Color32,
    pub bg_sidebar: Color32,
    pub bg_surface: Color32,
    pub bg_card: Color32,
    pub bg_subtle: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub ink: Color32,
    pub ink_secondary: Color32,
    pub ink_muted: Color32,
    pub ink_on_accent: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_border: Color32,
    pub ok: Color32,
    pub ok_soft: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub speaker_a_fg: Color32,
    pub speaker_a_bg: Color32,
    pub speaker_b_fg: Color32,
    pub speaker_b_bg: Color32,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            dark: false,
            bg_canvas: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_sidebar: Color32::from_rgb(0xF2, 0xF2, 0xF7),
            bg_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_card: Color32::from_rgb(0xF9, 0xF9, 0xFB),
            bg_subtle: Color32::from_rgb(0xF2, 0xF2, 0xF7),
            border_subtle: Color32::from_rgb(0xE5, 0xE5, 0xEA),
            border_strong: Color32::from_rgb(0xD1, 0xD1, 0xD6),
            ink: Color32::from_rgb(0x1C, 0x1C, 0x1E),
            ink_secondary: Color32::from_rgb(0x63, 0x63, 0x66),
            ink_muted: Color32::from_rgb(0x8E, 0x8E, 0x93),
            ink_on_accent: Color32::WHITE,
            accent: Color32::from_rgb(0x00, 0x7A, 0xFF),
            accent_soft: Color32::from_rgb(0xEB, 0xF5, 0xFF),
            accent_border: Color32::from_rgb(0xBF, 0xDB, 0xFE),
            ok: Color32::from_rgb(0x24, 0x8A, 0x3D),
            ok_soft: Color32::from_rgb(0xEA, 0xF9, 0xEE),
            warn: Color32::from_rgb(0xB2, 0x60, 0x00),
            warn_soft: Color32::from_rgb(0xFF, 0xF6, 0xE5),
            danger: Color32::from_rgb(0xD7, 0x00, 0x15),
            danger_soft: Color32::from_rgb(0xFF, 0xEB, 0xEA),
            speaker_a_fg: Color32::from_rgb(0x00, 0x56, 0xB3),
            speaker_a_bg: Color32::from_rgb(0xEB, 0xF5, 0xFF),
            speaker_b_fg: Color32::from_rgb(0x9A, 0x34, 0x12),
            speaker_b_bg: Color32::from_rgb(0xFF, 0xF2, 0xE8),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            bg_canvas: Color32::from_rgb(0x16, 0x16, 0x18),
            bg_sidebar: Color32::from_rgb(0x1C, 0x1C, 0x1E),
            bg_surface: Color32::from_rgb(0x24, 0x24, 0x26),
            bg_card: Color32::from_rgb(0x24, 0x24, 0x26),
            bg_subtle: Color32::from_rgb(0x2C, 0x2C, 0x2E),
            border_subtle: Color32::from_rgb(0x38, 0x38, 0x3A),
            border_strong: Color32::from_rgb(0x48, 0x48, 0x4A),
            ink: Color32::from_rgb(0xF2, 0xF2, 0xF7),
            ink_secondary: Color32::from_rgb(0xAE, 0xAE, 0xB2),
            ink_muted: Color32::from_rgb(0x8E, 0x8E, 0x93),
            ink_on_accent: Color32::WHITE,
            accent: Color32::from_rgb(0x0A, 0x84, 0xFF),
            accent_soft: Color32::from_rgb(0x10, 0x2A, 0x4C),
            accent_border: Color32::from_rgb(0x1E, 0x4A, 0x7A),
            ok: Color32::from_rgb(0x30, 0xD1, 0x58),
            ok_soft: Color32::from_rgb(0x10, 0x33, 0x1D),
            warn: Color32::from_rgb(0xFF, 0x9F, 0x0A),
            warn_soft: Color32::from_rgb(0x3D, 0x2B, 0x0D),
            danger: Color32::from_rgb(0xFF, 0x45, 0x3A),
            danger_soft: Color32::from_rgb(0x3D, 0x14, 0x14),
            speaker_a_fg: Color32::from_rgb(0x64, 0xB5, 0xFF),
            speaker_a_bg: Color32::from_rgb(0x12, 0x2B, 0x49),
            speaker_b_fg: Color32::from_rgb(0xFF, 0xB3, 0x7B),
            speaker_b_bg: Color32::from_rgb(0x3A, 0x25, 0x16),
        }
    }

    pub fn from_dark(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for path in [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf", // macOS
    ] {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert("vn_sans".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "vn_sans".to_owned());
            break;
        }
    }
    for path in [
        "C:\\Windows\\Fonts\\CascadiaMono.ttf",
        "C:\\Windows\\Fonts\\consola.ttf",
        "/System/Library/Fonts/Menlo.ttc", // macOS
    ] {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert("vn_mono".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, "vn_mono".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context, dark_mode: bool) -> Palette {
    let pal = Palette::from_dark(dark_mode);
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.interact_size.y = 34.0;
    style.spacing.window_margin = Margin::same(16);

    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(24.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(14.5, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(13.5, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(12.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::new(12.5, egui::FontFamily::Monospace),
    );

    let mut v = if dark_mode {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = pal.bg_canvas;
    v.window_fill = pal.bg_surface;
    v.extreme_bg_color = pal.bg_subtle;
    v.faint_bg_color = pal.bg_subtle;
    v.override_text_color = Some(pal.ink);
    v.selection.bg_fill = pal.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, pal.accent);
    v.window_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    v.window_corner_radius = CornerRadius::same(14);

    v.widgets.noninteractive.bg_fill = pal.bg_surface;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.ink_secondary);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(10);

    v.widgets.inactive.bg_fill = pal.bg_subtle;
    v.widgets.inactive.weak_bg_fill = pal.bg_subtle;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.ink);
    v.widgets.inactive.corner_radius = CornerRadius::same(10);

    v.widgets.hovered.bg_fill = pal.bg_surface;
    v.widgets.hovered.weak_bg_fill = pal.bg_surface;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.border_strong);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.ink);
    v.widgets.hovered.corner_radius = CornerRadius::same(10);

    v.widgets.active.bg_fill = pal.bg_subtle;
    v.widgets.active.bg_stroke = Stroke::new(1.5_f32, pal.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.ink);
    v.widgets.active.corner_radius = CornerRadius::same(10);

    v.widgets.open.bg_fill = pal.bg_surface;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, pal.ink);

    style.visuals = v;
    ctx.set_theme(if dark_mode {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    let theme_slot = if dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_style_of(theme_slot, style);
    pal
}

pub fn surface_card(ui: &mut egui::Ui, pal: &Palette, body: impl FnOnce(&mut egui::Ui)) {
    let max_w = ui.available_width();
    egui::Frame::new()
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            let inner = (max_w - 36.0).max(80.0);
            ui.set_min_width(inner);
            ui.set_max_width(inner);
            body(ui);
        });
}

pub fn subtle_card(
    ui: &mut egui::Ui,
    fill: Color32,
    border: Color32,
    body: impl FnOnce(&mut egui::Ui),
) {
    let max_w = ui.available_width();
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            let inner = (max_w - 28.0).max(60.0);
            ui.set_min_width(inner);
            ui.set_max_width(inner);
            body(ui);
        });
}

pub fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).strong().color(fg));
        });
}

pub fn clickable_pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).size(11.5).strong().color(fg))
        .fill(bg)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(255))
        .min_size(Vec2::new(0.0, 22.0));
    ui.add(btn)
}

pub fn status_label(status: &str, lang: crate::i18n::Lang) -> &'static str {
    match status {
        "done" | "analyzed" => lang.t("Done", "Hoàn tất"),
        "in_progress" => lang.t("In Progress", "Đang làm"),
        "running" => lang.t("Running", "Đang gỡ"),
        "blocked" => lang.t("Blocked", "Đang vướng"),
        "error" => lang.t("Error", "Lỗi"),
        "cancelled" => lang.t("Stopped", "Đã dừng"),
        "queued" | "pending" => lang.t("Queued", "Đang chờ"),
        _ => lang.t("To Do", "Chưa làm"),
    }
}

pub fn status_pill_lang(ui: &mut egui::Ui, pal: &Palette, status: &str, lang: crate::i18n::Lang) {
    let (fg, bg) = match status {
        "done" | "analyzed" => (pal.ok, pal.ok_soft),
        "in_progress" | "running" => (pal.accent, pal.accent_soft),
        "blocked" | "error" => (pal.danger, pal.danger_soft),
        "queued" | "pending" => (pal.warn, pal.warn_soft),
        "cancelled" => (pal.ink_secondary, pal.bg_subtle),
        _ => (pal.ink_secondary, pal.bg_subtle),
    };
    pill(ui, status_label(status, lang), fg, bg);
}

pub fn primary_button(ui: &mut egui::Ui, pal: &Palette, text: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).size(13.5).strong().color(pal.ink_on_accent))
        .fill(pal.accent)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(10))
        .min_size(Vec2::new(0.0, 36.0));
    ui.add(btn)
}

pub fn secondary_button(ui: &mut egui::Ui, pal: &Palette, text: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).size(13.0).strong().color(pal.ink))
        .fill(pal.bg_surface)
        .stroke(Stroke::new(1.0_f32, pal.border_strong))
        .corner_radius(CornerRadius::same(10))
        .min_size(Vec2::new(0.0, 34.0));
    ui.add(btn)
}

/// Segmented Control kiểu macOS.
pub fn segmented_control<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    pal: &Palette,
    items: &[(T, &str)],
    current: &mut T,
) {
    egui::Frame::new()
        .fill(pal.bg_subtle)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (val, label) in items {
                    let selected = *current == *val;
                    let fill = if selected {
                        pal.bg_surface
                    } else {
                        Color32::TRANSPARENT
                    };
                    let stroke = if selected {
                        Stroke::new(1.0_f32, pal.border_subtle)
                    } else {
                        Stroke::NONE
                    };
                    let fg = if selected { pal.ink } else { pal.ink_secondary };
                    let btn = egui::Button::new(RichText::new(*label).size(12.5).strong().color(fg))
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(0.0, 28.0));
                    if ui.add(btn).clicked() {
                        *current = *val;
                    }
                }
            });
        });
}

/// Checkbox tròn 1 chạm kiểu Things 3 / Apple Reminders.
pub fn round_checkbox(ui: &mut egui::Ui, pal: &Palette, checked: bool) -> egui::Response {
    let size = Vec2::splat(22.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let center = rect.center();
        let radius = 9.5_f32;
        if checked {
            p.circle_filled(center, radius, pal.accent);
            let s = Stroke::new(2.0_f32, pal.ink_on_accent);
            let a = egui::pos2(center.x - 4.0, center.y + 0.3);
            let b = egui::pos2(center.x - 1.2, center.y + 3.2);
            let c = egui::pos2(center.x + 4.4, center.y - 3.2);
            p.line_segment([a, b], s);
            p.line_segment([b, c], s);
        } else {
            let stroke_col = if resp.hovered() {
                pal.accent
            } else {
                pal.border_strong
            };
            p.circle_stroke(center, radius, Stroke::new(1.6_f32, stroke_col));
            if resp.hovered() {
                p.circle_filled(center, radius - 1.5, pal.accent_soft);
            }
        }
    }
    resp
}

pub fn nav_item(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    count: Option<usize>,
    selected: bool,
) -> egui::Response {
    let desired = Vec2::new(ui.available_width(), 38.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if selected {
            pal.bg_surface
        } else if resp.hovered() {
            if pal.dark {
                Color32::from_rgb(0x28, 0x28, 0x2A)
            } else {
                Color32::from_rgb(0xE8, 0xE8, 0xED)
            }
        } else {
            Color32::TRANSPARENT
        };
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(9), bg);
        if selected {
            p.rect_stroke(
                rect,
                CornerRadius::same(9),
                Stroke::new(1.0_f32, pal.border_subtle),
                egui::StrokeKind::Inside,
            );
            let bar = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 3.0, rect.top() + 9.0),
                Vec2::new(3.0, rect.height() - 18.0),
            );
            p.rect_filled(bar, CornerRadius::same(2), pal.accent);
        }
        p.text(
            egui::pos2(rect.left() + 14.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::new(13.5, egui::FontFamily::Proportional),
            if selected { pal.ink } else { pal.ink_secondary },
        );
        if let Some(n) = count {
            if n > 0 {
                let badge_bg = if selected {
                    pal.accent_soft
                } else {
                    pal.bg_subtle
                };
                let badge_fg = if selected {
                    pal.accent
                } else {
                    pal.ink_secondary
                };
                let badge_rect = egui::Rect::from_center_size(
                    egui::pos2(rect.right() - 19.0, rect.center().y),
                    Vec2::new(26.0, 20.0),
                );
                p.rect_filled(badge_rect, CornerRadius::same(255), badge_bg);
                p.text(
                    badge_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    n.to_string(),
                    egui::FontId::new(11.5, egui::FontFamily::Monospace),
                    badge_fg,
                );
            }
        }
    }
    resp
}

pub fn metric_tile(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    value: &str,
    sub: &str,
    accent: Color32,
) {
    surface_card(ui, pal, |ui| {
        ui.label(RichText::new(label).size(12.0).color(pal.ink_muted));
        ui.add_space(4.0);
        ui.label(RichText::new(value).size(26.0).strong().color(accent));
        if !sub.is_empty() {
            ui.add_space(2.0);
            ui.label(RichText::new(sub).size(12.0).color(pal.ink_secondary));
        }
    });
}

pub fn bar_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    right_text: &str,
    ratio: f32,
    fill: Color32,
) {
    let pct = ratio.clamp(0.0, 1.0);
    let row_w = ui.available_width();
    ui.horizontal(|ui| {
        ui.set_width(row_w);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(right_text)
                    .size(12.0)
                    .monospace()
                    .color(pal.ink_secondary),
            );
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(label).size(13.0).color(pal.ink)).truncate());
            });
        });
    });
    let (rect, _) = ui.allocate_exact_size(Vec2::new(row_w, 7.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(255), pal.bg_subtle);
    if pct > 0.0 {
        let mut filled = rect;
        filled.set_right(rect.left() + (rect.width() * pct).max(6.0));
        p.rect_filled(filled, CornerRadius::same(255), fill);
    }
    ui.add_space(10.0);
}

pub fn kv_row(ui: &mut egui::Ui, pal: &Palette, k: &str, v: &str) {
    let total_chars = k.chars().count() + v.chars().count();
    let narrow = ui.available_width() < 300.0 && total_chars > 30;
    if narrow {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new(k).size(12.0).color(pal.ink_muted));
            ui.add(egui::Label::new(RichText::new(v).size(13.0).strong().color(pal.ink)).wrap());
        });
    } else {
        ui.horizontal(|ui| {
            ui.label(RichText::new(k).size(13.0).color(pal.ink_muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(v).size(13.0).strong().color(pal.ink)).truncate());
            });
        });
    }
    ui.add_space(3.0);
}
