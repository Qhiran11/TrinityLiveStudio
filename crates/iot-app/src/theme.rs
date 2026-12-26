//! Palet warna & gaya visual **"Obsidian Studio Minimal"** sesuai `docs/09-UI-UX-DESIGN-SYSTEM.md`.

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Style, Visuals};

// =========================================================================
// Token Warna Obsidian Studio Minimal
// =========================================================================

pub const BG_CANVAS: Color32 = Color32::from_rgb(0x0B, 0x0F, 0x17);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x0F, 0x14, 0x1F);
pub const BG_SURFACE: Color32 = Color32::from_rgb(0x13, 0x1A, 0x27);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(0x1A, 0x23, 0x34);
pub const BG_TERMINAL: Color32 = Color32::from_rgb(0x08, 0x0B, 0x12);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x1F, 0x29, 0x3B);
pub const BORDER_FOCUS: Color32 = Color32::from_rgb(0x33, 0x44, 0x61);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x64, 0x74, 0x8B);

pub const BRAND_CYAN: Color32 = Color32::from_rgb(0x00, 0xE5, 0xD4);
pub const BRAND_CORAL: Color32 = Color32::from_rgb(0xFF, 0x2A, 0x6D);

pub const STATUS_OK: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
pub const STATUS_WARN: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const STATUS_ERR: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);

// Warna level log terstruktur (paritas 14 level log Studio v2)
pub const LOG_LIKE: Color32 = Color32::from_rgb(0xFB, 0x71, 0x85);
pub const LOG_GIFT: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
pub const LOG_FOLLOW: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);
pub const LOG_SHARE: Color32 = Color32::from_rgb(0xA7, 0x8B, 0xFA);
pub const LOG_COMMENT: Color32 = Color32::from_rgb(0xCB, 0xD5, 0xE1);

pub const APP_DISPLAY_TITLE: &str = "Trinity Live Studio — Trinity Entertainment Agency";
pub const CLIENT_BRAND_NAME: &str = "TRINITY";
pub const CLIENT_BRAND_SUB: &str = "ENTERTAINMENT AGENCY";
pub const CREATOR_CREDIT: &str = "Engineered by QHIRAN · v3.0";

/// Menerapkan tema gelap minimalis *Obsidian Studio* ke `egui::Context`.
pub fn apply_obsidian_theme(ctx: &egui::Context) {
    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    visuals.window_fill = BG_SURFACE;
    visuals.panel_fill = BG_CANVAS;
    visuals.faint_bg_color = BG_ELEVATED;
    visuals.extreme_bg_color = BG_TERMINAL;
    visuals.code_bg_color = BG_TERMINAL;

    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.hyperlink_color = BRAND_CYAN;
    visuals.warn_fg_color = STATUS_WARN;
    visuals.error_fg_color = STATUS_ERR;

    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.window_corner_radius = CornerRadius::same(10);

    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.weak_bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x22, 0x2E, 0x44);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x22, 0x2E, 0x44);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_FOCUS);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = Color32::from_rgb(0x26, 0x35, 0x4F);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(0x26, 0x35, 0x4F);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, BRAND_CYAN);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x00, 0xE5, 0xD4, 48);
    visuals.selection.stroke = Stroke::new(1.0_f32, BRAND_CYAN);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = Margin::same(14);

    ctx.set_style(style);
}

/// Frame kartu permukaan flat (`bg_surface` + garis tipis 1 px).
pub fn surface_card() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
}

/// Frame konsol terminal gelap (`bg_terminal`).
pub fn terminal_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_TERMINAL)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
}

/// Tombol primer tunggal berwarna cyan Trinity dengan teks kontras gelap.
pub fn primary_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(BG_CANVAS).strong())
        .fill(BRAND_CYAN)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(6))
}

/// Tombol bahaya / Stop Darurat berwarna merah solid.
pub fn danger_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong())
        .fill(STATUS_ERR)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(6))
}

/// Tombol sekunder minimalis (ghost/subtle).
pub fn subtle_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(TEXT_PRIMARY))
        .fill(BG_ELEVATED)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(6))
}

/// Lencana status pil kecil dengan titik warna.
pub fn status_pill(ui: &mut egui::Ui, label: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 95);
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(egui::RichText::new("●").color(color).size(10.0));
                ui.label(
                    egui::RichText::new(label)
                        .color(TEXT_PRIMARY)
                        .size(11.5)
                        .strong(),
                );
            });
        });
}
