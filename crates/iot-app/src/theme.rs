//! Palet warna, tekstur studio & gaya visual **"Obsidian Velvet & Champagne Gold"**
//! yang diselaraskan penuh dengan identitas logo baru **Trinity Rise Agency**.

use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, Margin, Pos2, Rect, Shadow, Stroke, Style,
    TextureFilter, TextureHandle, TextureOptions, TextureWrapMode, Visuals,
};

// =========================================================================
// Token Warna Obsidian Velvet & Champagne Gold
// =========================================================================

pub const BG_CANVAS: Color32 = Color32::from_rgb(0x0D, 0x0C, 0x0A);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x12, 0x10, 0x0E);
pub const BG_SURFACE: Color32 = Color32::from_rgb(0x18, 0x15, 0x12);
pub const BG_SURFACE_HI: Color32 = Color32::from_rgb(0x1F, 0x1B, 0x16);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(0x21, 0x1D, 0x18);
pub const BG_ELEVATED_HOVER: Color32 = Color32::from_rgb(0x2A, 0x24, 0x1D);
pub const BG_ELEVATED_ACTIVE: Color32 = Color32::from_rgb(0x33, 0x2C, 0x23);
pub const BG_TERMINAL: Color32 = Color32::from_rgb(0x09, 0x08, 0x07);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x2B, 0x25, 0x1E);
pub const BORDER_GOLD_SOFT: Color32 = Color32::from_rgb(0x52, 0x44, 0x2D);
pub const BORDER_FOCUS: Color32 = Color32::from_rgb(0xC9, 0xAC, 0x74);
pub const HIGHLIGHT_RIM: Color32 = Color32::from_rgba_premultiplied(23, 22, 18, 24);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF6, 0xF1, 0xE7);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xB7, 0xAD, 0x9B);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x7D, 0x74, 0x66);

/// Aksen primer emas sampanye Trinity Rise (diambil langsung dari palet logo klien).
pub const BRAND_GOLD: Color32 = Color32::from_rgb(0xDF, 0xC3, 0x88);
pub const BRAND_GOLD_LIGHT: Color32 = Color32::from_rgb(0xF4, 0xE2, 0xB6);
pub const BRAND_GOLD_DEEP: Color32 = Color32::from_rgb(0xA5, 0x87, 0x4F);
/// Aksen sekunder rubi-hangat untuk indikator LIVE & badge Kombo.
pub const BRAND_ROSE: Color32 = Color32::from_rgb(0xE5, 0x48, 0x5B);

pub const STATUS_OK: Color32 = Color32::from_rgb(0x2C, 0xC2, 0x8B);
pub const STATUS_WARN: Color32 = Color32::from_rgb(0xEA, 0xB3, 0x48);
pub const STATUS_ERR: Color32 = Color32::from_rgb(0xDC, 0x46, 0x50);

// Warna level log terstruktur (paritas 14 level log Studio v2, terkalibrasi ke tema emas)
pub const LOG_LIKE: Color32 = Color32::from_rgb(0xF2, 0x84, 0x9B);
pub const LOG_GIFT: Color32 = Color32::from_rgb(0xF3, 0xD1, 0x85);
pub const LOG_FOLLOW: Color32 = Color32::from_rgb(0x74, 0xB9, 0xE8);
pub const LOG_SHARE: Color32 = Color32::from_rgb(0xC0, 0x9F, 0xF4);
pub const LOG_COMMENT: Color32 = Color32::from_rgb(0xD6, 0xCE, 0xC0);

pub const APP_DISPLAY_TITLE: &str = "Trinity Live Studio — Trinity Rise Agency";
pub const CLIENT_BRAND_NAME: &str = "TRINITY RISE";
pub const CLIENT_BRAND_SUB: &str = "AGENCY";
pub const CREATOR_CREDIT: &str = "Engineered by QHIRAN · v3.0";

