//! 3 Dialog Interaktif Halaman Aktuator:
//! 1. `EventSimulatorDialog` (dry-run + chip uji cepat + eksekusi fisik ke ESP32)
//! 2. `ProfileToolsDialog` (Preset Rig 12-Ch / Interactive Chaos / Starter, Gift Streak Mode, Export/Import JSON)
//! 3. `WiringGuideDialog` (Panduan keselamatan 19 pin aman & wiring solenoid 12V)

use std::fs;

use eframe::egui::{self, RichText, ScrollArea};
use iot_core::{
    build_interactive_chaos_preset, build_rig_12ch_active_high_preset, build_simple_starter_preset,
    export_profile_json, import_profile_json, EventType, GiftStreakMode, RelayEventRateLimiter,
    FORBIDDEN_PIN_REASONS, SAFE_ESP32_PINS,
};

use crate::bridge::UiCommand;
use crate::state::AppState;
use crate::theme::{primary_button, subtle_button, ThemePalette};

pub fn show_all(ctx: &egui::Context, state: &mut AppState, pal: &ThemePalette) {
    show_simulator_dialog(ctx, state, pal);
    show_profile_tools_dialog(ctx, state, pal);
    show_wiring_guide_dialog(ctx, state, pal);
}

fn show_simulator_dialog(ctx: &egui::Context, state: &mut AppState, pal: &ThemePalette) {
    if !state.simulator.open {
        return;
    }

    let mut open = state.simulator.open;
    egui::Window::new("Simulator Uji Aturan & Kombo (Dry-Run)")
        .open(&mut open)
        .resizable(true)
        .default_width(540.0)
        .default_pos(ctx.screen_rect().center() - egui::vec2(270.0_f32, 170.0_f32))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(
                    "Uji skenario Koin atau Tap-Tap tanpa perlu LIVE TikTok. Klik tombol cepat di bawah atau isi nilai kustom:",
                )
                .color(pal.text_secondary),
            );
            ui.add_space(6.0);

            let quick_chips: &[(&str, EventType, u32)] = &[
                ("1 Koin", EventType::Gift, 1),
                ("5 Koin", EventType::Gift, 5),
                ("15 Koin", EventType::Gift, 15),
                ("99 Koin", EventType::Gift, 99),
                ("100 Koin", EventType::Gift, 100),
                ("149 Koin", EventType::Gift, 149),
                ("199 Koin", EventType::Gift, 199),
                ("200 Kombo", EventType::Gift, 200),
                ("1000 ALL", EventType::Gift, 1000),
                ("50 Like", EventType::Like, 50),
            ];
            ui.horizontal_wrapped(|ui| {
                for &(label, ev, val) in quick_chips {
                    if ui.add(subtle_button(pal, label)).clicked() {
                        state.simulator.event = ev;
                        state.simulator.value = val;
                        state.simulator.gift_name.clear();
                    }
                }
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("sim_event_combo")
                    .selected_text(state.simulator.event.label_id())
                    .show_ui(ui, |ui| {
                        for ev in EventType::ALL {
                            ui.selectable_value(&mut state.simulator.event, ev, ev.label_id());
                        }
                    });
                ui.label("Nilai:");
                ui.add(egui::DragValue::new(&mut state.simulator.value).range(1..=1_000_000));
                ui.label("Nama Gift:");
                ui.add_sized(
                    [130.0, 24.0],
                    egui::TextEdit::singleline(&mut state.simulator.gift_name)
                        .hint_text("(opsional)"),
                );
            });

            ui.separator();

            let limiter = RelayEventRateLimiter::with_defaults(
                &state.config.data().relays,
                Some(&state.config.data().trigger_rules),
            );
            let matches = limiter.simulate_match(
                state.simulator.event,
                state.simulator.value,
                &state.simulator.gift_name,
            );

            if matches.is_empty() {
                ui.label(
                    RichText::new("Tidak ada aturan/perangkat yang cocok dengan simulasi ini.")
                        .color(pal.status_warn),
                );
            } else {
                ui.label(
                    RichText::new(format!("{} aturan cocok:", matches.len()))
                        .strong()
                        .color(pal.status_ok),
                );
                for m in &matches {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("•").color(pal.brand_gold_text));
                        ui.label(RichText::new(&m.rule_name).strong().color(pal.text_primary));
                        ui.label(
                            RichText::new(format!("-> {}", m.relay_names.join(", ")))
                                .color(pal.text_secondary),
                        );
                    });
                }

                ui.add_space(8.0);
                if ui
                    .add(primary_button(pal, "Eksekusi Fisik ke ESP32 Sekarang"))
                    .clicked()
                {
                    for m in &matches {
                        state.bridge.send(UiCommand::TriggerRelaysManual {
                            target_ids: m.ids.clone(),
                            duration_ms: m.duration_ms,
                            force: true,
                        });
                    }
                }
            }
        });
    state.simulator.open = open;
}

