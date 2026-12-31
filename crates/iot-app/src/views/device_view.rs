//! Halaman 3 — `Perangkat ESP32` (Evolusi dari *Change WiFi*):
//! - Pemilih 3 Mode Komunikasi Smart Hybrid (ADR-005): `USB_DIRECT` (default), `WIFI_ONLY`, `HYBRID_FAILOVER`
//! - Toolbar USB (dropdown board, Scan Board, Segarkan, Baudrate, Hubungkan/Putuskan)
//! - Split 45/55: Kiri (Form Wi-Fi + Scan Wi-Fi Picker + Info Perangkat); Kanan (Serial Monitor full-height + 4 Line Ending)

use eframe::egui::{self, Color32, RichText, ScrollArea};
use iot_core::Esp32CommMode;
use iot_esp32::LineEnding;

use crate::bridge::UiCommand;
use crate::state::AppState;
use crate::theme::{
    danger_button, primary_button, subtle_button, surface_card, terminal_frame, ThemePalette,
};

const BAUDRATE_OPTIONS: &[&str] = &["115200", "921600", "57600", "38400", "9600"];

pub fn show(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    // 1. Panel Pemilih Mode Komunikasi Smart Hybrid (ADR-005)
    surface_card(pal).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Mode Komunikasi ESP32 (Smart Hybrid):")
                    .strong()
                    .color(pal.text_primary),
            );
            let mut mode_changed = false;
            {
                let mode = &mut state.config.data_mut().esp32_comm_mode;
                mode_changed |= ui
                    .radio_value(
                        mode,
                        Esp32CommMode::UsbDirect,
                        "USB Wired Direct (Wi-Fi OFF · Rekomendasi)",
                    )
                    .changed();
                mode_changed |= ui
                    .radio_value(mode, Esp32CommMode::WifiOnly, "Wi-Fi Wireless")
                    .changed();
                mode_changed |= ui
                    .radio_value(
                        mode,
                        Esp32CommMode::HybridFailover,
                        "Hybrid Auto-Failover (USB + Wi-Fi)",
                    )
                    .changed();
            }
            if mode_changed {
                let target = state.config.data().esp32_comm_mode;
                state.save_and_sync_config();
                state.bridge.send(UiCommand::SetCommMode(target));
            }
        });
    });

    ui.add_space(6.0);

    // 2. Toolbar Koneksi USB Serial
    surface_card(pal).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Port USB:").color(pal.text_secondary));
            let selected_label = state
                .usb_boards
                .iter()
                .find(|b| b.device == state.selected_usb_port)
                .map_or_else(
                    || {
                        if state.selected_usb_port.is_empty() {
                            "(Pilih Board USB)".to_string()
                        } else {
                            state.selected_usb_port.clone()
                        }
                    },
                    |b| b.display_label.clone(),
                );
            egui::ComboBox::from_id_salt("usb_port_combo")
                .width(240.0)
                .selected_text(selected_label)
                .show_ui(ui, |ui| {
                    for board in &state.usb_boards {
                        ui.selectable_value(
                            &mut state.selected_usb_port,
                            board.device.clone(),
                            &board.display_label,
                        );
                    }
                });

            if ui.add(subtle_button(pal, "Scan Board")).clicked() {
                state.board_scanner_open = true;
                state.bridge.send(UiCommand::ScanUsbBoards);
            }
            if ui
                .add(subtle_button(pal, "Segarkan"))
                .on_hover_text("Segarkan daftar port USB")
                .clicked()
            {
                state.bridge.send(UiCommand::ScanUsbBoards);
            }

            egui::ComboBox::from_id_salt("usb_baud_combo")
                .width(86.0)
                .selected_text(&state.selected_baudrate)
                .show_ui(ui, |ui| {
                    for &b in BAUDRATE_OPTIONS {
                        ui.selectable_value(&mut state.selected_baudrate, b.to_string(), b);
                    }
                });

            if state.is_usb_connected() {
                if ui.add(danger_button("Putuskan USB")).clicked() {
                    state.bridge.send(UiCommand::DisconnectUsb);
                }
            } else if ui.add(primary_button(pal, "Hubungkan USB")).clicked() {
                let port = state.selected_usb_port.trim().to_string();
                let baud = state.selected_baudrate.parse::<u32>().unwrap_or(115_200);
                state.config.data_mut().last_serial_port = port.clone();
                state.config.data_mut().default_baudrate = state.selected_baudrate.clone();
                state.save_and_sync_config();
                state.bridge.send(UiCommand::ConnectUsb {
                    port,
                    baudrate: baud,
                });
            }
        });
    });

    ui.add_space(6.0);

    // 3. Split 45/55: Kiri (Konfigurasi Wi-Fi + Informasi Perangkat) | Kanan (Serial Monitor Full-Height)
    let avail_w = ui.available_width();
    let avail_h = ui.available_height().max(260.0);
    let left_w = (avail_w * 0.44).max(310.0);
    let right_w = (avail_w - left_w - 8.0).max(300.0);

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("device_left_scroll")
                    .show(ui, |ui| {
                        show_change_wifi_card(ui, state, pal);
                        ui.add_space(6.0);
                        show_device_info_card(ui, state, pal);
                    });
            },
        );

        ui.add_space(6.0);

        ui.allocate_ui_with_layout(
            egui::vec2(right_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                show_serial_monitor_card(ui, state, pal);
            },
        );
    });

    show_wifi_picker_modal(ui.ctx(), state, pal);
}

