//! Utilitas pemrosesan username TikTok dan format stempel waktu log.

use chrono::Local;
use url::Url;

use crate::error::CoreError;

/// Mengekstrak username bersih dari `@username`, `username`, atau URL LIVE TikTok standar.
pub fn extract_username(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidUsername(
            "Masukkan tautan TikTok LIVE terlebih dahulu.".to_string(),
        ));
    }

    let without_at = trimmed.strip_prefix('@').unwrap_or(trimmed);
    if !without_at.contains("://") && !without_at.contains('/') {
        let cleaned = without_at.trim_start_matches('@').trim();
        if cleaned.is_empty() {
            return Err(CoreError::InvalidUsername(
                "Username tidak ditemukan. Periksa kembali tautan LIVE.".to_string(),
            ));
        }
        return Ok(cleaned.to_string());
    }

    let url_str = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let parsed = Url::parse(&url_str).map_err(|_| {
        CoreError::InvalidUsername(
            "Gunakan URL TikTok standar, misalnya https://www.tiktok.com/@username/live"
                .to_string(),
        )
    })?;

    match parsed.host_str() {
        Some("tiktok.com" | "www.tiktok.com" | "m.tiktok.com") => {}
        _ => {
            return Err(CoreError::InvalidUsername(
                "Gunakan URL TikTok standar, misalnya https://www.tiktok.com/@username/live"
                    .to_string(),
            ));
        }
    }

    let after_at = parsed
        .path()
        .split_once("/@")
        .map(|(_, rest)| rest)
        .ok_or_else(|| {
            CoreError::InvalidUsername(
                "Username tidak ditemukan. Periksa kembali tautan LIVE.".to_string(),
            )
        })?;

    let username = after_at.split('/').next().unwrap_or("").trim();
    if username.is_empty() {
        return Err(CoreError::InvalidUsername(
            "Username tidak ditemukan. Periksa kembali tautan LIVE.".to_string(),
        ));
    }

    Ok(username.to_string())
}

/// Format stempel waktu lokal `HH:MM:SS` untuk konsol aktivitas & serial monitor.
pub fn format_time() -> String {
    Local::now().format("%H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_username_matches_python_behavior() {
        assert_eq!(
            extract_username("@BudiLive").ok().as_deref(),
            Some("BudiLive")
        );
        assert_eq!(
            extract_username("simple_user").ok().as_deref(),
            Some("simple_user")
        );
        assert_eq!(
            extract_username("https://www.tiktok.com/@trinity_ent/live?a=1")
                .ok()
                .as_deref(),
            Some("trinity_ent")
        );
        assert_eq!(
            extract_username("https://m.tiktok.com/@mobile_live/live")
                .ok()
                .as_deref(),
            Some("mobile_live")
        );
        assert!(extract_username("").is_err());
        assert!(extract_username("https://example.com/@abc/live").is_err());
        assert!(extract_username("https://www.tiktok.com/discover").is_err());
    }

    #[test]
    fn format_time_has_hh_mm_ss_layout() {
        let t = format_time();
        assert_eq!(t.len(), 8);
        assert_eq!(&t[2..3], ":");
        assert_eq!(&t[5..6], ":");
    }
}
