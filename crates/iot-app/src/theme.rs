//! Sistem Tema Hybrid **"Ivory Atelier & Champagne Gold" (Mode Terang — Default)**
//! dan **"Obsidian Velvet & Champagne Gold" (Mode Gelap)** yang diselaraskan penuh
//! dengan identitas logo putih-emas **Trinity Rise Agency**.

use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, Pos2,
    Rect, Shadow, Stroke, Style, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode,
    Visuals,
};
use iot_core::UiThemeMode;

pub const APP_DISPLAY_TITLE: &str = "Trinity Live Studio — Trinity Rise Agency";
pub const CLIENT_BRAND_NAME: &str = "TRINITY RISE";
pub const CLIENT_BRAND_SUB: &str = "AGENCY";
pub const CREATOR_CREDIT: &str = "Engineered by QHIRAN · v3.0";

/// Palet warna dinamis untuk satu mode tema (Terang / Gelap).
#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub mode: UiThemeMode,
    pub bg_canvas: Color32,
    pub bg_sidebar: Color32,
    pub bg_header: Color32,
    pub bg_surface: Color32,
    pub bg_surface_hi: Color32,
    pub bg_elevated: Color32,
    pub bg_elevated_hover: Color32,
    pub bg_elevated_active: Color32,
    pub bg_terminal: Color32,

    pub border_subtle: Color32,
    pub border_gold_soft: Color32,
    pub border_focus: Color32,
    pub highlight_rim: Color32,
    pub card_shadow: Color32,

    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub terminal_text: Color32,
    pub terminal_muted: Color32,

    pub brand_gold: Color32,
    pub brand_gold_light: Color32,
    pub brand_gold_deep: Color32,
    pub brand_gold_btn: Color32,
    pub brand_gold_btn_fg: Color32,
    pub brand_gold_text: Color32,
    pub brand_rose: Color32,

    pub status_ok: Color32,
    pub status_warn: Color32,
    pub status_err: Color32,

    pub log_like: Color32,
    pub log_gift: Color32,
    pub log_follow: Color32,
    pub log_share: Color32,
    pub log_comment: Color32,
    pub log_esp32: Color32,
}

