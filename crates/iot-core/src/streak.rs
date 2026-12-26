//! Pelacak Gift Streak TikTok anti double-fire (`STREAK_TOTAL` & `INSTANT_UNIT`).

use std::collections::HashMap;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::relay::GiftStreakMode;

/// Masa kedaluwarsa default cache streak (detik), setara Python v2 (`expiry_seconds = 45.0`).
pub const DEFAULT_STREAK_EXPIRY_SECS: f64 = 45.0;

/// Input event gift mentah dari konektor TikTok LIVE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftInput {
    pub user: String,
    pub gift_id: String,
    pub gift_name: String,
    pub diamond_count: u32,
    pub repeat_count: u32,
    pub streaking: bool,
    pub group_id: String,
    pub mode: GiftStreakMode,
}

impl GiftInput {
    /// Helper ringkas untuk membuat [`GiftInput`] standar.
    pub fn new(
        user: impl Into<String>,
        gift_id: impl Into<String>,
        gift_name: impl Into<String>,
        diamond_count: u32,
        repeat_count: u32,
        streaking: bool,
    ) -> Self {
        Self {
            user: user.into(),
            gift_id: gift_id.into(),
            gift_name: gift_name.into(),
            diamond_count,
            repeat_count,
            streaking,
            group_id: "0".to_string(),
            mode: GiftStreakMode::StreakTotal,
        }
    }

    pub fn with_group_id(mut self, group_id: impl Into<String>) -> Self {
        self.group_id = group_id.into();
        self
    }

    pub fn with_mode(mut self, mode: GiftStreakMode) -> Self {
        self.mode = mode;
        self
    }
}

/// Hasil kalkulasi gift yang sudah aman dari duplikasi streak dan siap diteruskan ke rate limiter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessedGift {
    pub coins: u32,
    pub unit_coins: u32,
    pub repeat_count: u32,
    pub gift_name: String,
}

/// Menghitung nilai koin gift TikTok secara akurat tanpa memicu ganda saat streak.
#[derive(Debug, Clone)]
pub struct GiftStreakTracker {
    expiry_seconds: f64,
    epoch: Instant,
    seen: HashMap<(String, String, String), (u32, f64)>,
}

impl Default for GiftStreakTracker {
    fn default() -> Self {
        Self::new(DEFAULT_STREAK_EXPIRY_SECS)
    }
}

impl GiftStreakTracker {
    pub fn new(expiry_seconds: f64) -> Self {
        Self {
            expiry_seconds: expiry_seconds.max(0.0),
            epoch: Instant::now(),
            seen: HashMap::new(),
        }
    }

    /// Menghapus seluruh state streak yang sedang dilacak.
    pub fn reset(&mut self) {
        self.seen.clear();
    }

    /// Mengembalikan jumlah entri streak aktif yang sedang dilacak (untuk audit memori / soak test).
    #[must_use]
    pub fn active_entries(&self) -> usize {
        self.seen.len()
    }

    /// Memproses gift menggunakan waktu monotonic saat ini.
    pub fn process_gift_now(&mut self, input: &GiftInput) -> Option<ProcessedGift> {
        let now_secs = self.epoch.elapsed().as_secs_f64();
        self.process_gift(input, now_secs)
    }

    /// Memproses gift dengan timestamp deterministik `now_secs` (untuk pengujian & replay).
    ///
    /// Mengembalikan `None` jika paket streak diabaikan (menunggu selesai atau duplikat `repeat_end`).
    pub fn process_gift(&mut self, input: &GiftInput, now_secs: f64) -> Option<ProcessedGift> {
        self.prune_expired(now_secs);

        let unit_coins = input.diamond_count.max(1);
        let count = input.repeat_count.max(1);
        let gift_name = if input.gift_name.trim().is_empty() {
            "Gift".to_string()
        } else {
            input.gift_name.clone()
        };

        if input.mode != GiftStreakMode::InstantUnit {
            if input.streaking {
                return None;
            }
            return Some(ProcessedGift {
                coins: unit_coins.saturating_mul(count),
                unit_coins,
                repeat_count: count,
                gift_name,
            });
        }

        let gift_key = if input.gift_id.trim().is_empty() {
            gift_name.clone()
        } else {
            input.gift_id.clone()
        };
        let group_key = if input.group_id.trim().is_empty() {
            "0".to_string()
        } else {
            input.group_id.clone()
        };
        let key = (input.user.clone(), gift_key, group_key);

        let prev_count = self.seen.get(&key).map_or(0, |(prev, _)| *prev);
        let delta = count.saturating_sub(prev_count);

        if input.streaking {
            if count > prev_count {
                self.seen.insert(key, (count, now_secs));
            }
        } else {
            self.seen.remove(&key);
        }

        if delta == 0 {
            return None;
        }

        Some(ProcessedGift {
            coins: unit_coins.saturating_mul(delta),
            unit_coins,
            repeat_count: delta,
            gift_name,
        })
    }

    fn prune_expired(&mut self, current: f64) {
        let cutoff = current - self.expiry_seconds;
        self.seen.retain(|_, (_, ts)| *ts >= cutoff);
    }
}
