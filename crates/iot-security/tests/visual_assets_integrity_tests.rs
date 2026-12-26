//! Pengujian integritas aset identitas visual baru Trinity Live Studio (`assets/`):
//! paritas penuh terhadap `tests/test_splash_and_assets.py`.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::PathBuf;

use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, GenericImageView};

fn assets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
}

#[test]
fn logo_png_and_svg_are_valid_high_resolution_assets() -> Result<(), Box<dyn std::error::Error>> {
    let dir = assets_dir();
    let logo_png = dir.join("logo.png");
    let logo_svg = dir.join("logo.svg");

    assert!(logo_png.is_file(), "assets/logo.png wajib ada");
    assert!(logo_svg.is_file(), "assets/logo.svg wajib ada");

    let img = image::open(&logo_png)?;
    let (w, h) = img.dimensions();
    assert!(
        w >= 512 && h >= 512,
        "logo.png harus beresolusi tinggi (>= 512 px)"
    );

    let svg_text = fs::read_to_string(&logo_svg)?;
    assert!(svg_text.contains("<svg"));

    Ok(())
}

#[test]
fn app_icon_ico_contains_all_required_windows_sizes() -> Result<(), Box<dyn std::error::Error>> {
    let ico_path = assets_dir().join("app-icon.ico");
    assert!(ico_path.is_file(), "assets/app-icon.ico wajib ada");

    let bytes = fs::read(&ico_path)?;
    assert!(bytes.len() > 22, "header ICO terlalu pendek");
    // ICONDIR: reserved(0..2)=0, type(2..4)=1 (ICO), count(4..6)
    let reserved = u16::from_le_bytes([bytes[0], bytes[1]]);
    let img_type = u16::from_le_bytes([bytes[2], bytes[3]]);
    let count = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
    assert_eq!(reserved, 0);
    assert_eq!(img_type, 1);
    assert!(count >= 6, "app-icon.ico harus memiliki minimal 6 ukuran");

    let mut sizes = Vec::new();
    for i in 0..count {
        let base = 6 + i * 16;
        let w = if bytes[base] == 0 {
            256_u32
        } else {
            u32::from(bytes[base])
        };
        let h = if bytes[base + 1] == 0 {
            256_u32
        } else {
            u32::from(bytes[base + 1])
        };
        sizes.push((w, h));
    }

    for expected in [
        (16, 16),
        (32, 32),
        (48, 48),
        (64, 64),
        (128, 128),
        (256, 256),
    ] {
        assert!(
            sizes.contains(&expected),
            "app-icon.ico tidak memuat ukuran {expected:?} (ditemukan: {sizes:?})"
        );
    }

    Ok(())
}

#[test]
fn splash_gif_is_valid_animated_and_under_3mb() -> Result<(), Box<dyn std::error::Error>> {
    let gif_path = assets_dir().join("splash.gif");
    assert!(gif_path.is_file(), "assets/splash.gif wajib ada");

    let meta = fs::metadata(&gif_path)?;
    assert!(
        meta.len() < 3 * 1024 * 1024,
        "splash.gif harus ringan (< 3 MB), ukuran aktual: {} byte",
        meta.len()
    );

    let file = File::open(&gif_path)?;
    let decoder = GifDecoder::new(BufReader::new(file))?;
    let frames = decoder.into_frames().collect_frames()?;
    assert!(
        frames.len() >= 20,
        "splash.gif harus animasi multi-frame (>= 20 frame), ditemukan: {}",
        frames.len()
    );

    Ok(())
}