/// Mengembalikan palet terkalibrasi WCAG untuk mode Terang (default) atau Gelap.
pub const fn palette(mode: UiThemeMode) -> ThemePalette {
    match mode {
        UiThemeMode::Light => ThemePalette {
            mode,
            bg_canvas: Color32::from_rgb(0xF6, 0xF3, 0xEC),
            bg_sidebar: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_header: Color32::from_rgb(0xFF, 0xFE, 0xFB),
            bg_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_surface_hi: Color32::from_rgb(0xFA, 0xF6, 0xEE),
            bg_elevated: Color32::from_rgb(0xF3, 0xEE, 0xE3),
            bg_elevated_hover: Color32::from_rgb(0xEA, 0xE1, 0xD0),
            bg_elevated_active: Color32::from_rgb(0xE0, 0xD3, 0xBA),
            bg_terminal: Color32::from_rgb(0x16, 0x14, 0x11),

            border_subtle: Color32::from_rgb(0xE3, 0xDB, 0xCD),
            border_gold_soft: Color32::from_rgb(0xCF, 0xB4, 0x7A),
            border_focus: Color32::from_rgb(0xA6, 0x82, 0x3B),
            highlight_rim: Color32::from_rgba_premultiplied(255, 255, 255, 210),
            card_shadow: Color32::from_rgba_premultiplied(12, 10, 6, 18),

            text_primary: Color32::from_rgb(0x21, 0x1C, 0x16),
            text_secondary: Color32::from_rgb(0x5E, 0x55, 0x48),
            text_muted: Color32::from_rgb(0x8A, 0x7F, 0x6E),
            terminal_text: Color32::from_rgb(0xF2, 0xEC, 0xE1),
            terminal_muted: Color32::from_rgb(0x91, 0x87, 0x78),

            brand_gold: Color32::from_rgb(0xAE, 0x89, 0x40),
            brand_gold_light: Color32::from_rgb(0xDF, 0xC3, 0x88),
            brand_gold_deep: Color32::from_rgb(0x8A, 0x68, 0x28),
            brand_gold_btn: Color32::from_rgb(0xB3, 0x8D, 0x42),
            brand_gold_btn_fg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            brand_gold_text: Color32::from_rgb(0x8B, 0x69, 0x27),
            brand_rose: Color32::from_rgb(0xCC, 0x2F, 0x43),

            status_ok: Color32::from_rgb(0x14, 0x8C, 0x60),
            status_warn: Color32::from_rgb(0xB8, 0x79, 0x0D),
            status_err: Color32::from_rgb(0xC8, 0x31, 0x3D),

            log_like: Color32::from_rgb(0xF4, 0x84, 0x9C),
            log_gift: Color32::from_rgb(0xF4, 0xD2, 0x82),
            log_follow: Color32::from_rgb(0x74, 0xBC, 0xEC),
            log_share: Color32::from_rgb(0xC2, 0xA0, 0xF5),
            log_comment: Color32::from_rgb(0xD8, 0xD0, 0xC3),
            log_esp32: Color32::from_rgb(0xE6, 0xCA, 0x8C),
        },
        UiThemeMode::Dark => ThemePalette {
            mode,
            bg_canvas: Color32::from_rgb(0x0D, 0x0C, 0x0A),
            bg_sidebar: Color32::from_rgb(0x12, 0x10, 0x0E),
            bg_header: Color32::from_rgb(0x12, 0x10, 0x0E),
            bg_surface: Color32::from_rgb(0x18, 0x15, 0x12),
            bg_surface_hi: Color32::from_rgb(0x1F, 0x1B, 0x16),
            bg_elevated: Color32::from_rgb(0x22, 0x1E, 0x19),
            bg_elevated_hover: Color32::from_rgb(0x2C, 0x26, 0x1F),
            bg_elevated_active: Color32::from_rgb(0x36, 0x2E, 0x24),
            bg_terminal: Color32::from_rgb(0x09, 0x08, 0x07),

            border_subtle: Color32::from_rgb(0x2B, 0x25, 0x1E),
            border_gold_soft: Color32::from_rgb(0x52, 0x44, 0x2D),
            border_focus: Color32::from_rgb(0xC9, 0xAC, 0x74),
            highlight_rim: Color32::from_rgba_premultiplied(23, 22, 18, 24),
            card_shadow: Color32::from_rgba_premultiplied(0, 0, 0, 72),

            text_primary: Color32::from_rgb(0xF6, 0xF1, 0xE7),
            text_secondary: Color32::from_rgb(0xB7, 0xAD, 0x9B),
            text_muted: Color32::from_rgb(0x7D, 0x74, 0x66),
            terminal_text: Color32::from_rgb(0xF6, 0xF1, 0xE7),
            terminal_muted: Color32::from_rgb(0x7D, 0x74, 0x66),

            brand_gold: Color32::from_rgb(0xDF, 0xC3, 0x88),
            brand_gold_light: Color32::from_rgb(0xF4, 0xE2, 0xB6),
            brand_gold_deep: Color32::from_rgb(0xA5, 0x87, 0x4F),
            brand_gold_btn: Color32::from_rgb(0xDF, 0xC3, 0x88),
            brand_gold_btn_fg: Color32::from_rgb(0x0D, 0x0C, 0x0A),
            brand_gold_text: Color32::from_rgb(0xEC, 0xD3, 0x9A),
            brand_rose: Color32::from_rgb(0xE5, 0x48, 0x5B),

            status_ok: Color32::from_rgb(0x2C, 0xC2, 0x8B),
            status_warn: Color32::from_rgb(0xEA, 0xB3, 0x48),
            status_err: Color32::from_rgb(0xDC, 0x46, 0x50),

            log_like: Color32::from_rgb(0xF2, 0x84, 0x9B),
            log_gift: Color32::from_rgb(0xF3, 0xD1, 0x85),
            log_follow: Color32::from_rgb(0x74, 0xB9, 0xE8),
            log_share: Color32::from_rgb(0xC0, 0x9F, 0xF4),
            log_comment: Color32::from_rgb(0xD6, 0xCE, 0xC0),
            log_esp32: Color32::from_rgb(0xDF, 0xC3, 0x88),
        },
    }
}