fn show_change_wifi_card(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    surface_card(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Konfigurasi Wi-Fi Perangkat (2.4 GHz)")
                    .strong()
                    .color(pal.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(subtle_button(pal, "Scan Wi-Fi")).clicked() {
                    state.wifi_picker_open = true;
                    state.bridge.send(UiCommand::ScanEsp32Wifi);
                }
            });
        });

        ui.add_space(6.0);
        egui::Grid::new("wifi_cfg_grid")
            .num_columns(2)
            .spacing([10.0, 8.0])
            .show(ui, |ui| {
                ui.label("SSID Wi-Fi:");
                ui.add_sized(
                    [200.0, 26.0],
                    egui::TextEdit::singleline(&mut state.wifi_ssid_input)
                        .hint_text("Nama Wi-Fi 2.4 GHz"),
                );
                ui.end_row();

                ui.label("Password:");
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [150.0, 26.0],
                        egui::TextEdit::singleline(&mut state.wifi_pass_input)
                            .password(!state.wifi_pass_visible)
                            .hint_text("Min 8 kar. / kosong"),
                    );
                    let eye = if state.wifi_pass_visible {
                        "Tutup"
                    } else {
                        "Lihat"
                    };
                    if ui.small_button(eye).clicked() {
                        state.wifi_pass_visible = !state.wifi_pass_visible;
                    }
                });
                ui.end_row();
            });

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.add(primary_button(pal, "Simpan Wi-Fi")).clicked() {
                state.bridge.send(UiCommand::ChangeEsp32Wifi {
                    ssid: state.wifi_ssid_input.clone(),
                    password: state.wifi_pass_input.clone(),
                });
            }
            if ui.add(subtle_button(pal, "Info Alat")).clicked() {
                state.bridge.send(UiCommand::RequestEsp32Info);
            }
            if ui.add(subtle_button(pal, "Ping USB")).clicked() {
                state.bridge.send(UiCommand::PingEsp32Usb);
            }
            if ui.add(subtle_button(pal, "Restart")).clicked() {
                state.bridge.send(UiCommand::RestartEsp32Usb);
            }
        });
    });
}

fn show_device_info_card(ui: &mut egui::Ui, state: &AppState, pal: &ThemePalette) {
    surface_card(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new("Informasi & Telemetri Perangkat")
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(6.0);

        if let Some(info) = &state.device_info_json {
            let field = |k: &str| -> String {
                info.get(k)
                    .map(|v| match v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    })
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "-".to_string())
            };
            egui::Grid::new("dev_info_grid")
                .num_columns(2)
                .spacing([12.0, 5.0])
                .show(ui, |ui| {
                    for (label, key) in [
                        ("Device ID", "device_id"),
                        ("Firmware", "firmware"),
                        ("Mode Comm", "comm_mode"),
                        ("Chip", "chip"),
                        ("Free Heap (B)", "free_heap"),
                        ("SSID Wi-Fi", "ssid"),
                        ("IP Lokal", "ip"),
                        ("RSSI (dBm)", "rssi"),
                        ("MAC Address", "mac"),
                        ("Relay Tersimpan", "relay_count"),
                    ] {
                        ui.label(RichText::new(label).color(pal.text_muted).size(11.5));
                        ui.label(
                            RichText::new(field(key))
                                .monospace()
                                .color(pal.text_primary)
                                .size(11.5),
                        );
                        ui.end_row();
                    }
                });
        } else {
            ui.label(
                RichText::new(
                    "Hubungkan ESP32 melalui USB lalu tekan 'Info Alat' untuk melihat telemetri chip, firmware, heap, dan status Wi-Fi.",
                )
                .size(11.5)
                .color(pal.text_muted),
            );
        }
    });
}

