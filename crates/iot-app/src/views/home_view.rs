//! Halaman 1 — `Live Monitor`: Streamer Bar, 4 Kartu KPI, Daftar Akun DB + Deteksi LIVE,
//! Koneksi Cepat ESP32 + Stop Darurat, Filter 5 Event, dan Konsol Log Berwarna (2.000 baris).

use eframe::egui::{self, Color32, RichText, ScrollArea};
use iot_core::extract_username;
use iot_esp32::ActiveTransport;

use crate::bridge::{LogLevel, UiCommand};
use crate::state::AppState;
use crate::theme::{
    danger_button, paint_top_metallic_lip, primary_button, show_kpi_surface, subtle_button,
    surface_card, terminal_frame, ThemePalette,
};

pub fn show(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    // 1. Bar Aksi Streamer Tunggal yang Rapi
    let bar_resp = surface_card(pal).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Akun TikTok LIVE:")
                    .color(pal.brand_gold_text)
                    .strong(),
            );
            let input_w = (ui.available_width() - 330.0).max(160.0);
            ui.add_sized(
                [input_w, 30.0],
                egui::TextEdit::singleline(&mut state.username_input)
                    .hint_text("@username atau https://www.tiktok.com/@username/live"),
            );

            if ui
                .add_sized([86.0, 30.0], subtle_button(pal, "+ Simpan"))
                .clicked()
            {
                let raw = state.username_input.clone();
                let label = state.new_streamer_label.clone();
                match state.streamer_db.add_streamer(&raw, &label, false, true) {
                    Ok(rec) => {
                        state.username_input = rec.username.clone();
                        state.refresh_streamers();
                        state.push_toast(
                            false,
                            format!("Akun @{} disimpan ke daftar streamer.", rec.username),
                        );
                    }
                    Err(err) => state.push_toast(true, err.to_string()),
                }
            }

            if ui
                .add_sized([84.0, 30.0], subtle_button(pal, "Cek LIVE"))
                .clicked()
            {
                match extract_username(&state.username_input) {
                    Ok(user) => {
                        state.username_input = user.clone();
                        state
                            .bridge
                            .send(UiCommand::CheckSingleLive { username: user });
                    }
                    Err(err) => state.push_toast(true, err.to_string()),
                }
            }

            if state.live_running {
                if ui
                    .add_sized([118.0, 30.0], danger_button("Berhenti"))
                    .clicked()
                {
                    state.bridge.send(UiCommand::StopLiveMonitor);
                }
            } else if ui
                .add_sized([118.0, 30.0], primary_button(pal, "Mulai LIVE"))
                .clicked()
            {
                match extract_username(&state.username_input) {
                    Ok(user) => {
                        state.username_input = user.clone();
                        state.config.data_mut().last_username = user.clone();
                        state.save_and_sync_config();
                        state
                            .bridge
                            .send(UiCommand::StartLiveMonitor { username: user });
                    }
                    Err(err) => state.push_toast(true, err.to_string()),
                }
            }
        });
    });
    paint_top_metallic_lip(ui, pal, bar_resp.response.rect, 10.0_f32);

    ui.add_space(6.0);

    // 2. Empat Kartu KPI Minimalis Satu Baris
    let active_route = state.active_transport();
    let transport_detail = match active_route {
        ActiveTransport::UsbDirect => {
            let port = state
                .transport_snapshot
                .as_ref()
                .and_then(|s| s.usb.port.clone())
                .unwrap_or_else(|| "USB".to_string());
            format!("USB Direct · {port}")
        }
        ActiveTransport::WifiTcp => {
            let rssi = state
                .transport_snapshot
                .as_ref()
                .and_then(|s| s.wifi.rssi)
                .map_or_else(String::new, |r| format!(" ({r} dBm)"));
            format!("Wi-Fi TCP{rssi}")
        }
        ActiveTransport::None => "Belum Terhubung".to_string(),
    };
    let transport_color = if active_route == ActiveTransport::None {
        pal.text_muted
    } else {
        pal.status_ok
    };
    let live_color = if state.live_running {
        pal.brand_rose
    } else {
        pal.text_secondary
    };
    let total_events =
        state.total_comments + state.total_likes + state.total_gifts + state.total_follows_shares;

    ui.columns(4, |cols| {
        kpi_card(
            &mut cols[0],
            pal,
            "STATUS SIARAN",
            &state.live_status_label,
            live_color,
            state
                .live_room_id
                .map_or_else(|| "Siap memantau".to_string(), |id| format!("Room #{id}")),
        );
        kpi_card(
            &mut cols[1],
            pal,
            "TRANSPORT ESP32",
            &transport_detail,
            transport_color,
            format!(
                "Mode: {}",
                state.config.data().esp32_comm_mode.as_wire_str()
            ),
        );
        kpi_card(
            &mut cols[2],
            pal,
            "INTERAKSI MASUK",
            &total_events.to_string(),
            pal.brand_gold_text,
            format!(
                "Gift {} · Like {} · Chat {}",
                state.total_gifts, state.total_likes, state.total_comments
            ),
        );
        kpi_card(
            &mut cols[3],
            pal,
            "TERKIRIM KE RIG",
            &state.rate_limiter_stats.forwarded.to_string(),
            pal.status_ok,
            format!(
                "Disaring anti-spam: {}",
                state.rate_limiter_stats.suppressed
            ),
        );
    });

    ui.add_space(6.0);

    // 3. Area Utama 2 Kolom (Kiri 305 px: Streamer DB + Koneksi Cepat + Filter; Kanan: Log Real-Time)
    let avail_h = ui.available_height().max(260.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(305.0, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("home_left_scroll")
                    .show(ui, |ui| {
                        show_streamer_db_card(ui, state, pal);
                        ui.add_space(6.0);
                        show_quick_esp32_card(ui, state, pal);
                        ui.add_space(6.0);
                        show_event_filter_card(ui, state, pal);
                    });
            },
        );

        ui.add_space(6.0);

        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                show_activity_console(ui, state, pal);
            },
        );
    });
}