fn show_profile_tools_dialog(ctx: &egui::Context, state: &mut AppState, pal: &ThemePalette) {
    if !state.profile_dialog_open {
        return;
    }

    let mut open = state.profile_dialog_open;
    egui::Window::new("Profil, Template Siap Pakai & Mode Gift Streak")
        .open(&mut open)
        .resizable(false)
        .default_width(560.0)
        .default_pos(ctx.screen_rect().center() - egui::vec2(280.0_f32, 185.0_f32))
        .show(ctx, |ui| {
            ui.label(RichText::new("1. Mode Perhitungan Gift Streak (Anti Double-Fire)").strong());
            let mut streak_changed = false;
            {
                let mode = &mut state.config.data_mut().gift_streak_mode;
                streak_changed |= ui
                    .radio_value(
                        mode,
                        GiftStreakMode::StreakTotal,
                        GiftStreakMode::StreakTotal.label_id(),
                    )
                    .changed();
                streak_changed |= ui
                    .radio_value(
                        mode,
                        GiftStreakMode::InstantUnit,
                        GiftStreakMode::InstantUnit.label_id(),
                    )
                    .changed();
            }
            if streak_changed {
                state.save_and_sync_config();
            }

            ui.separator();
            ui.label(
                RichText::new("2. Template Konfigurasi Siap Pakai (100% Dapat Diedit)").strong(),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(primary_button(pal, "Muat Rig 12-Ch Aktual (Active-HIGH)"))
                    .clicked()
                {
                    let (relays, rules) = build_rig_12ch_active_high_preset();
                    state.config.data_mut().relays = relays;
                    state.config.data_mut().trigger_rules = rules;
                    state.save_and_sync_config();
                    state.push_toast(
                        false,
                        "Template Rig 12-Ch Aktual (Active-HIGH / Jumper H) dimuat! Tekan 'Simpan & Kirim' untuk kirim ke ESP32.",
                    );
                }
                if ui
                    .add(subtle_button(pal, "Muat Interactive Chaos (11+14)"))
                    .clicked()
                {
                    let (relays, rules) = build_interactive_chaos_preset();
                    state.config.data_mut().relays = relays;
                    state.config.data_mut().trigger_rules = rules;
                    state.save_and_sync_config();
                    state.push_toast(
                        false,
                        "Template Interactive Chaos (11 Output + 14 Aturan · Active-HIGH) dimuat! Tekan 'Simpan & Kirim' untuk kirim ke ESP32.",
                    );
                }
                if ui.add(subtle_button(pal, "Muat Starter (2+2)")).clicked() {
                    let (relays, rules) = build_simple_starter_preset();
                    state.config.data_mut().relays = relays;
                    state.config.data_mut().trigger_rules = rules;
                    state.save_and_sync_config();
                    state.push_toast(false, "Template Starter (2 Output + 2 Aturan) dimuat!");
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Peta Rig 12-Ch Aktual (Active-HIGH / Jumper H): M1 [12V] = 22, 21, 18, 19 · M2 [12V] = 27, 14, 13, 23 · M3 [5V] = 32, 33, 25, 26",
                )
                .size(11.0)
                .color(pal.text_secondary),
            );

            ui.separator();
            ui.label(RichText::new("3. Ekspor & Impor File Profil JSON v2").strong());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.add(subtle_button(pal, "Ekspor Profil (.json)")).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name("trinity_profile.json")
                        .add_filter("Profil JSON", &["json"])
                        .save_file()
                    {
                        let data = state.config.data();
                        match export_profile_json(
                            &data.relays,
                            &data.trigger_rules,
                            data.gift_streak_mode,
                        )
                        .map_err(|e| e.to_string())
                        .and_then(|txt| fs::write(&path, txt).map_err(|e| e.to_string()))
                        {
                            Ok(()) => state.push_toast(
                                false,
                                format!("Profil berhasil diekspor ke {}", path.display()),
                            ),
                            Err(err) => state.push_toast(true, err),
                        }
                    }
                }

                if ui.add(subtle_button(pal, "Impor Profil (.json)")).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Profil JSON", &["json"])
                        .pick_file()
                    {
                        match fs::read_to_string(&path)
                            .map_err(|e| e.to_string())
                            .and_then(|raw| import_profile_json(&raw).map_err(|e| e.to_string()))
                        {
                            Ok(doc) => {
                                state.config.data_mut().relays = doc.relays;
                                state.config.data_mut().trigger_rules = doc.trigger_rules;
                                state.config.data_mut().gift_streak_mode = doc.gift_streak_mode;
                                state.save_and_sync_config();
                                state.push_toast(
                                    false,
                                    "Profil JSON berhasil diimpor & divalidasi!",
                                );
                            }
                            Err(err) => state.push_toast(true, err),
                        }
                    }
                }
            });
        });
    state.profile_dialog_open = open;
}