/// Memasang font sistem natif Windows (`Segoe UI` + `Segoe UI Symbol` + `Consolas`)
/// agar tipografi tajam dan bebas kotak kosong (`□`); fallback mulus di Linux/macOS.
pub fn install_system_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut loaded_any = false;

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe_ui".to_owned(), FontData::from_owned(bytes).into());
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, "segoe_ui".to_owned());
        }
        loaded_any = true;
    }

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisym.ttf") {
        fonts
            .font_data
            .insert("segoe_sym".to_owned(), FontData::from_owned(bytes).into());
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.push("segoe_sym".to_owned());
        }
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
            fam.push("segoe_sym".to_owned());
        }
        loaded_any = true;
    }

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts
            .font_data
            .insert("consolas".to_owned(), FontData::from_owned(bytes).into());
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
            fam.insert(0, "consolas".to_owned());
        }
        loaded_any = true;
    }

    if loaded_any {
        ctx.set_fonts(fonts);
    }
}

/// Menerapkan tema aktif (Terang / Gelap) ke `egui::Context`.
pub fn apply_theme(ctx: &egui::Context, mode: UiThemeMode) {
    let pal = palette(mode);
    let mut style = Style::default();
    let mut visuals = if mode.is_dark() {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.window_fill = pal.bg_surface;
    visuals.panel_fill = pal.bg_canvas;
    visuals.faint_bg_color = pal.bg_surface_hi;
    visuals.extreme_bg_color = if mode.is_dark() {
        pal.bg_terminal
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    };
    visuals.code_bg_color = pal.bg_elevated;

    visuals.override_text_color = Some(pal.text_primary);
    visuals.hyperlink_color = pal.brand_gold_text;
    visuals.warn_fg_color = pal.status_warn;
    visuals.error_fg_color = pal.status_err;

    visuals.window_stroke = Stroke::new(1.0_f32, pal.border_gold_soft);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: if mode.is_dark() {
            Color32::from_rgba_unmultiplied(0, 0, 0, 155)
        } else {
            Color32::from_rgba_unmultiplied(28, 22, 12, 42)
        },
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 5],
        blur: 16,
        spread: 0,
        color: if mode.is_dark() {
            Color32::from_rgba_unmultiplied(0, 0, 0, 135)
        } else {
            Color32::from_rgba_unmultiplied(28, 22, 12, 34)
        },
    };

    visuals.widgets.noninteractive.bg_fill = pal.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = pal.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(7);

    visuals.widgets.inactive.bg_fill = pal.bg_elevated;
    visuals.widgets.inactive.weak_bg_fill = pal.bg_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = pal.bg_elevated_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.bg_elevated_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.border_gold_soft);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = pal.bg_elevated_active;
    visuals.widgets.active.weak_bg_fill = pal.bg_elevated_active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.border_focus);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    visuals.widgets.open.bg_fill = pal.bg_elevated_hover;
    visuals.widgets.open.weak_bg_fill = pal.bg_elevated_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, pal.border_focus);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(7);

    visuals.selection.bg_fill = if mode.is_dark() {
        Color32::from_rgba_unmultiplied(0xDF, 0xC3, 0x88, 52)
    } else {
        Color32::from_rgba_unmultiplied(0xC5, 0xA0, 0x52, 58)
    };
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.border_focus);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = Margin::same(14);

    ctx.set_style(style);
}

/// Kumpulan tekstur prosedural GPU halus untuk Mode Terang & Mode Gelap (tanpa artefak lingkaran tegas).
pub struct StudioTextures {
    pub grain_light: TextureHandle,
    pub grain_dark: TextureHandle,
    pub glow_light: TextureHandle,
    pub glow_dark: TextureHandle,
}

