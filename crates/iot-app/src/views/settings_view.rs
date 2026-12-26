//! Halaman 4 — `Pengaturan`: Parameter Protokol ESP32, Switch Otomasi,
//! Pembaruan Konektor TikTok LIVE Mandiri (ADR-003), serta Kartu Tentang, Lisensi & Keaslian.

use eframe::egui::{self, RichText, ScrollArea};

use crate::bridge::UiCommand;
use crate::state::AppState;
use crate::theme::{
    primary_button, subtle_button, surface_card, BRAND_CYAN, STATUS_OK, STATUS_WARN, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    let avail_w = ui.available_width();
    let avail_h = ui.available_height().max(260.0);
    let col_w = ((avail_w - 8.0) * 0.5).max(300.0);

    ui.horizontal_top(|ui| {
        // Kolom Kiri: Parameter Protokol ESP32 + Otomasi + API Key Opsional
        ui.allocate_ui_with_layout(
            egui::vec2(col_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("settings_left_scroll")
                    .show(ui, |ui| {
                        show_protocol_settings_card(ui, state);
                    });
            },
        );

        ui.add_space(8.0);

        // Kolom Kanan: Updater Mandiri (Atas) + Tentang, Lisensi & Keaslian (Bawah)
        ui.allocate_ui_with_layout(
            egui::vec2(col_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("settings_right_scroll")
                    .show(ui, |ui| {
                        show_connector_updater_card(ui, state);
                        ui.add_space(8.0);
                        show_about_and_license_card(ui, state);
                    });
            },
        );
    });
}

fn show_protocol_settings_card(ui: &mut egui::Ui, state: &mut AppState) {
    surface_card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new("Parameter Protokol ESP32 & Otomasi")
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(6.0);

        egui::Grid::new("settings_proto_grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                let data = state.config.data_mut();
                ui.label("Device ID:");
                ui.text_edit_singleline(&mut data.device_id);
                ui.end_row();

                ui.label("mDNS Hostname:");
                ui.text_edit_singleline(&mut data.mdns_hostname);
                ui.end_row();

                ui.label("Auth Key:");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut data.auth_key)
                            .password(!state.auth_key_visible),
                    );
                    if ui
                        .small_button(if state.auth_key_visible {
                            "Tutup"
                        } else {
                            "Lihat"
                        })
                        .clicked()
                    {
                        state.auth_key_visible = !state.auth_key_visible;
                    }
                });
                ui.end_row();

                ui.label("Port UDP Announce:");
                ui.add(egui::DragValue::new(&mut data.announce_port).range(1024..=65535));
                ui.end_row();

                ui.label("Port TCP Kontrol:");
                ui.add(egui::DragValue::new(&mut data.tcp_port).range(1024..=65535));
                ui.end_row();

                ui.label("Heartbeat Interval (dtk):");
                ui.add(
                    egui::DragValue::new(&mut data.heartbeat_interval)
                        .range(1.0..=30.0)
                        .speed(0.5),
                );
                ui.end_row();

                ui.label("EulerStream API Key:");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut data.euler_api_key)
                            .password(!state.euler_key_visible)
                            .hint_text("(Opsional)"),
                    );
                    if ui
                        .small_button(if state.euler_key_visible {
                            "Tutup"
                        } else {
                            "Lihat"
                        })
                        .clicked()
                    {
                        state.euler_key_visible = !state.euler_key_visible;
                    }
                });
                ui.end_row();
            });

        ui.separator();
        ui.label(
            RichText::new("Preferensi Otomasi")
                .strong()
                .color(TEXT_PRIMARY),
        );
        {
            let data = state.config.data_mut();
            ui.checkbox(
                &mut data.auto_reconnect,
                "Sambung ulang ESP32 otomatis jika terputus",
            );
            ui.checkbox(
                &mut data.auto_detect_live_on_startup,
                "Deteksi akun streamer LIVE otomatis saat aplikasi dibuka",
            );
            ui.checkbox(
                &mut data.auto_check_library_updates,
                "Periksa pembaruan konektor TikTok LIVE otomatis",
            );
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.add(primary_button("Simpan Pengaturan")).clicked() {
                state.save_and_sync_config();
                state.push_toast(false, "Pengaturan disimpan & langsung diterapkan.");
            }
            if ui.add(subtle_button("Reset Bawaan")).clicked() {
                if let Err(err) = state.config.reset_defaults() {
                    state.push_toast(true, err.to_string());
                } else {
                    state.save_and_sync_config();
                    state.push_toast(false, "Pengaturan dikembalikan ke standar awal.");
                }
            }
        });
    });
}

