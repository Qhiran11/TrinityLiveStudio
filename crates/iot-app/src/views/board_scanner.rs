//! Dialog 4 — `BoardScannerDialog` bergaya Arduino IDE dengan auto-scan live setiap 1.200 ms.

use std::time::{Duration, Instant};

use eframe::egui::{self, RichText, ScrollArea};

use crate::bridge::UiCommand;
use crate::state::AppState;
use crate::theme::{
    primary_button, subtle_button, BRAND_CYAN, STATUS_OK, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

const AUTO_SCAN_INTERVAL: Duration = Duration::from_millis(1_200);

pub fn show(ctx: &egui::Context, state: &mut AppState) {
    if !state.board_scanner_open {
        return;
    }

    if state.last_board_scan_at.elapsed() >= AUTO_SCAN_INTERVAL {
        state.last_board_scan_at = Instant::now();
        state.bridge.send(UiCommand::ScanUsbBoards);
    }
    ctx.request_repaint_after(Duration::from_millis(400));

    let mut open = state.board_scanner_open;
    let mut connect_port: Option<String> = None;

    egui::Window::new("Pemindai Board USB ESP32 (Auto-Scan Live)")
        .open(&mut open)
        .resizable(true)
        .default_width(540.0)
        .default_height(340.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Colokkan atau cabut kabel USB ESP32 — daftar diperbarui otomatis tiap 1,2 detik.")
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(subtle_button("Pindai Sekarang")).clicked() {
                        state.last_board_scan_at = Instant::now();
                        state.bridge.send(UiCommand::ScanUsbBoards);
                    }
                });
            });

            ui.separator();

            if state.usb_boards.is_empty() {
                ui.label(
                    RichText::new("Belum ada perangkat USB Serial yang terdeteksi oleh Windows.")
                        .color(TEXT_MUTED),
                );
            } else {
                ScrollArea::vertical().show(ui, |ui| {
                    for board in &state.usb_boards {
                        let is_selected = state.selected_usb_port == board.device;
                        let border = if board.is_esp32 {
                            BRAND_CYAN
                        } else {
                            crate::theme::BORDER_SUBTLE
                        };
                        egui::Frame::new()
                            .fill(crate::theme::BG_ELEVATED)
                            .stroke(egui::Stroke::new(1.0_f32, border))
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if board.is_esp32 {
                                        ui.label(
                                            RichText::new("[ESP32]")
                                                .monospace()
                                                .strong()
                                                .color(STATUS_OK),
                                        );
                                    }
                                    ui.label(
                                        RichText::new(&board.display_label)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.add(primary_button("Pilih & Hubungkan")).clicked()
                                            {
                                                connect_port = Some(board.device.clone());
                                            }
                                            if ui
                                                .selectable_label(is_selected, "Pilih Saja")
                                                .clicked()
                                            {
                                                state.selected_usb_port = board.device.clone();
                                            }
                                        },
                                    );
                                });
                                ui.label(
                                    RichText::new(format!(
                                        "Chip: {} · VID:PID {} · Vendor: {} · SN: {}",
                                        board.chip_label,
                                        board.vid_pid,
                                        board.manufacturer,
                                        board.serial_number
                                    ))
                                    .size(11.0)
                                    .color(TEXT_SECONDARY),
                                );
                            });
                        ui.add_space(4.0);
                    }
                });
            }
        });

    if let Some(port) = connect_port {
        state.selected_usb_port = port.clone();
        let baud = state.selected_baudrate.parse::<u32>().unwrap_or(115_200);
        state.bridge.send(UiCommand::ConnectUsb {
            port,
            baudrate: baud,
        });
        open = false;
    }
    state.board_scanner_open = open;
}
