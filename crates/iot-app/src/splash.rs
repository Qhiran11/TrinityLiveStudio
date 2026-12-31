//! Pemutar animasi Splash Screen `assets/splash.gif` (Porcelain-White & Champagne Gold)
//! serta loader ikon aplikasi & emblem adaptif Terang/Gelap yang aman dan non-blocking.

use std::io::Cursor;
use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use image::codecs::gif::GifDecoder;
use image::AnimationDecoder;
use iot_core::UiThemeMode;

use crate::theme::palette;

/// Aset visual di-embed langsung ke biner agar tetap tampil walau .exe dipindahkan sendiri!
pub const EMBEDDED_LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");
pub const EMBEDDED_LOGO_MARK_LIGHT: &[u8] = include_bytes!("../../../assets/logo-mark-light.png");
pub const EMBEDDED_LOGO_MARK_DARK: &[u8] = include_bytes!("../../../assets/logo-mark-dark.png");
pub const EMBEDDED_SPLASH_GIF: &[u8] = include_bytes!("../../../assets/splash.gif");

const MIN_SPLASH_DURATION: Duration = Duration::from_millis(1_800);
const MAX_SPLASH_DURATION: Duration = Duration::from_millis(3_600);

struct DecodedFrame {
    image: ColorImage,
    delay: Duration,
}

/// Pemutar animasi pembuka non-blocking untuk Trinity Rise Agency.
pub struct SplashPlayer {
    frames: Vec<DecodedFrame>,
    textures: Vec<Option<TextureHandle>>,
    current_index: usize,
    started_at: Instant,
    last_frame_at: Instant,
    finished: bool,
    display_size: [f32; 2],
}

impl SplashPlayer {
    /// Memuat `splash.gif` dari berkas eksternal (jika ada di samping `.exe`) atau fallback ke embedded GIF.
    pub fn load(external_override: Option<&Path>) -> Self {
        let bytes = external_override
            .and_then(|p| std::fs::read(p).ok())
            .unwrap_or_else(|| EMBEDDED_SPLASH_GIF.to_vec());

        let (frames, display_size) = decode_gif_frames(&bytes);
        let tex_len = frames.len();
        let now = Instant::now();

        Self {
            frames,
            textures: vec![None; tex_len],
            current_index: 0,
            started_at: now,
            last_frame_at: now,
            finished: false,
            display_size,
        }
    }

    #[cfg(feature = "guide-capture")]
    pub fn skip_immediately(&mut self) {
        self.finished = true;
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Merender overlay splash screen porselen-putih & emas; klik / tombol Esc untuk lewati cepat.
    pub fn show(&mut self, ctx: &egui::Context, logo_texture: Option<&TextureHandle>) {
        if self.finished {
            return;
        }

        let elapsed = self.started_at.elapsed();
        if elapsed >= MAX_SPLASH_DURATION {
            self.finished = true;
            return;
        }

        if elapsed >= MIN_SPLASH_DURATION
            && ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.pointer.any_pressed())
        {
            self.finished = true;
            return;
        }

        if !self.frames.is_empty() {
            if let Some(frame) = self.frames.get(self.current_index) {
                if self.last_frame_at.elapsed() >= frame.delay {
                    self.last_frame_at = Instant::now();
                    if self.current_index + 1 < self.frames.len() {
                        self.current_index += 1;
                    } else if elapsed >= MIN_SPLASH_DURATION {
                        self.finished = true;
                        return;
                    } else {
                        self.current_index = 0;
                    }
                }
            }
            ctx.request_repaint_after(Duration::from_millis(33));
        }

        let pal = palette(UiThemeMode::Light);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(0xF6, 0xF3, 0xEC)))
            .show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        let avail = ui.available_size();
                        let top_pad = ((avail.y - self.display_size[1] - 32.0) * 0.45).max(16.0);
                        ui.add_space(top_pad);

                        if !self.frames.is_empty() {
                            let idx = self.current_index.min(self.frames.len().saturating_sub(1));
                            if self.textures.get(idx).and_then(Option::as_ref).is_none() {
                                if let Some(frame) = self.frames.get(idx) {
                                    let handle = ctx.load_texture(
                                        format!("splash_frame_{idx}"),
                                        frame.image.clone(),
                                        TextureOptions::LINEAR,
                                    );
                                    if let Some(slot) = self.textures.get_mut(idx) {
                                        *slot = Some(handle);
                                    }
                                }
                            }
                            if let Some(Some(tex)) = self.textures.get(idx) {
                                let size = fit_dimensions(
                                    self.display_size[0],
                                    self.display_size[1],
                                    (avail.x - 40.0).clamp(200.0, 640.0),
                                    (avail.y - 80.0).clamp(160.0, 400.0),
                                );
                                ui.image((tex.id(), size));
                            }
                        } else if let Some(logo) = logo_texture {
                            ui.image((logo.id(), egui::vec2(140.0, 140.0)));
                            ui.add_space(14.0);
                            ui.label(
                                egui::RichText::new("TRINITY RISE AGENCY")
                                    .size(20.0)
                                    .strong()
                                    .color(pal.brand_gold_text),
                            );
                        }

                        ui.add_space(10.0);
                        if elapsed >= MIN_SPLASH_DURATION {
                            ui.label(
                                egui::RichText::new("Klik di mana saja untuk langsung masuk")
                                    .size(11.0)
                                    .color(pal.text_muted),
                            );
                        }
                    });
                });
            });
    }
}