fn show_connector_updater_card(ui: &mut egui::Ui, state: &mut AppState) {
    surface_card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new("Pembaruan Konektor TikTok LIVE Mandiri")
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(
            RichText::new(format!(
                "Versi aplikasi aktif: v{} · Verifikasi otomatis RSA-4096 + SHA-256",
                env!("CARGO_PKG_VERSION")
            ))
            .size(11.5)
            .color(TEXT_SECONDARY),
        );
        ui.add_space(6.0);

        if !state.update_status_text.is_empty() {
            let status_color = if state.update_status_is_error {
                STATUS_WARN
            } else if state.update_checking || state.update_installing {
                BRAND_CYAN
            } else {
                STATUS_OK
            };
            ui.label(RichText::new(&state.update_status_text).color(status_color));
        }

        if let Some(check) = state.update_check_result.clone() {
            if check.update_available {
                ui.label(
                    RichText::new(format!(
                        "Tersedia pembaruan v{} ({})",
                        check.latest_version, check.release_notes
                    ))
                    .color(STATUS_OK),
                );
                if ui
                    .add_enabled(
                        !state.update_installing,
                        primary_button("Perbarui Konektor Sekarang"),
                    )
                    .clicked()
                {
                    state.update_installing = true;
                    state.update_status_is_error = false;
                    state.update_status_text =
                        "Mengunduh & memverifikasi keaslian paket...".to_string();
                    state
                        .bridge
                        .send(UiCommand::InstallConnectorUpdate(Box::new(check.manifest)));
                }
            }
        }

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!state.update_checking, subtle_button("Cek Pembaruan"))
                .clicked()
            {
                state.update_checking = true;
                state.update_status_is_error = false;
                state.update_status_text = "Memeriksa rilis pembaruan konektor...".to_string();
                state.bridge.send(UiCommand::CheckConnectorUpdate);
            }
            if ui.add(subtle_button("Pulihkan Versi Sebelumnya")).clicked() {
                state.bridge.send(UiCommand::RollbackConnectorUpdate);
            }
            if ui.add(subtle_button("Reset Bawaan")).clicked() {
                state.bridge.send(UiCommand::ResetConnectorToBundled);
            }
        });
    });
}

fn show_about_and_license_card(ui: &mut egui::Ui, state: &mut AppState) {
    surface_card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new("Tentang Aplikasi, Lisensi & Keaslian")
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(6.0);

        egui::Grid::new("about_license_grid")
            .num_columns(2)
            .spacing([12.0, 5.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Edisi Klien").color(TEXT_MUTED));
                ui.label(RichText::new("Trinity Entertainment Agency").strong());
                ui.end_row();

                ui.label(RichText::new("Pencipta & Hak Cipta").color(TEXT_MUTED));
                ui.label(RichText::new("Muh. Qhiran. N (QHIRAN Studio)").color(BRAND_CYAN));
                ui.end_row();

                ui.label(RichText::new("Hak Cipta Kode Inti").color(TEXT_MUTED));
                ui.label("© 2026 Muh. Qhiran. N (QHIRAN Studio)");
                ui.end_row();

                ui.label(RichText::new("File Konfigurasi").color(TEXT_MUTED));
                ui.label(
                    RichText::new(state.config.path().display().to_string())
                        .monospace()
                        .size(10.5)
                        .color(TEXT_SECONDARY),
                );
                ui.end_row();

                ui.label(RichText::new("Database Streamer").color(TEXT_MUTED));
                let db_path = state
                    .streamer_db
                    .path()
                    .map_or_else(|| ":memory:".to_string(), |p| p.display().to_string());
                ui.label(
                    RichText::new(db_path)
                        .monospace()
                        .size(10.5)
                        .color(TEXT_SECONDARY),
                );
                ui.end_row();
            });

        ui.add_space(10.0);
        if ui
            .add(primary_button("Verifikasi Tanda Tangan Digital"))
            .clicked()
        {
            state.signature_dialog_open = true;
            state.bridge.send(UiCommand::VerifySignature);
        }
    });
}