impl StudioTextures {
    pub fn build(ctx: &egui::Context) -> Self {
        Self {
            grain_light: create_grain_texture(ctx, "trinity_grain_light", false),
            grain_dark: create_grain_texture(ctx, "trinity_grain_dark", true),
            glow_light: create_gaussian_glow_texture(
                ctx,
                "trinity_glow_light",
                (0xDF, 0xC0, 0x7A),
                22.0_f32,
            ),
            glow_dark: create_gaussian_glow_texture(
                ctx,
                "trinity_glow_dark",
                (0xE6, 0xC9, 0x88),
                18.0_f32,
            ),
        }
    }
}

/// Tekstur mikro-grain & anyaman linen/satin seamless 128×128 (halus, nol berkas eksternal).
fn create_grain_texture(ctx: &egui::Context, name: &str, dark: bool) -> TextureHandle {
    const SIZE: usize = 128;
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);
    let mut seed: u32 = if dark { 0x5452_494E } else { 0x4956_4F52 };

    for y in 0..SIZE {
        for x in 0..SIZE {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = ((seed >> 24) & 0x03) as i16 - 1;
            let weave: i16 = if (x + y) % 8 == 0 { 2 } else { 0 };
            let delta = noise + weave;

            if dark {
                let r = (15 + delta).clamp(8, 28) as u8;
                let g = (13 + delta).clamp(7, 25) as u8;
                let b = (11 + (delta / 2)).clamp(5, 21) as u8;
                pixels.extend_from_slice(&[r, g, b, 90]);
            } else {
                // Anyaman kertas linen gading super halus untuk Mode Terang
                let r = (244 + delta).clamp(234, 255) as u8;
                let g = (240 + delta).clamp(229, 253) as u8;
                let b = (232 + delta).clamp(220, 248) as u8;
                pixels.extend_from_slice(&[r, g, b, 75]);
            }
        }
    }

    let image = ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &pixels);
    let options = TextureOptions {
        magnification: TextureFilter::Linear,
        minification: TextureFilter::Linear,
        wrap_mode: TextureWrapMode::Repeat,
        mipmap_mode: None,
    };
    ctx.load_texture(name, image, options)
}

/// Tekstur pendaran Gaussian radial 256×256 murni (`exp(-4.2 * r^2)`) — 100% mulus tanpa tepi lingkaran!
fn create_gaussian_glow_texture(
    ctx: &egui::Context,
    name: &str,
    rgb: (u8, u8, u8),
    peak_alpha: f32,
) -> TextureHandle {
    const SIZE: usize = 256;
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);
    let half = (SIZE as f32 - 1.0_f32) * 0.5_f32;

    for y in 0..SIZE {
        let dy = (y as f32 - half) / half;
        for x in 0..SIZE {
            let dx = (x as f32 - half) / half;
            let r2 = dx * dx + dy * dy;
            // Smooth falloff reaching exactly 0.0 at r >= 1.0 so the quad boundary is 100% invisible!
            let falloff = if r2 >= 1.0_f32 {
                0.0_f32
            } else {
                let edge = 1.0_f32 - r2;
                (-3.8_f32 * r2).exp() * edge * edge
            };
            let alpha = (peak_alpha * falloff).round().clamp(0.0_f32, 255.0_f32) as u8;
            pixels.extend_from_slice(&[rgb.0, rgb.1, rgb.2, alpha]);
        }
    }

    let image = ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &pixels);
    ctx.load_texture(name, image, TextureOptions::LINEAR)
}

