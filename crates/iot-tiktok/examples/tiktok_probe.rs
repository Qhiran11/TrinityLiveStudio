//! CLI Proof-of-Concept (Fase 1 Gate) untuk menguji `iot-tiktok` secara langsung.
//!
//! Penggunaan:
//!   cargo run -p iot-tiktok --example tiktok_probe -- @username --check-only
//!   cargo run -p iot-tiktok --example tiktok_probe -- @username
//!
//! Opsional set environment variable `SIGN_API_KEY` jika memiliki EulerStream API Key.

use std::env;
use std::process::ExitCode;

use iot_tiktok::{NativeWebcastProvider, ProtocolConfig, TikTokEvent, TikTokLiveProvider};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = env::args().skip(1).collect();
    let Some(target) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("Penggunaan: tiktok_probe <@username_atau_url> [--check-only]");
        return ExitCode::FAILURE;
    };
    let check_only = args.iter().any(|a| a == "--check-only");

    let provider = match NativeWebcastProvider::new(ProtocolConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("[ERROR] Gagal inisialisasi provider: {err}");
            return ExitCode::FAILURE;
        }
    };

    println!(
        "[PROBE] Provider: {} | Memeriksa status LIVE untuk '{}'...",
        provider.provider_name(),
        target
    );

    match provider.is_live(target).await {
        Ok(true) => println!("[CHECK] '{}' sedang LIVE!", target),
        Ok(false) => {
            println!("[CHECK] '{}' sedang OFFLINE.", target);
            if check_only {
                return ExitCode::SUCCESS;
            }
            return ExitCode::SUCCESS;
        }
        Err(err) => {
            eprintln!("[ERROR] Gagal cek LIVE: {err}");
            return ExitCode::FAILURE;
        }
    }

    if check_only {
        return ExitCode::SUCCESS;
    }

    let (tx, mut rx) = mpsc::channel::<TikTokEvent>(256);
    let cancel = CancellationToken::new();
    let cancel_ctrl_c = cancel.clone();

    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            println!("\n[PROBE] Ctrl+C diterima, menutup sesi dengan bersih...");
            cancel_ctrl_c.cancel();
        }
    });

    let printer = tokio::spawn(async move {
        while let Some(ev) = rx.recv().await {
            match ev {
                TikTokEvent::Connected { unique_id, room_id } => {
                    println!("[CONNECTED] @{unique_id} (room_id={room_id})");
                }
                TikTokEvent::Comment { user, comment } => {
                    println!("[COMMENT]   {user}: {comment}");
                }
                TikTokEvent::Like { user, count } => {
                    println!("[LIKE]      {user} x{count}");
                }
                TikTokEvent::Gift {
                    user,
                    gift_name,
                    diamond_count,
                    repeat_count,
                    streaking,
                    ..
                } => {
                    println!(
                        "[GIFT]      {user} -> {gift_name} x{repeat_count} ({diamond_count} koin/unit, streaking={streaking})"
                    );
                }
                TikTokEvent::Follow { user } => println!("[FOLLOW]    {user}"),
                TikTokEvent::Share { user } => println!("[SHARE]     {user}"),
                TikTokEvent::StreamPaused => println!("[CONTROL]   Siaran dijeda"),
                TikTokEvent::StreamUnpaused => println!("[CONTROL]   Siaran dilanjutkan"),
                TikTokEvent::StreamEnded => println!("[CONTROL]   Siaran berakhir"),
                TikTokEvent::Disconnected { reason } => {
                    println!("[DISCONNECT] {reason}");
                }
            }
        }
    });

    let status = match provider.connect(target, tx, cancel).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("[ERROR] Koneksi LIVE gagal: {err}");
            ExitCode::FAILURE
        }
    };

    let _ = printer.await;
    status
}
