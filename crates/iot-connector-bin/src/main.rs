//! # `trinity-tiktok-connector` — Zero-Touch Upgradeable Sidecar Binary (ADR-003)
//!
//! Biner konektor TikTok LIVE ringan yang berkomunikasi dengan GUI utama melalui
//! **NDJSON over stdin/stdout**, sehingga dapat diperbarui 1-klik dari halaman Pengaturan
//! tanpa instal ulang maupun restart antarmuka aplikasi utama.
//!
//! Mode CLI:
//! - `--self-check`: uji kesehatan biner (dipakai `iot-security::updater` sebelum atomic swap)
//! - `--version`: mencetak versi biner
//! - `--config <path>`: memuat override `protocol_config.json`
//! - `--check-live <username>`: cek status LIVE sekali jalan
//! - `--serve` *(default)*: mode daemon NDJSON interaktif lewat stdin/stdout

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use iot_tiktok::{NativeWebcastProvider, ProtocolConfig, TikTokEvent, TikTokLiveProvider};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::{mpsc, Mutex};
use tokio_util::sync::CancellationToken;

const CONNECTOR_NAME: &str = "trinity-tiktok-connector";
const CONNECTOR_VERSION: &str = env!("CARGO_PKG_VERSION");
const PROTOCOL_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum SidecarCommand {
    Ping,
    CheckLive { username: String },
    CheckManyLive { usernames: Vec<String> },
    Connect { username: String },
    Disconnect,
    ReloadConfig { config: Box<ProtocolConfig> },
    Shutdown,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum SidecarResponse {
    Ready {
        name: &'static str,
        version: &'static str,
        protocol_schema: u32,
    },
    Pong {
        version: &'static str,
    },
    LiveStatus {
        username: String,
        is_live: bool,
        error: Option<String>,
    },
    ManyLiveStatus {
        results: Vec<ManyLiveItem>,
    },
    Event {
        event: TikTokEvent,
    },
    ConfigReloaded {
        ok: bool,
    },
    Disconnected {
        reason: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Serialize)]
struct ManyLiveItem {
    username: String,
    is_live: bool,
    error: Option<String>,
}

fn emit_json_line<T: Serialize>(value: &T) {
    if let Ok(line) = serde_json::to_string(value) {
        let stdout = io::stdout();
        let mut handle = stdout.lock();
        let _ = writeln!(handle, "{line}");
        let _ = handle.flush();
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--version" || a == "-V") {
        let _ = writeln!(io::stdout(), "{CONNECTOR_NAME} {CONNECTOR_VERSION}");
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "--self-check") {
        let self_check = serde_json::json!({
            "ok": true,
            "name": CONNECTOR_NAME,
            "version": CONNECTOR_VERSION,
            "protocol_schema": PROTOCOL_SCHEMA_VERSION,
        });
        emit_json_line(&self_check);
        return ExitCode::SUCCESS;
    }

    // Inisialisasi log ke stderr agar stdout 100% bersih khusus NDJSON IPC!
    let _ = tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .try_init();

    let mut config_path: Option<PathBuf> = None;
    let mut check_live_user: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--config" => {
                if let Some(val) = args.get(i + 1) {
                    config_path = Some(PathBuf::from(val));
                    i += 2;
                    continue;
                }
            }
            "--check-live" => {
                if let Some(val) = args.get(i + 1) {
                    check_live_user = Some(val.clone());
                    i += 2;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }

    let protocol_cfg = match config_path {
        Some(path) => match ProtocolConfig::load_from_file(&path) {
            Ok(cfg) => cfg,
            Err(_) => {
                emit_json_line(&SidecarResponse::Error {
                    message: format!("Gagal memuat protocol_config dari {}", path.display()),
                });
                return ExitCode::FAILURE;
            }
        },
        None => ProtocolConfig::default(),
    };

    if let Some(username) = check_live_user {
        let provider = match NativeWebcastProvider::new(protocol_cfg) {
            Ok(p) => p,
            Err(err) => {
                emit_json_line(&SidecarResponse::Error {
                    message: err.to_string(),
                });
                return ExitCode::FAILURE;
            }
        };
        match provider.is_live(&username).await {
            Ok(is_live) => {
                emit_json_line(&SidecarResponse::LiveStatus {
                    username,
                    is_live,
                    error: None,
                });
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                emit_json_line(&SidecarResponse::LiveStatus {
                    username,
                    is_live: false,
                    error: Some(err.to_string()),
                });
                return ExitCode::FAILURE;
            }
        }
    }

    run_ndjson_server(protocol_cfg).await
}

async fn run_ndjson_server(initial_cfg: ProtocolConfig) -> ExitCode {
    let provider: Arc<Mutex<NativeWebcastProvider>> = match NativeWebcastProvider::new(initial_cfg)
    {
        Ok(p) => Arc::new(Mutex::new(p)),
        Err(err) => {
            emit_json_line(&SidecarResponse::Error {
                message: format!("Gagal inisialisasi provider: {err}"),
            });
            return ExitCode::FAILURE;
        }
    };

    let (out_tx, mut out_rx) = mpsc::channel::<SidecarResponse>(256);
    let writer_task = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            emit_json_line(&msg);
        }
    });

    let _ = out_tx
        .send(SidecarResponse::Ready {
            name: CONNECTOR_NAME,
            version: CONNECTOR_VERSION,
            protocol_schema: PROTOCOL_SCHEMA_VERSION,
        })
        .await;

    let mut active_cancel: Option<CancellationToken> = None;
    let stdin = tokio::io::stdin();
    let mut lines = BufReader::new(stdin).lines();

    while let Ok(Some(raw_line)) = lines.next_line().await {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let cmd: SidecarCommand = match serde_json::from_str(trimmed) {
            Ok(c) => c,
            Err(err) => {
                let _ = out_tx
                    .send(SidecarResponse::Error {
                        message: format!("Perintah NDJSON tidak valid: {err}"),
                    })
                    .await;
                continue;
            }
        };

        match cmd {
            SidecarCommand::Ping => {
                let _ = out_tx
                    .send(SidecarResponse::Pong {
                        version: CONNECTOR_VERSION,
                    })
                    .await;
            }
            SidecarCommand::CheckLive { username } => {
                let prov = provider.lock().await.clone();
                let tx = out_tx.clone();
                tokio::spawn(async move {
                    let resp = match prov.is_live(&username).await {
                        Ok(is_live) => SidecarResponse::LiveStatus {
                            username,
                            is_live,
                            error: None,
                        },
                        Err(err) => SidecarResponse::LiveStatus {
                            username,
                            is_live: false,
                            error: Some(err.to_string()),
                        },
                    };
                    let _ = tx.send(resp).await;
                });
            }
            SidecarCommand::CheckManyLive { usernames } => {
                let prov = provider.lock().await.clone();
                let tx = out_tx.clone();
                tokio::spawn(async move {
                    let raw = prov.check_many_live(&usernames).await;
                    let results = raw
                        .into_iter()
                        .map(|(u, r)| match r {
                            Ok(is_live) => ManyLiveItem {
                                username: u,
                                is_live,
                                error: None,
                            },
                            Err(err) => ManyLiveItem {
                                username: u,
                                is_live: false,
                                error: Some(err.to_string()),
                            },
                        })
                        .collect();
                    let _ = tx.send(SidecarResponse::ManyLiveStatus { results }).await;
                });
            }
            SidecarCommand::Connect { username } => {
                if let Some(prev) = active_cancel.take() {
                    prev.cancel();
                }
                let cancel = CancellationToken::new();
                active_cancel = Some(cancel.clone());

                let prov = provider.lock().await.clone();
                let tx = out_tx.clone();
                tokio::spawn(async move {
                    let (ev_tx, mut ev_rx) = mpsc::channel::<TikTokEvent>(128);
                    let fwd_tx = tx.clone();
                    let forwarder = tokio::spawn(async move {
                        while let Some(ev) = ev_rx.recv().await {
                            let _ = fwd_tx.send(SidecarResponse::Event { event: ev }).await;
                        }
                    });

                    if let Err(err) = prov.connect(&username, ev_tx, cancel).await {
                        let _ = tx
                            .send(SidecarResponse::Error {
                                message: err.to_string(),
                            })
                            .await;
                    }
                    let _ = forwarder.await;
                });
            }
            SidecarCommand::Disconnect => {
                if let Some(prev) = active_cancel.take() {
                    prev.cancel();
                }
                let _ = out_tx
                    .send(SidecarResponse::Disconnected {
                        reason: "user_requested".to_string(),
                    })
                    .await;
            }
            SidecarCommand::ReloadConfig { config } => match NativeWebcastProvider::new(*config) {
                Ok(new_prov) => {
                    let mut guard = provider.lock().await;
                    *guard = new_prov;
                    let _ = out_tx
                        .send(SidecarResponse::ConfigReloaded { ok: true })
                        .await;
                }
                Err(err) => {
                    let _ = out_tx
                        .send(SidecarResponse::Error {
                            message: format!("Gagal menerapkan config baru: {err}"),
                        })
                        .await;
                }
            },
            SidecarCommand::Shutdown => {
                if let Some(prev) = active_cancel.take() {
                    prev.cancel();
                }
                break;
            }
        }
    }

    if let Some(prev) = active_cancel.take() {
        prev.cancel();
    }
    drop(out_tx);
    let _ = writer_task.await;
    ExitCode::SUCCESS
}