fn kpi_card(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    label: &str,
    value: &str,
    value_color: Color32,
    sub: String,
) {
    show_kpi_surface(ui, pal, value_color, |ui| {
        ui.add_space(2.0);
        ui.label(
            RichText::new(label)
                .size(10.0)
                .color(pal.text_muted)
                .strong(),
        );
        ui.add_space(2.0);
        ui.label(RichText::new(value).size(15.5).color(value_color).strong());
        ui.label(RichText::new(sub).size(10.5).color(pal.text_secondary));
    });
}

fn show_streamer_db_card(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    surface_card(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Akun Streamer (DB)")
                    .strong()
                    .color(pal.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(subtle_button(pal, "Scan LIVE")).clicked() {
                    let targets: Vec<String> = state
                        .streamers
                        .iter()
                        .filter(|s| s.auto_detect)
                        .map(|s| s.username.clone())
                        .collect();
                    if targets.is_empty() {
                        state.push_toast(true, "Belum ada akun streamer di daftar DB.");
                    } else {
                        state.push_toast(
                            false,
                            format!(
                                "Memeriksa status LIVE {} akun secara paralel...",
                                targets.len()
                            ),
                        );
                        state
                            .bridge
                            .send(UiCommand::DetectLiveFromDb { usernames: targets });
                    }
                }
            });
        });

        ui.add_space(4.0);
        if state.streamers.is_empty() {
            ui.label(
                RichText::new(
                    "Belum ada akun tersimpan. Masukkan @username di atas lalu klik + Simpan.",
                )
                .size(11.5)
                .color(pal.text_muted),
            );
        } else {
            let mut action_select: Option<String> = None;
            let mut action_default: Option<String> = None;
            let mut action_remove: Option<String> = None;

            for rec in &state.streamers {
                ui.horizontal(|ui| {
                    let star = if rec.is_default { "★" } else { "☆" };
                    let star_color = if rec.is_default {
                        pal.status_warn
                    } else {
                        pal.text_muted
                    };
                    if ui
                        .button(RichText::new(star).color(star_color))
                        .on_hover_text("Jadikan akun utama")
                        .clicked()
                    {
                        action_default = Some(rec.username.clone());
                    }

                    let title = if rec.label.is_empty() {
                        format!("@{}", rec.username)
                    } else {
                        format!("@{} ({})", rec.username, rec.label)
                    };
                    if ui
                        .selectable_label(state.username_input == rec.username, title)
                        .clicked()
                    {
                        action_select = Some(rec.username.clone());
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(RichText::new("×").color(pal.text_muted))
                            .on_hover_text("Hapus dari DB")
                            .clicked()
                        {
                            action_remove = Some(rec.username.clone());
                        }
                    });
                });
            }

            if let Some(u) = action_select {
                state.username_input = u;
            }
            if let Some(u) = action_default {
                let _ = state.streamer_db.set_default(&u);
                state.refresh_streamers();
            }
            if let Some(u) = action_remove {
                let _ = state.streamer_db.remove_streamer(&u);
                state.refresh_streamers();
            }
        }
    });
}