fn show_serial_monitor_card(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    surface_card(pal).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Serial Monitor (Real-Time)")
                    .strong()
                    .color(pal.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(subtle_button(pal, "Bersihkan")).clicked() {
                    state.serial_logs.clear();
                }
                ui.checkbox(&mut state.serial_auto_scroll, "Auto-scroll");
            });
        });

        ui.add_space(4.0);
        let term_h = (ui.available_height() - 42.0).max(160.0);
        terminal_frame(pal).show(ui, |ui| {
            ui.set_min_size(egui::vec2(ui.available_width(), term_h));
            let total = state.serial_logs.len();
            ScrollArea::vertical()
                .id_salt("serial_monitor_scroll")
                .stick_to_bottom(state.serial_auto_scroll)
                .show_rows(ui, 18.0, total, |ui, range| {
                    for idx in range {
                        if let Some(line) = state.serial_logs.get(idx) {
                            let dir_color = if line.is_error {
                                Color32::from_rgb(0xF8, 0x71, 0x71)
                            } else if line.direction == "TX" {
                                pal.log_esp32
                            } else {
                                Color32::from_rgb(0x34, 0xD3, 0x99)
                            };
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(
                                    RichText::new(&line.timestamp)
                                        .monospace()
                                        .size(11.5)
                                        .color(pal.terminal_muted),
                                );
                                ui.label(
                                    RichText::new(format!("[{}]", line.direction))
                                        .monospace()
                                        .size(11.5)
                                        .strong()
                                        .color(dir_color),
                                );
                                ui.label(
                                    RichText::new(&line.text)
                                        .monospace()
                                        .size(11.5)
                                        .color(pal.terminal_text),
                                );
                            });
                        }
                    }
                });
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let input_w = (ui.available_width() - 232.0).max(110.0);
            let resp = ui.add_sized(
                [input_w, 28.0],
                egui::TextEdit::singleline(&mut state.serial_send_input)
                    .hint_text("Kirim perintah serial (PING, GET_INFO)..."),
            );
            let enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            egui::ComboBox::from_id_salt("serial_line_ending_combo")
                .width(96.0)
                .selected_text(state.serial_line_ending.label())
                .show_ui(ui, |ui| {
                    for le in LineEnding::ALL {
                        ui.selectable_value(&mut state.serial_line_ending, le, le.label());
                    }
                });

            if (enter_pressed
                || ui
                    .add_sized([62.0, 28.0], primary_button(pal, "Kirim"))
                    .clicked())
                && !state.serial_send_input.is_empty()
            {
                let msg = std::mem::take(&mut state.serial_send_input);
                state.bridge.send(UiCommand::SendSerialRaw {
                    message: msg,
                    line_ending: state.serial_line_ending,
                });
            }
        });
    });
}

fn show_wifi_picker_modal(ctx: &egui::Context, state: &mut AppState, pal: &ThemePalette) {
    if !state.wifi_picker_open {
        return;
    }
    let mut open = state.wifi_picker_open;
    let mut picked_ssid: Option<String> = None;

    egui::Window::new("Pilih Jaringan Wi-Fi 2.4 GHz Sekitar")
        .open(&mut open)
        .resizable(true)
        .default_width(380.0)
        .show(ctx, |ui| {
            if state.scanned_wifi_networks.is_empty() {
                ui.label(
                    RichText::new("Memindai jaringan Wi-Fi dari ESP32... pastikan USB terhubung.")
                        .color(pal.status_warn),
                );
            } else {
                ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for net in &state.scanned_wifi_networks {
                        let lock = if net.open { "Terbuka" } else { "WPA/WPA2" };
                        let label = format!("{}  ({} dBm · {})", net.ssid, net.rssi, lock);
                        if ui.selectable_label(false, label).clicked() {
                            picked_ssid = Some(net.ssid.clone());
                        }
                    }
                });
            }
        });

    if let Some(ssid) = picked_ssid {
        state.wifi_ssid_input = ssid;
        open = false;
    }
    state.wifi_picker_open = open;
}