fn load_rgba_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let color_image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    Some(ctx.load_texture(name, color_image, TextureOptions::LINEAR))
}

/// Memuat emblem transparan terkalibrasi untuk Mode Terang & Mode Gelap (sidebar header adaptif).
pub fn load_adaptive_logo_textures(
    ctx: &egui::Context,
) -> (Option<TextureHandle>, Option<TextureHandle>) {
    let light = load_rgba_texture(ctx, "trinity_logo_light", EMBEDDED_LOGO_MARK_LIGHT)
        .or_else(|| load_rgba_texture(ctx, "trinity_logo_fallback", EMBEDDED_LOGO_PNG));
    let dark = load_rgba_texture(ctx, "trinity_logo_dark", EMBEDDED_LOGO_MARK_DARK)
        .or_else(|| load_rgba_texture(ctx, "trinity_logo_fallback_d", EMBEDDED_LOGO_PNG));
    (light, dark)
}

/// Memuat ikon jendela OS (`eframe::egui::IconData`) dari `assets/logo.png`.
pub fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(EMBEDDED_LOGO_PNG)
        .ok()?
        .resize_exact(128, 128, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width: w,
        height: h,
    })
}

/// Menyesuaikan rasio gambar agar tidak melebihi dimensi maksimum (paritas `_fit_dimensions`).
pub fn fit_dimensions(src_w: f32, src_h: f32, max_w: f32, max_h: f32) -> egui::Vec2 {
    if src_w <= 0.0 || src_h <= 0.0 {
        return egui::vec2(max_w.max(1.0), max_h.max(1.0));
    }
    let scale = (max_w / src_w).min(max_h / src_h).min(1.0);
    egui::vec2((src_w * scale).max(1.0), (src_h * scale).max(1.0))
}

fn decode_gif_frames(bytes: &[u8]) -> (Vec<DecodedFrame>, [f32; 2]) {
    let Ok(decoder) = GifDecoder::new(Cursor::new(bytes)) else {
        return (Vec::new(), [640.0, 400.0]);
    };
    let Ok(raw_frames) = decoder.into_frames().collect_frames() else {
        return (Vec::new(), [640.0, 400.0]);
    };

    let mut out = Vec::with_capacity(raw_frames.len());
    let mut dims = [640.0_f32, 400.0_f32];
    for frame in raw_frames {
        let (num, den) = frame.delay().numer_denom_ms();
        let ms = num.checked_div(den).map_or(40, |v| v.clamp(20, 500));
        let rgba = frame.into_buffer();
        let (w, h) = rgba.dimensions();
        dims = [w as f32, h as f32];
        let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        out.push(DecodedFrame {
            image,
            delay: Duration::from_millis(u64::from(ms)),
        });
    }
    (out, dims)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_splash_and_logo_decode_cleanly_and_fit_preserves_ratio() {
        let (frames, dims) = decode_gif_frames(EMBEDDED_SPLASH_GIF);
        assert!(frames.len() >= 20);
        assert!(dims[0] > 0.0 && dims[1] > 0.0);

        assert!(load_window_icon().is_some());
        assert!(image::load_from_memory(EMBEDDED_LOGO_MARK_LIGHT).is_ok());
        assert!(image::load_from_memory(EMBEDDED_LOGO_MARK_DARK).is_ok());

        let fitted = fit_dimensions(1000.0, 500.0, 500.0, 400.0);
        assert_eq!(fitted, egui::vec2(500.0, 250.0));
        let unchanged = fit_dimensions(300.0, 200.0, 640.0, 420.0);
        assert_eq!(unchanged, egui::vec2(300.0, 200.0));
    }
}