fn show_quick_esp32_card(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    surface_card(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new("Koneksi Cepat ESP32")
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            if state.is_usb_connected() {
                if ui.add(subtle_button(pal, "Putuskan USB")).clicked() {
                    state.bridge.send(UiCommand::DisconnectUsb);
                }
            } else if ui.add(subtle_button(pal, "Hubungkan USB")).clicked() {
                let port = if !state.selected_usb_port.is_empty() {
                    state.selected_usb_port.clone()
                } else {
                    state
                        .usb_boards
                        .first()
                        .map(|b| b.device.clone())
                        .unwrap_or_default()
                };
                if port.is_empty() {
                    state.push_toast(
                        true,
                        "Tidak ada board USB terdeteksi. Buka halaman Perangkat ESP32 -> Scan Board.",
                    );
                } else {
                    let baud = state.selected_baudrate.parse::<u32>().unwrap_or(115_200);
                    state
                        .bridge
                        .send(UiCommand::ConnectUsb { port, baudrate: baud });
                }
            }

            if state.is_wifi_connected() {
                if ui.add(subtle_button(pal, "Putuskan Wi-Fi")).clicked() {
                    state.bridge.send(UiCommand::DisconnectWifi);
                }
            } else if ui.add(subtle_button(pal, "Cari Wi-Fi")).clicked() {
                state.bridge.send(UiCommand::DiscoverAndConnectWifi);
            }
        });

        ui.horizontal(|ui| {
            ui.add_sized(
                [175.0, 26.0],
                egui::TextEdit::singleline(&mut state.manual_ip_input)
                    .hint_text("IP Manual (mis. 192.168.1.50)"),
            );
            if ui.add(subtle_button(pal, "IP TCP")).clicked() {
                let ip = state.manual_ip_input.trim().to_string();
                if ip.is_empty() {
                    state.push_toast(true, "Masukkan alamat IP ESP32 terlebih dahulu.");
                } else {
                    state.config.data_mut().last_manual_ip = ip.clone();
                    let port = state.config.data().tcp_port;
                    state.save_and_sync_config();
                    state
                        .bridge
                        .send(UiCommand::ConnectWifiManual { ip, port });
                }
            }
        });

        ui.add_space(4.0);
        if ui
            .add_sized(
                [ui.available_width(), 30.0],
                danger_button("STOP DARURAT SEMUA RELAY"),
            )
            .clicked()
        {
            state.bridge.send(UiCommand::StopAllRelays);
        }
    });
}

fn show_event_filter_card(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    surface_card(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new("Filter Event Aktif")
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(3.0);

        let mut changed = false;
        {
            let fwd = &mut state.config.data_mut().forward_events;
            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut fwd.like, "Like (Tap-Tap)").changed();
                changed |= ui.checkbox(&mut fwd.gift, "Gift (Koin)").changed();
            });
            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut fwd.follow, "Follow").changed();
                changed |= ui.checkbox(&mut fwd.share, "Share").changed();
            });
            changed |= ui.checkbox(&mut fwd.comment, "Komentar Chat").changed();
        }
        if changed {
            state.save_and_sync_config();
        }

        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "{} output aktif · {} aturan pemicu",
                state
                    .config
                    .data()
                    .relays
                    .iter()
                    .filter(|r| r.enabled)
                    .count(),
                state
                    .config
                    .data()
                    .trigger_rules
                    .iter()
                    .filter(|t| t.enabled)
                    .count()
            ))
            .size(11.0)
            .color(pal.text_muted),
        );
    });
}

fn show_activity_console(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    surface_card(pal).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Aktivitas LIVE & Log Real-Time")
                    .strong()
                    .color(pal.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(subtle_button(pal, "Bersihkan")).clicked() {
                    state.activity_logs.clear();
                }
                ui.checkbox(&mut state.log_auto_scroll, "Auto-scroll");
            });
        });

        ui.add_space(4.0);
        let term_h = (ui.available_height() - 4.0).max(180.0);
        terminal_frame(pal).show(ui, |ui| {
            ui.set_min_size(egui::vec2(ui.available_width(), term_h));
            let row_height = 18.0;
            let total_rows = state.activity_logs.len();
            ScrollArea::vertical()
                .id_salt("live_activity_console_scroll")
                .stick_to_bottom(state.log_auto_scroll)
                .show_rows(ui, row_height, total_rows, |ui, range| {
                    for idx in range {
                        if let Some(entry) = state.activity_logs.get(idx) {
                            let color = log_level_color(entry.level, pal);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(
                                    RichText::new(&entry.timestamp)
                                        .monospace()
                                        .size(11.5)
                                        .color(pal.terminal_muted),
                                );
                                ui.label(
                                    RichText::new(format!("[{:>6}]", entry.tag))
                                        .monospace()
                                        .size(11.5)
                                        .strong()
                                        .color(color),
                                );
                                ui.label(
                                    RichText::new(&entry.message)
                                        .monospace()
                                        .size(11.5)
                                        .color(pal.terminal_text),
                                );
                            });
                        }
                    }
                });
        });
    });
}

const fn log_level_color(level: LogLevel, pal: &ThemePalette) -> Color32 {
    match level {
        LogLevel::Info => Color32::from_rgb(0xC2, 0xB8, 0xA8),
        LogLevel::Success => Color32::from_rgb(0x34, 0xD3, 0x99),
        LogLevel::Warn => Color32::from_rgb(0xF5, 0xC1, 0x56),
        LogLevel::Error => Color32::from_rgb(0xF8, 0x71, 0x71),
        LogLevel::Like => pal.log_like,
        LogLevel::Gift => pal.log_gift,
        LogLevel::Follow => pal.log_follow,
        LogLevel::Share => pal.log_share,
        LogLevel::Comment => pal.log_comment,
        LogLevel::Esp32 => pal.log_esp32,
    }
}
