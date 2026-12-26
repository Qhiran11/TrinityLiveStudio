//! Entry point aplikasi desktop **Trinity Live Studio — Rust Edition *(Engineered by QHIRAN)***.
//!
//! Menggunakan `#![windows_subsystem = "windows"]` pada build rilis agar tidak membuka jendela
//! konsol hitam saat dijalankan langsung oleh operator studio.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bridge;
mod splash;
mod state;
mod theme;
mod views;

use std::process::ExitCode;

use eframe::egui;

use crate::app::TrinityStudioApp;
use crate::splash::load_window_icon;
use crate::theme::APP_DISPLAY_TITLE;

fn main() -> ExitCode {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_DISPLAY_TITLE)
        .with_inner_size([1180.0, 720.0])
        .with_min_inner_size([900.0, 580.0]);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..eframe::NativeOptions::default()
    };

    let result = eframe::run_native(
        APP_DISPLAY_TITLE,
        options,
        Box::new(|cc| match TrinityStudioApp::new(cc) {
            Ok(app) => Ok(Box::new(app)),
            Err(err) => Err(err.into()),
        }),
    );

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!(error = %err, "Gagal menjalankan jendela aplikasi desktop");
            ExitCode::FAILURE
        }
    }
}