/// Menerapkan tema mewah gelap **"Obsidian Velvet & Champagne Gold"** ke `egui::Context`.
pub fn apply_obsidian_theme(ctx: &egui::Context) {
    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    visuals.window_fill = BG_SURFACE;
    visuals.panel_fill = BG_CANVAS;
    visuals.faint_bg_color = BG_ELEVATED;
    visuals.extreme_bg_color = BG_TERMINAL;
    visuals.code_bg_color = BG_TERMINAL;

    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.hyperlink_color = BRAND_GOLD_LIGHT;
    visuals.warn_fg_color = STATUS_WARN;
    visuals.error_fg_color = STATUS_ERR;

    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_GOLD_SOFT);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 22,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 145),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 5],
        blur: 14,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 130),
    };

    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.weak_bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(7);

    visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = BG_ELEVATED_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_ELEVATED_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_GOLD_SOFT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, BRAND_GOLD_LIGHT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = BG_ELEVATED_ACTIVE;
    visuals.widgets.active.weak_bg_fill = BG_ELEVATED_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, BRAND_GOLD);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    visuals.widgets.open.bg_fill = BG_ELEVATED_HOVER;
    visuals.widgets.open.weak_bg_fill = BG_ELEVATED_HOVER;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER_FOCUS);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, BRAND_GOLD_LIGHT);
    visuals.widgets.open.corner_radius = CornerRadius::same(7);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0xDF, 0xC3, 0x88, 52);
    visuals.selection.stroke = Stroke::new(1.0_f32, BRAND_GOLD);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = Margin::same(14);

    ctx.set_style(style);
}

/// Menghasilkan tekstur mikro-grain & anyaman karbon brushed 128×128 seamless (GPU-tiled, nol berkas eksternal).
pub fn create_studio_grain_texture(ctx: &egui::Context) -> TextureHandle {
    const SIZE: usize = 128;
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);
    let mut seed: u32 = 0x5452_494E;

    for y in 0..SIZE {
        for x in 0..SIZE {
            // Deterministic LCG micro-grain untuk rasa permukaan studio matte mewah
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let grain = ((seed >> 24) & 0x07) as i16 - 3;

            // Anyaman satin diagonal super halus (brushed obsidian carbon weave)
            let diag = (x + y) % 8;
            let weave: i16 = match diag {
                0 => 4,
                1 => 2,
                4 => -2,
                _ => 0,
            };

            // Titik aksen arsitektural sangat tipis tiap grid 16×16
            let dot_glint: i16 = if (x % 16 == 0) && (y % 16 == 0) { 5 } else { 0 };

            let delta = grain + weave + dot_glint;
            let r = (13 + delta).clamp(6, 32) as u8;
            let g = (12 + delta).clamp(5, 29) as u8;
            let b = (10 + (delta / 2)).clamp(4, 24) as u8;
            // Transparansi tipis agar tekstur menyatu mulus di atas canvas maupun sidebar
            pixels.extend_from_slice(&[r, g, b, 115]);
        }
    }

    let image = ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &pixels);
    let options = TextureOptions {
        magnification: TextureFilter::Linear,
        minification: TextureFilter::Linear,
        wrap_mode: TextureWrapMode::Repeat,
        mipmap_mode: None,
    };
    ctx.load_texture("trinity_obsidian_grain", image, options)
}

/// Melukis tekstur studio brushed obsidian + pendaran cahaya sampanye hangat di latar panel.
pub fn paint_studio_backdrop(
    ui: &egui::Ui,
    grain: Option<&TextureHandle>,
    rect: Rect,
    ambient_glow_origin: Option<Pos2>,
) {
    let painter = ui.painter();

    if let Some(tex) = grain {
        let uv = Rect::from_min_max(
            Pos2::new(0.0_f32, 0.0_f32),
            Pos2::new(rect.width() / 128.0_f32, rect.height() / 128.0_f32),
        );
        painter.image(tex.id(), rect, uv, Color32::WHITE);
    }

    if let Some(center) = ambient_glow_origin {
        // Pendaran radial sampanye bertingkat super halus (zero layout overhead)
        for (radius, alpha) in [(320.0_f32, 6_u8), (210.0_f32, 9_u8), (120.0_f32, 11_u8)] {
            painter.circle_filled(
                center,
                radius,
                Color32::from_rgba_unmultiplied(0xE5, 0xC8, 0x8B, alpha),
            );
        }
    }
}

/// Melukis kilau tepi atas logam halus (`1 px`) pada kartu atau kontainer yang baru dirender.
pub fn paint_top_metallic_lip(ui: &egui::Ui, rect: Rect, inset: f32) {
    let y = rect.top() + 1.0_f32;
    let x0 = (rect.left() + inset).min(rect.right());
    let x1 = (rect.right() - inset).max(x0);
    if x1 > x0 {
        ui.painter().line_segment(
            [Pos2::new(x0, y), Pos2::new(x1, y)],
            Stroke::new(1.0_f32, HIGHLIGHT_RIM),
        );
    }
}