fn show_wiring_guide_dialog(ctx: &egui::Context, state: &mut AppState, pal: &ThemePalette) {
    if !state.wiring_dialog_open {
        return;
    }

    let mut open = state.wiring_dialog_open;
    egui::Window::new("Panduan Keselamatan Pin & Rangkaian Rig 12V")
        .open(&mut open)
        .resizable(true)
        .default_width(540.0)
        .default_height(420.0)
        .default_pos(ctx.screen_rect().center() - egui::vec2(270.0_f32, 210.0_f32))
        .show(ctx, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                ui.label(
                    RichText::new("Tips Anti-Gangguan Rig Banyak Solenoid Valve:")
                        .strong()
                        .color(pal.brand_gold_text),
                );
                ui.label("• Gunakan mode USB Wired Direct (Wi-Fi OFF) dengan kabel USB data <= 2m ber-ferrite.");
                ui.label("• Modul Relay 12V (M1: 22,21,18,19 & M2: 27,14,13,23): CABUT 5V ESP32 dari DC+, jumper WAJIB di H (Active-HIGH), dan hubungkan Common GND ke DC-.");
                ui.label("• Modul Relay 5V (M3: 32,33,25,26): WAJIB tetap disuplai 5V pada DC+ (JANGAN diberi 12V!).");
                ui.label("• Pasang adaptor daya 12V terpisah untuk modul relay & koil solenoid (jangan ambil dari USB PC).");
                ui.label("• Pasang dioda flyback 1N4007 di setiap koil solenoid + kapasitor 470uF-1000uF pada 5V-GND ESP32.");
                ui.separator();

                ui.label(
                    RichText::new("19 Pin GPIO Output Aman ESP32:")
                        .strong()
                        .color(pal.status_ok),
                );
                for &(pin, desc) in SAFE_ESP32_PINS {
                    ui.label(RichText::new(format!("  • Pin {pin}: {desc}")).size(11.5));
                }

                ui.separator();
                ui.label(
                    RichText::new("15 Pin Terlarang (Diblokir Otomatis):")
                        .strong()
                        .color(pal.status_err),
                );
                for &(pin, reason) in FORBIDDEN_PIN_REASONS {
                    ui.label(
                        RichText::new(format!("  × GPIO {pin}: {reason}"))
                            .size(11.5)
                            .color(pal.text_muted),
                    );
                }
            });
        });
    state.wiring_dialog_open = open;
}