/// Melukis tekstur latar studio halus + pendaran cahaya sampanye Gaussian mulus (nol lingkaran keras).
pub fn paint_studio_backdrop(
    ui: &egui::Ui,
    mode: UiThemeMode,
    textures: &StudioTextures,
    rect: Rect,
    glow_center: Option<Pos2>,
) {
    let painter = ui.painter();
    let grain = if mode.is_dark() {
        &textures.grain_dark
    } else {
        &textures.grain_light
    };
    let uv = Rect::from_min_max(
        Pos2::new(0.0_f32, 0.0_f32),
        Pos2::new(rect.width() / 128.0_f32, rect.height() / 128.0_f32),
    );
    painter.image(grain.id(), rect, uv, Color32::WHITE);

    if let Some(center) = glow_center {
        let glow = if mode.is_dark() {
            &textures.glow_dark
        } else {
            &textures.glow_light
        };
        let glow_rect = Rect::from_center_size(center, egui::vec2(640.0_f32, 460.0_f32));
        let full_uv = Rect::from_min_max(Pos2::new(0.0_f32, 0.0_f32), Pos2::new(1.0_f32, 1.0_f32));
        painter.image(glow.id(), glow_rect, full_uv, Color32::WHITE);
    }
}

/// Melukis kilau tepi atas halus (`1 px`) pada kartu atau kontainer.
pub fn paint_top_metallic_lip(ui: &egui::Ui, pal: &ThemePalette, rect: Rect, inset: f32) {
    let y = rect.top() + 1.0_f32;
    let x0 = (rect.left() + inset).min(rect.right());
    let x1 = (rect.right() - inset).max(x0);
    if x1 > x0 {
        ui.painter().line_segment(
            [Pos2::new(x0, y), Pos2::new(x1, y)],
            Stroke::new(1.0_f32, pal.highlight_rim),
        );
    }
}

/// Garis pemisah tipis bernuansa emas sampanye lembut (3-segmen).
pub fn gold_divider(ui: &mut egui::Ui, pal: &ThemePalette) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 1.0_f32),
        egui::Sense::hover(),
    );
    let painter = ui.painter();
    let y = rect.center().y;
    let w = rect.width();
    let soft = Color32::from_rgba_unmultiplied(
        pal.brand_gold_deep.r(),
        pal.brand_gold_deep.g(),
        pal.brand_gold_deep.b(),
        if pal.mode.is_dark() { 38 } else { 42 },
    );
    let mid = Color32::from_rgba_unmultiplied(
        pal.brand_gold.r(),
        pal.brand_gold.g(),
        pal.brand_gold.b(),
        if pal.mode.is_dark() { 82 } else { 115 },
    );
    let x0 = rect.left();
    let x1 = x0 + w * 0.16_f32;
    let x2 = x0 + w * 0.84_f32;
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

/// Frame kartu permukaan elegan yang menyesuaikan Mode Terang / Gelap.
pub fn surface_card(pal: &ThemePalette) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.bg_surface)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(12))
        .shadow(Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: pal.card_shadow,
        })
}

/// Kartu KPI elegan dengan bilah aksen atas `2.5 px` dan kilau tepi halus.
pub fn show_kpi_surface(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    accent: Color32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let resp = surface_card(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add_contents(ui);
    });
    let r = resp.response.rect;
    paint_top_metallic_lip(ui, pal, r, 10.0_f32);
    let bar_rect = Rect::from_min_size(
        Pos2::new(r.left() + 12.0_f32, r.top() + 1.0_f32),
        egui::vec2((r.width() - 24.0_f32).clamp(24.0_f32, 72.0_f32), 2.5_f32),
    );
    ui.painter().rect_filled(
        bar_rect,
        CornerRadius::same(2),
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 220),
    );
}

/// Frame konsol terminal gelap obsidian pekat agar log warna-warni selalu tajam di kedua mode.
pub fn terminal_frame(pal: &ThemePalette) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.bg_terminal)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
}

/// Tombol primer tunggal berwarna emas Trinity Rise dengan kontras AAA.
pub fn primary_button<'a>(pal: &ThemePalette, label: &'a str) -> egui::Button<'a> {
    egui::Button::new(
        egui::RichText::new(label)
            .color(pal.brand_gold_btn_fg)
            .strong(),
    )
    .fill(pal.brand_gold_btn)
    .stroke(Stroke::new(
        1.0_f32,
        if pal.mode.is_dark() {
            pal.brand_gold_light
        } else {
            pal.brand_gold_deep
        },
    ))
    .corner_radius(CornerRadius::same(7))
}