/// Garis pemisah tipis bernuansa emas sampanye lembut.
pub fn gold_divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 1.0_f32),
        egui::Sense::hover(),
    );
    let painter = ui.painter();
    let y = rect.center().y;
    let w = rect.width();
    // Gradien tipis 3-segmen: emas perunggu lembut -> sampanye -> emas perunggu lembut
    let soft = Color32::from_rgba_unmultiplied(
        BRAND_GOLD_DEEP.r(),
        BRAND_GOLD_DEEP.g(),
        BRAND_GOLD_DEEP.b(),
        40,
    );
    let mid = Color32::from_rgba_unmultiplied(BRAND_GOLD.r(), BRAND_GOLD.g(), BRAND_GOLD.b(), 82);
    let x0 = rect.left();
    let x1 = x0 + w * 0.18_f32;
    let x2 = x0 + w * 0.82_f32;
    let x3 = rect.right();
    painter.line_segment(
        [Pos2::new(x0, y), Pos2::new(x1, y)],
        Stroke::new(1.0_f32, soft),
    );
    painter.line_segment(
        [Pos2::new(x1, y), Pos2::new(x2, y)],
        Stroke::new(1.0_f32, mid),
    );
    painter.line_segment(
        [Pos2::new(x2, y), Pos2::new(x3, y)],
        Stroke::new(1.0_f32, soft),
    );
}

/// Frame kartu permukaan bertekstur karbon-obsidian dengan bayangan halus & tepi perunggu tipis.
pub fn surface_card() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(12))
        .shadow(Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, 72),
        })
}

/// Kartu KPI elegan dengan bilah aksen atas `2.5 px` dan kilau tepi logam halus.
pub fn show_kpi_surface(
    ui: &mut egui::Ui,
    accent: Color32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let resp = surface_card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add_contents(ui);
    });
    let r = resp.response.rect;
    paint_top_metallic_lip(ui, r, 10.0_f32);
    // Bilah aksen elegan di bagian atas dalam kartu KPI
    let bar_rect = Rect::from_min_size(
        Pos2::new(r.left() + 12.0_f32, r.top() + 1.0_f32),
        egui::vec2((r.width() - 24.0_f32).clamp(24.0_f32, 72.0_f32), 2.5_f32),
    );
    ui.painter().rect_filled(
        bar_rect,
        CornerRadius::same(2),
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 215),
    );
}

/// Frame konsol terminal gelap obsidian pekat dengan garis tepi perunggu.
pub fn terminal_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_TERMINAL)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
}

/// Tombol primer tunggal berwarna emas sampanye Trinity Rise dengan teks obsidian kontras tinggi.
pub fn primary_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(BG_CANVAS).strong())
        .fill(BRAND_GOLD)
        .stroke(Stroke::new(1.0_f32, BRAND_GOLD_LIGHT))
        .corner_radius(CornerRadius::same(7))
}

/// Tombol bahaya / Stop Darurat berwarna merah rubi studio solid.
pub fn danger_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong())
        .fill(Color32::from_rgb(0xC9, 0x38, 0x44))
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(0xF6, 0x9C, 0xA4, 95),
        ))
        .corner_radius(CornerRadius::same(7))
}

/// Tombol sekunder minimalis berbahan karbon hangat dengan garis tepi perunggu.
pub fn subtle_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(TEXT_PRIMARY))
        .fill(BG_ELEVATED)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x3A, 0x31, 0x26)))
        .corner_radius(CornerRadius::same(7))
}

/// Lencana status pil berlapis kaca gelap dengan titik indikator berpendar ganda.
pub fn status_pill(ui: &mut egui::Ui, label: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 105);
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(10.0_f32, 10.0_f32), egui::Sense::hover());
                let c = dot_rect.center();
                ui.painter().circle_filled(
                    c,
                    5.0_f32,
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 65),
                );
                ui.painter().circle_filled(c, 2.8_f32, color);
                ui.label(
                    egui::RichText::new(label)
                        .color(TEXT_PRIMARY)
                        .size(11.5)
                        .strong(),
                );
            });
        });
}
