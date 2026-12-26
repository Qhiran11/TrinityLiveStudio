//! Dialog 5 — `DigitalSignatureDialog`: menampilkan hasil verifikasi kriptografi
//! Manifest RSA-4096 + Windows PE Authenticode + tombol Salin SHA-256.

use eframe::egui::{self, RichText};
use iot_security::AuthenticodeStatus;

use crate::bridge::UiCommand;
use crate::state::AppState;
use crate::theme::{
    primary_button, subtle_button, BRAND_CYAN, STATUS_ERR, STATUS_OK, STATUS_WARN, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};

pub fn show(ctx: &egui::Context, state: &mut AppState) {
    if !state.signature_dialog_open {
        return;
    }

    let mut open = state.signature_dialog_open;
    egui::Window::new("Keaslian & Tanda Tangan Digital Aplikasi")
        .open(&mut open)
        .resizable(true)
        .default_width(540.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Trinity Live Studio — Edisi Trinity Entertainment Agency")
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(subtle_button("Verifikasi Ulang")).clicked() {
                        state.bridge.send(UiCommand::VerifySignature);
                    }
                });
            });
            ui.label(
                RichText::new("Pemilik Hak Cipta Kode Inti: Muh. Qhiran. N (QHIRAN Studio)")
                    .color(BRAND_CYAN)
                    .size(11.5),
            );
            ui.separator();

            let Some(report) = state.signature_report.clone() else {
                ui.label(
                    RichText::new("Menjalankan pemeriksaan kriptografi RSA-4096 & Authenticode...")
                        .color(TEXT_SECONDARY),
                );
                return;
            };

            // 1. Manifest RSA-4096
            let man_color = if report.manifest.valid {
                STATUS_OK
            } else {
                STATUS_WARN
            };
            ui.label(RichText::new("1. Segel Manifest Kriptografi (RSA-4096 + SHA-256)").strong());
            ui.label(RichText::new(&report.manifest.message).color(man_color));

            if let Some(fp) = &report.manifest.cert_thumbprint_sha256 {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Sidik Jari Sertifikat:").color(TEXT_MUTED));
                    ui.label(RichText::new(fp).monospace().size(10.5));
                });
                if ui.add(subtle_button("Salin SHA-256 Sertifikat")).clicked() {
                    ctx.copy_text(fp.clone());
                    state.push_toast(false, "SHA-256 sertifikat disalin ke clipboard.");
                }
            }

            ui.separator();

            // 2. Windows PE Authenticode
            let pe_color = match report.authenticode.status {
                AuthenticodeStatus::Valid => STATUS_OK,
                AuthenticodeStatus::SelfSignedIntact if report.overall_valid => STATUS_OK,
                AuthenticodeStatus::SelfSignedIntact | AuthenticodeStatus::Unsigned => STATUS_WARN,
                AuthenticodeStatus::Tampered => STATUS_ERR,
                _ => TEXT_SECONDARY,
            };
            ui.label(RichText::new("2. Integritas Executable (Windows Authenticode PE)").strong());
            ui.label(RichText::new(&report.authenticode.message).color(pe_color));

            if !report.authenticode.exe_sha256.is_empty() {
                ui.label(
                    RichText::new(format!("SHA-256 Biner: {}", report.authenticode.exe_sha256))
                        .monospace()
                        .size(10.5)
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(4.0);
                if ui.add(primary_button("Salin SHA-256 Biner")).clicked() {
                    ctx.copy_text(report.authenticode.exe_sha256.clone());
                    state.push_toast(false, "SHA-256 executable disalin ke clipboard.");
                }
            }
        });
    state.signature_dialog_open = open;
}
