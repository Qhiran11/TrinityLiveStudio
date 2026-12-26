//! Validasi whitelist 19 pin GPIO output aman ESP32 & 15 pin terlarang.
//!
//! Paritas 100% dengan `SAFE_ESP32_PINS` & `FORBIDDEN_PIN_REASONS` di `utils/relay_manager.py`
//! dan `SAFE_OUTPUT_PINS[]` di `RelayManager.ino`.

use crate::error::CoreError;

/// Daftar berurutan 19 pin GPIO output ESP32 yang aman (prioritas paling aman di posisi atas).
pub const SAFE_ESP32_PINS: &[(i32, &str)] = &[
    (16, "GPIO 16 — Sangat Aman (RX2)"),
    (17, "GPIO 17 — Sangat Aman (TX2)"),
    (18, "GPIO 18 — Sangat Aman"),
    (19, "GPIO 19 — Sangat Aman"),
    (21, "GPIO 21 — Sangat Aman (SDA)"),
    (22, "GPIO 22 — Sangat Aman (SCL)"),
    (23, "GPIO 23 — Sangat Aman"),
    (25, "GPIO 25 — Sangat Aman (DAC1)"),
    (26, "GPIO 26 — Sangat Aman (DAC2)"),
    (27, "GPIO 27 — Sangat Aman"),
    (32, "GPIO 32 — Sangat Aman"),
    (33, "GPIO 33 — Sangat Aman"),
    (4, "GPIO 4 — Aman"),
    (14, "GPIO 14 — Aman"),
    (13, "GPIO 13 — Aman"),
    (2, "GPIO 2 — LED Built-in (Strapping)"),
    (5, "GPIO 5 — Strapping (HIGH saat boot)"),
    (12, "GPIO 12 — Strapping (Hindari pull-up saat boot)"),
    (15, "GPIO 15 — Strapping (Boot Log)"),
];

/// Daftar 15 pin terlarang beserta penjelasan teknis mengapa ditolak otomatis.
pub const FORBIDDEN_PIN_REASONS: &[(i32, &str)] = &[
    (
        0,
        "GPIO 0 adalah pin boot strapping (berisiko masuk mode flash).",
    ),
    (1, "GPIO 1 digunakan oleh USB Serial TX0."),
    (3, "GPIO 3 digunakan oleh USB Serial RX0."),
    (6, "GPIO 6 terhubung ke SPI Flash internal ESP32."),
    (7, "GPIO 7 terhubung ke SPI Flash internal ESP32."),
    (8, "GPIO 8 terhubung ke SPI Flash internal ESP32."),
    (9, "GPIO 9 terhubung ke SPI Flash internal ESP32."),
    (10, "GPIO 10 terhubung ke SPI Flash internal ESP32."),
    (11, "GPIO 11 terhubung ke SPI Flash internal ESP32."),
    (34, "GPIO 34 hanya mendukung input (input-only)."),
    (35, "GPIO 35 hanya mendukung input (input-only)."),
    (36, "GPIO 36 hanya mendukung input (input-only)."),
    (37, "GPIO 37 hanya mendukung input (input-only)."),
    (38, "GPIO 38 hanya mendukung input (input-only)."),
    (39, "GPIO 39 hanya mendukung input (input-only)."),
];

/// Memeriksa secara cepat apakah nomor pin termasuk whitelist aman ESP32.
pub fn is_safe_gpio_pin(pin: i32) -> bool {
    SAFE_ESP32_PINS.iter().any(|(p, _)| *p == pin)
}

/// Mengambil label deskriptif UI untuk pin GPIO aman.
pub fn safe_pin_label(pin: i32) -> Option<&'static str> {
    SAFE_ESP32_PINS
        .iter()
        .find(|(p, _)| *p == pin)
        .map(|(_, label)| *label)
}

/// Memvalidasi apakah nomor pin GPIO aman digunakan untuk output relay ESP32.
pub fn validate_gpio_pin(pin: i32) -> Result<String, CoreError> {
    if is_safe_gpio_pin(pin) {
        return Ok(format!("GPIO {pin} aman untuk output."));
    }

    if let Some((_, reason)) = FORBIDDEN_PIN_REASONS.iter().find(|(p, _)| *p == pin) {
        return Err(CoreError::InvalidPin((*reason).to_string()));
    }

    Err(CoreError::InvalidPin(format!(
        "GPIO {pin} tidak tersedia atau tidak aman untuk output ESP32."
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_all_19_safe_pins_and_rejects_15_forbidden_pins() {
        assert_eq!(SAFE_ESP32_PINS.len(), 19);
        assert_eq!(FORBIDDEN_PIN_REASONS.len(), 15);

        for (pin, _) in SAFE_ESP32_PINS {
            assert!(validate_gpio_pin(*pin).is_ok());
            assert!(safe_pin_label(*pin).is_some());
        }

        for (pin, reason) in FORBIDDEN_PIN_REASONS {
            let err = validate_gpio_pin(*pin);
            assert!(err.is_err());
            if let Err(CoreError::InvalidPin(msg)) = err {
                assert_eq!(msg, *reason);
            }
        }

        assert!(validate_gpio_pin(-1).is_err());
        assert!(validate_gpio_pin(99).is_err());
    }
}