/// Tombol bahaya / Stop Darurat berwarna merah rubi studio solid.
pub fn danger_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong())
        .fill(Color32::from_rgb(0xC9, 0x35, 0x42))
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(0xF6, 0x9C, 0xA4, 95),
        ))
        .corner_radius(CornerRadius::same(7))
}

/// Tombol sekunder minimalis adaptif Terang / Gelap.
pub fn subtle_button<'a>(pal: &ThemePalette, label: &'a str) -> egui::Button<'a> {
    egui::Button::new(egui::RichText::new(label).color(pal.text_primary))
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(7))
}

/// Lencana status pil berlapis lembut dengan titik indikator berpendar ganda.
pub fn status_pill(ui: &mut egui::Ui, pal: &ThemePalette, label: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        if pal.mode.is_dark() { 26 } else { 22 },
    );
    let border = Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        if pal.mode.is_dark() { 105 } else { 115 },
    );
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let draw_dot = |ui: &mut egui::Ui| {
                    let (dot_rect, _) = ui
                        .allocate_exact_size(egui::vec2(10.0_f32, 10.0_f32), egui::Sense::hover());
                    let c = dot_rect.center();
                    ui.painter().circle_filled(
                        c,
                        5.0_f32,
                        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 65),
                    );
                    ui.painter().circle_filled(c, 2.8_f32, color);
                };
                let draw_lbl = |ui: &mut egui::Ui| {
                    ui.label(
                        egui::RichText::new(label)
                            .color(pal.text_primary)
                            .size(11.5)
                            .strong(),
                    );
                };
                if rtl {
                    draw_lbl(ui);
                    draw_dot(ui);
                } else {
                    draw_dot(ui);
                    draw_lbl(ui);
                }
            });
        });
}

/// Sakelar pill kompak **"Terang | Gelap"** (Hybrid Theme Switcher) dengan ikon vektor bersih.
pub fn theme_toggle_pill(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    current: UiThemeMode,
) -> Option<UiThemeMode> {
    let mut switched: Option<UiThemeMode> = None;

    egui::Frame::new()
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
            let items = if rtl {
                [(UiThemeMode::Dark, "Gelap"), (UiThemeMode::Light, "Terang")]
            } else {
                [(UiThemeMode::Light, "Terang"), (UiThemeMode::Dark, "Gelap")]
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;

                for (target, label) in items {
                    let selected = current == target;
                    let fill = if selected {
                        pal.brand_gold_btn
                    } else {
                        Color32::TRANSPARENT
                    };
                    let fg = if selected {
                        pal.brand_gold_btn_fg
                    } else {
                        pal.text_secondary
                    };

                    let btn =
                        egui::Button::new(egui::RichText::new(label).size(11.0).strong().color(fg))
                            .fill(fill)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(11));

                    if ui
                        .add_sized([54.0, 22.0], btn)
                        .on_hover_text(if target.is_dark() {
                            "Beralih ke Mode Gelap (Obsidian Velvet & Gold)"
                        } else {
                            "Beralih ke Mode Terang (Ivory Atelier & Gold)"
                        })
                        .clicked()
                        && !selected
                    {
                        switched = Some(target);
                    }
                }
            });
        });

    switched
}

/// Melukis tombol tutup vektor `×` tajam (bebas kotak `□` lintas OS).
pub fn painted_close_button(ui: &mut egui::Ui, size: f32, stroke_color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(
                stroke_color.r(),
                stroke_color.g(),
                stroke_color.b(),
                30,
            ),
        );
    }
    let pad = size * 0.28_f32;
    let p1 = Pos2::new(rect.left() + pad, rect.top() + pad);
    let p2 = Pos2::new(rect.right() - pad, rect.bottom() - pad);
    let p3 = Pos2::new(rect.right() - pad, rect.top() + pad);
    let p4 = Pos2::new(rect.left() + pad, rect.bottom() - pad);
    let stroke = Stroke::new(1.6_f32, stroke_color);
    ui.painter().line_segment([p1, p2], stroke);
    ui.painter().line_segment([p3, p4], stroke);
    resp
}
