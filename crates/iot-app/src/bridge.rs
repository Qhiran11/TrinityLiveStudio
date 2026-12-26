//! Jembatan Konkurensi UI ↔ Tokio Backend (`bridge.rs`).
//!
//! Seluruh operasi I/O (TikTok LIVE WebSocket, GiftStreak + RateLimiter hot-path,
//! ESP32 USB/Wi-Fi/Hybrid Transport, Heartbeat Watchdog, Updater & Signature Verifier)
//! berjalan pada Tokio multi-thread runtime sehingga UI thread selalu responsif 60 FPS!

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;
use iot_core::{
    format_time, AppConfigData, Esp32CommMode, EventType, GiftInput, GiftStreakMode,
    GiftStreakTracker, LiveCheckEntry, LiveDetectionReport, RateLimiterStats, RelayConfig,
    RelayEventRateLimiter, StreamerDatabase,
};
use iot_esp32::serial_client::SerialInboundMessage;
use iot_esp32::{
    scan_boards, ActiveTransport, BoardInfo, Esp32SerialClient, Esp32SerialEvent,
    Esp32TransportManager, Esp32WifiClient, HeartbeatConfig, HeartbeatEvent, HeartbeatHandle,
    LineEnding, SerialClientConfig, TransportStatusSnapshot, WifiClientConfig, WifiNetworkInfo,
};
use iot_security::{
    verify_application_signature_with_embedded_cer, ApplicationSignatureReport,
    ConnectorReleaseManifest, ConnectorStoragePaths, ConnectorUpdater, UpdateCheckResult,
    UpdateInstallReport,
};
use iot_tiktok::{NativeWebcastProvider, ProtocolConfig, TikTokEvent, TikTokLiveProvider};
use tokio::runtime::Runtime;
use tokio::sync::{mpsc, Mutex};
use tokio_util::sync::CancellationToken;

/// Sertifikat publik QHIRAN yang di-embed langsung ke executable untuk verifikasi updater & manifest.
pub const EMBEDDED_QHIRAN_CER: &[u8] = include_bytes!("../../../certs/qhiran_codesign.cer");

pub const DEFAULT_RELEASE_MANIFEST_URL: &str =
    "https://github.com/Qhiran11/TrinityLiveStudio/releases/latest/download/connector_release.json";

fn resolve_release_manifest_url() -> String {
    std::env::var("TRINITY_UPDATE_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_RELEASE_MANIFEST_URL.to_string())
}

/// Kategori warna baris log pada Live Monitor Console.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Success,
    Warn,
    Error,
    Like,
    Gift,
    Follow,
    Share,
    Comment,
    Esp32,
}

#[derive(Debug, Clone)]
pub struct ActivityLogEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub tag: &'static str,
    pub message: String,
}

/// Perintah dari UI thread → Tokio Backend Coordinator.
#[derive(Debug)]
pub enum UiCommand {
    // --- TikTok LIVE ---
    CheckSingleLive {
        username: String,
    },
    DetectLiveFromDb {
        usernames: Vec<String>,
    },
    StartLiveMonitor {
        username: String,
    },
    StopLiveMonitor,

    // --- Sinkronisasi Konfigurasi Domain ke Hot Path ---
    SyncRuntimeConfig(Box<AppConfigData>),

    // --- ESP32 Transport (USB Direct / Wi-Fi / Hybrid) ---
    SetCommMode(Esp32CommMode),
    ScanUsbBoards,
    ConnectUsb {
        port: String,
        baudrate: u32,
    },
    DisconnectUsb,
    SendSerialRaw {
        message: String,
        line_ending: LineEnding,
    },
    ChangeEsp32Wifi {
        ssid: String,
        password: String,
    },
    ScanEsp32Wifi,
    RequestEsp32Info,
    PingEsp32Usb,
    RestartEsp32Usb,
    DiscoverAndConnectWifi,
    ConnectWifiManual {
        ip: String,
        port: u16,
    },
    DisconnectWifi,

    // --- Manajemen Aktuator & Kombo di ESP32 ---
    PushRelaysToEsp32(Vec<RelayConfig>),
    PullRelaysFromEsp32,
    TestSingleRelay {
        pin: i32,
        active_low: bool,
        duration_ms: u32,
    },
    TriggerRelaysManual {
        target_ids: Vec<String>,
        duration_ms: u32,
        force: bool,
    },
    StopAllRelays,

    // --- Keamanan & Zero-Touch Updater ---
    VerifySignature,
    CheckConnectorUpdate,
    InstallConnectorUpdate(Box<ConnectorReleaseManifest>),
    RollbackConnectorUpdate,
    ResetConnectorToBundled,

    // --- Shutdown Bersih ---
    Shutdown,
}

/// Event dari Tokio Backend Coordinator → UI thread.
#[derive(Debug)]
pub enum UiEvent {
    ActivityLog(ActivityLogEntry),
    SerialMonitorLine {
        timestamp: String,
        direction: &'static str,
        text: String,
        is_error: bool,
    },
    LiveConnectionState {
        running: bool,
        status_label: String,
        room_id: Option<u64>,
    },
    LiveCountersDelta {
        comments: u64,
        likes: u64,
        gifts: u64,
        follows_shares: u64,
        stats: RateLimiterStats,
    },
    SingleLiveCheckResult {
        username: String,
        is_live: bool,
        error: Option<String>,
    },
    DbLiveDetectionDone(LiveDetectionReport),
    UsbBoardsScanned(Vec<BoardInfo>),
    TransportSnapshot(TransportStatusSnapshot),
    DeviceInfoReceived(serde_json::Value),
    WifiScanReceived(Vec<WifiNetworkInfo>),
    RelaysPulledFromEsp32(Vec<RelayConfig>),
    Toast {
        is_error: bool,
        message: String,
    },
    SignatureReport(Box<ApplicationSignatureReport>),
    UpdateCheckDone(Result<UpdateCheckResult, String>),
    UpdateInstallDone(Result<UpdateInstallReport, String>),
    UpdateStatusMessage(String),
}

/// Handle pengirim perintah & penerima event yang dipegang `TrinityStudioApp`.
pub struct BackendBridge {
    cmd_tx: mpsc::UnboundedSender<UiCommand>,
    ev_rx: mpsc::UnboundedReceiver<UiEvent>,
    _runtime: Runtime,
}

impl BackendBridge {
    pub fn start(
        egui_ctx: egui::Context,
        initial_config: AppConfigData,
        streamer_db: Arc<StreamerDatabase>,
    ) -> Result<Self, std::io::Error> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()?;

        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (ev_tx, ev_rx) = mpsc::unbounded_channel();

        runtime.spawn(run_coordinator(
            egui_ctx,
            initial_config,
            streamer_db,
            cmd_rx,
            ev_tx,
        ));

        Ok(Self {
            cmd_tx,
            ev_rx,
            _runtime: runtime,
        })
    }

    pub fn send(&self, cmd: UiCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn drain_events(&mut self) -> Vec<UiEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.ev_rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

struct HotPathEngine {
    config: AppConfigData,
    streak_tracker: GiftStreakTracker,
    rate_limiter: RelayEventRateLimiter,
}

impl HotPathEngine {
    fn new(config: AppConfigData) -> Self {
        let rate_limiter =
            RelayEventRateLimiter::with_defaults(&config.relays, Some(&config.trigger_rules));
        Self {
            config,
            streak_tracker: GiftStreakTracker::default(),
            rate_limiter,
        }
    }

    fn update_config(&mut self, config: AppConfigData) {
        self.rate_limiter
            .sync_rules(&config.relays, Some(&config.trigger_rules));
        self.config = config;
    }
}

fn emit(ev_tx: &mpsc::UnboundedSender<UiEvent>, ctx: &egui::Context, ev: UiEvent) {
    let _ = ev_tx.send(ev);
    ctx.request_repaint();
}

fn emit_log(
    ev_tx: &mpsc::UnboundedSender<UiEvent>,
    ctx: &egui::Context,
    level: LogLevel,
    tag: &'static str,
    message: impl Into<String>,
) {
    emit(
        ev_tx,
        ctx,
        UiEvent::ActivityLog(ActivityLogEntry {
            timestamp: format_time(),
            level,
            tag,
            message: message.into(),
        }),
    );
}

fn build_wifi_config(cfg: &AppConfigData) -> WifiClientConfig {
    WifiClientConfig {
        device_id: cfg.device_id.clone(),
        mdns_hostname: cfg.mdns_hostname.clone(),
        auth_key: cfg.auth_key.clone(),
        announce_port: cfg.announce_port,
        tcp_port: cfg.tcp_port,
        ..WifiClientConfig::default()
    }
}

fn build_tiktok_provider(cfg: &AppConfigData) -> Result<NativeWebcastProvider, String> {
    let storage = ConnectorStoragePaths::default_os();
    let mut proto_cfg = ProtocolConfig::load_from_file(&storage.protocol_config_path)
        .unwrap_or_else(|_| ProtocolConfig::default());
    if !cfg.euler_api_key.trim().is_empty() {
        proto_cfg.sign_api_key = Some(cfg.euler_api_key.trim().to_string());
    }
    NativeWebcastProvider::new(proto_cfg).map_err(|e| e.to_string())
}

async fn run_coordinator(
    ctx: egui::Context,
    initial_config: AppConfigData,
    streamer_db: Arc<StreamerDatabase>,
    mut cmd_rx: mpsc::UnboundedReceiver<UiCommand>,
    ev_tx: mpsc::UnboundedSender<UiEvent>,
) {
    let usb_client = Arc::new(Esp32SerialClient::new(SerialClientConfig::default()));
    let wifi_client = Esp32WifiClient::new(build_wifi_config(&initial_config));
    let transport = Esp32TransportManager::new(
        initial_config.esp32_comm_mode,
        Arc::clone(&usb_client),
        wifi_client.clone(),
    );

    let hot_path = Arc::new(Mutex::new(HotPathEngine::new(initial_config.clone())));
    let mut live_cancel: Option<CancellationToken> = None;
    let mut heartbeat_handle: Option<HeartbeatHandle> = None;

    // Task penerus aliran pesan USB Serial -> UI Serial Monitor + DeviceInfo + Cut Detection
    {
        let mut serial_rx = usb_client.subscribe();
        let ev_tx_ser = ev_tx.clone();
        let ctx_ser = ctx.clone();
        let transport_ser = transport.clone();
        tokio::spawn(async move {
            loop {
                match serial_rx.recv().await {
                    Ok(SerialInboundMessage::Line { raw, parsed }) => {
                        let is_err = matches!(
                            parsed,
                            Esp32SerialEvent::SetRelaysError(_)
                                | Esp32SerialEvent::TestRelayError(_)
                                | Esp32SerialEvent::TriggerRelaysError(_)
                                | Esp32SerialEvent::CommModeError(_)
                                | Esp32SerialEvent::ChangeWifiFailed { .. }
                                | Esp32SerialEvent::WifiError { .. }
                        );
                        emit(
                            &ev_tx_ser,
                            &ctx_ser,
                            UiEvent::SerialMonitorLine {
                                timestamp: format_time(),
                                direction: "RX",
                                text: raw,
                                is_error: is_err,
                            },
                        );
                        match parsed {
                            Esp32SerialEvent::DeviceInfo(val) => {
                                emit(&ev_tx_ser, &ctx_ser, UiEvent::DeviceInfoReceived(val));
                                let snap = transport_ser.status_snapshot().await;
                                emit(&ev_tx_ser, &ctx_ser, UiEvent::TransportSnapshot(snap));
                            }
                            Esp32SerialEvent::WifiScan(nets) => {
                                emit(&ev_tx_ser, &ctx_ser, UiEvent::WifiScanReceived(nets));
                            }
                            Esp32SerialEvent::ChangeWifiOk => {
                                emit(
                                    &ev_tx_ser,
                                    &ctx_ser,
                                    UiEvent::Toast {
                                        is_error: false,
                                        message: "Wi-Fi ESP32 berhasil diubah & disimpan!"
                                            .to_string(),
                                    },
                                );
                            }
                            Esp32SerialEvent::ChangeWifiFailed { reason } => {
                                emit(
                                    &ev_tx_ser,
                                    &ctx_ser,
                                    UiEvent::Toast {
                                        is_error: true,
                                        message: format!(
                                            "Gagal mengganti Wi-Fi ESP32 ({reason}). Rollback ke Wi-Fi lama."
                                        ),
                                    },
                                );
                            }
                            _ => {}
                        }
                    }
                    Ok(SerialInboundMessage::Disconnected { reason }) => {
                        emit_log(&ev_tx_ser, &ctx_ser, LogLevel::Warn, "USB", &reason);
                        emit(
                            &ev_tx_ser,
                            &ctx_ser,
                            UiEvent::Toast {
                                is_error: true,
                                message: reason,
                            },
                        );
                        let snap = transport_ser.status_snapshot().await;
                        emit(&ev_tx_ser, &ctx_ser, UiEvent::TransportSnapshot(snap));
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }

    // Kirim snapshot transport awal + hasil pindai USB perdana
    emit(
        &ev_tx,
        &ctx,
        UiEvent::TransportSnapshot(transport.status_snapshot().await),
    );
    if let Ok(boards) = tokio::task::spawn_blocking(scan_boards)
        .await
        .unwrap_or(Ok(Vec::new()))
    {
        emit(&ev_tx, &ctx, UiEvent::UsbBoardsScanned(boards));
    }

    while let Some(cmd) = cmd_rx.recv().await {
        match cmd {
            UiCommand::SyncRuntimeConfig(new_cfg) => {
                let wifi_cfg = build_wifi_config(&new_cfg);
                wifi_client.configure(wifi_cfg).await;
                let _ = transport.set_mode(new_cfg.esp32_comm_mode).await;
                {
                    let mut hp = hot_path.lock().await;
                    hp.update_config(*new_cfg);
                }
                emit(
                    &ev_tx,
                    &ctx,
                    UiEvent::TransportSnapshot(transport.status_snapshot().await),
                );
            }

            UiCommand::SetCommMode(mode) => {
                let synced = transport.set_mode(mode).await.unwrap_or(false);
                {
                    let mut hp = hot_path.lock().await;
                    hp.config.esp32_comm_mode = mode;
                }
                emit_log(
                    &ev_tx,
                    &ctx,
                    LogLevel::Esp32,
                    "MODE",
                    if synced {
                        format!(
                            "Mode komunikasi ESP32 disinkronkan ke {}.",
                            mode.as_wire_str()
                        )
                    } else {
                        format!("Mode komunikasi lokal diubah ke {}.", mode.as_wire_str())
                    },
                );
                emit(
                    &ev_tx,
                    &ctx,
                    UiEvent::TransportSnapshot(transport.status_snapshot().await),
                );
            }

            UiCommand::CheckSingleLive { username } => {
                let cfg_snap = hot_path.lock().await.config.clone();
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    match build_tiktok_provider(&cfg_snap) {
                        Ok(prov) => match prov.is_live(&username).await {
                            Ok(is_live) => {
                                emit(
                                    &ev_tx_c,
                                    &ctx_c,
                                    UiEvent::SingleLiveCheckResult {
                                        username,
                                        is_live,
                                        error: None,
                                    },
                                );
                            }
                            Err(err) => {
                                emit(
                                    &ev_tx_c,
                                    &ctx_c,
                                    UiEvent::SingleLiveCheckResult {
                                        username,
                                        is_live: false,
                                        error: Some(err.to_string()),
                                    },
                                );
                            }
                        },
                        Err(err) => {
                            emit(
                                &ev_tx_c,
                                &ctx_c,
                                UiEvent::SingleLiveCheckResult {
                                    username,
                                    is_live: false,
                                    error: Some(err),
                                },
                            );
                        }
                    }
                });
            }

            UiCommand::DetectLiveFromDb { usernames } => {
                let cfg_snap = hot_path.lock().await.config.clone();
                let db = Arc::clone(&streamer_db);
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    let Ok(prov) = build_tiktok_provider(&cfg_snap) else {
                        return;
                    };
                    let raw = prov.check_many_live(&usernames).await;
                    let entries: Vec<LiveCheckEntry> = raw
                        .into_iter()
                        .map(|(u, r)| match r {
                            Ok(is_live) => LiveCheckEntry {
                                username: u,
                                is_live,
                                error: None,
                            },
                            Err(e) => LiveCheckEntry {
                                username: u,
                                is_live: false,
                                error: Some(e.to_string()),
                            },
                        })
                        .collect();
                    if let Ok(report) = db.record_live_check_results(entries) {
                        emit(&ev_tx_c, &ctx_c, UiEvent::DbLiveDetectionDone(report));
                    }
                });
            }

            UiCommand::StartLiveMonitor { username } => {
                if let Some(prev) = live_cancel.take() {
                    prev.cancel();
                }
                let cancel = CancellationToken::new();
                live_cancel = Some(cancel.clone());

                let cfg_snap = hot_path.lock().await.config.clone();
                let hp_arc = Arc::clone(&hot_path);
                let transport_c = transport.clone();
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();

                emit(
                    &ev_tx,
                    &ctx,
                    UiEvent::LiveConnectionState {
                        running: true,
                        status_label: format!("Menghubungkan @{username}..."),
                        room_id: None,
                    },
                );
                emit_log(
                    &ev_tx,
                    &ctx,
                    LogLevel::Info,
                    "LIVE",
                    format!("Memulai pemantauan siaran TikTok LIVE untuk '{username}'..."),
                );

                tokio::spawn(async move {
                    let prov = match build_tiktok_provider(&cfg_snap) {
                        Ok(p) => p,
                        Err(err) => {
                            emit_log(&ev_tx_c, &ctx_c, LogLevel::Error, "LIVE", err);
                            emit(
                                &ev_tx_c,
                                &ctx_c,
                                UiEvent::LiveConnectionState {
                                    running: false,
                                    status_label: "Standby".to_string(),
                                    room_id: None,
                                },
                            );
                            return;
                        }
                    };

                    let (tt_tx, mut tt_rx) = mpsc::channel::<TikTokEvent>(256);
                    let cancel_conn = cancel.clone();
                    let user_clone = username.clone();
                    let ev_tx_err = ev_tx_c.clone();
                    let ctx_err = ctx_c.clone();

                    let conn_task = tokio::spawn(async move {
                        if let Err(err) = prov.connect(&user_clone, tt_tx, cancel_conn).await {
                            emit_log(
                                &ev_tx_err,
                                &ctx_err,
                                LogLevel::Error,
                                "LIVE",
                                format!("Koneksi TikTok LIVE gagal: {err}"),
                            );
                        }
                    });

                    while let Some(ev) = tt_rx.recv().await {
                        handle_tiktok_event(ev, &hp_arc, &transport_c, &ev_tx_c, &ctx_c).await;
                    }

                    let _ = conn_task.await;
                    emit(
                        &ev_tx_c,
                        &ctx_c,
                        UiEvent::LiveConnectionState {
                            running: false,
                            status_label: "Standby".to_string(),
                            room_id: None,
                        },
                    );
                });
            }

            UiCommand::StopLiveMonitor => {
                if let Some(prev) = live_cancel.take() {
                    prev.cancel();
                }
                emit(
                    &ev_tx,
                    &ctx,
                    UiEvent::LiveConnectionState {
                        running: false,
                        status_label: "Standby".to_string(),
                        room_id: None,
                    },
                );
                emit_log(
                    &ev_tx,
                    &ctx,
                    LogLevel::Info,
                    "LIVE",
                    "Pemantauan TikTok LIVE dihentikan oleh operator.",
                );
            }

            UiCommand::ScanUsbBoards => {
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    if let Ok(Ok(boards)) = tokio::task::spawn_blocking(scan_boards).await {
                        emit(&ev_tx_c, &ctx_c, UiEvent::UsbBoardsScanned(boards));
                    }
                });
            }

            UiCommand::ConnectUsb { port, baudrate } => {
                let usb_c = Arc::clone(&usb_client);
                let transport_c = transport.clone();
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                let mode = transport.mode().await;
                tokio::spawn(async move {
                    let port_clone = port.clone();
                    let res =
                        tokio::task::spawn_blocking(move || usb_c.connect(&port_clone, baudrate))
                            .await;
                    match res {
                        Ok(Ok(msg)) => {
                            emit_log(&ev_tx_c, &ctx_c, LogLevel::Success, "USB", &msg);
                            let _ = transport_c.usb().request_device_info();
                            let _ = transport_c.set_mode(mode).await;
                            emit(
                                &ev_tx_c,
                                &ctx_c,
                                UiEvent::Toast {
                                    is_error: false,
                                    message: msg,
                                },
                            );
                        }
                        Ok(Err(err)) => {
                            emit_log(&ev_tx_c, &ctx_c, LogLevel::Error, "USB", err.to_string());
                            emit(
                                &ev_tx_c,
                                &ctx_c,
                                UiEvent::Toast {
                                    is_error: true,
                                    message: err.to_string(),
                                },
                            );
                        }
                        Err(err) => {
                            emit_log(&ev_tx_c, &ctx_c, LogLevel::Error, "USB", err.to_string());
                        }
                    }
                    emit(
                        &ev_tx_c,
                        &ctx_c,
                        UiEvent::TransportSnapshot(transport_c.status_snapshot().await),
                    );
                });
            }

            UiCommand::DisconnectUsb => {
                let usb_c = Arc::clone(&usb_client);
                let msg = tokio::task::spawn_blocking(move || usb_c.disconnect())
                    .await
                    .unwrap_or_else(|_| "Koneksi USB ditutup.".to_string());
                emit_log(&ev_tx, &ctx, LogLevel::Info, "USB", &msg);
                emit(
                    &ev_tx,
                    &ctx,
                    UiEvent::TransportSnapshot(transport.status_snapshot().await),
                );
            }

            UiCommand::SendSerialRaw {
                message,
                line_ending,
            } => {
                let res = usb_client.send_raw(&message, line_ending);
                match res {
                    Ok(()) => emit(
                        &ev_tx,
                        &ctx,
                        UiEvent::SerialMonitorLine {
                            timestamp: format_time(),
                            direction: "TX",
                            text: message,
                            is_error: false,
                        },
                    ),
                    Err(err) => emit(
                        &ev_tx,
                        &ctx,
                        UiEvent::SerialMonitorLine {
                            timestamp: format_time(),
                            direction: "ERR",
                            text: err.to_string(),
                            is_error: true,
                        },
                    ),
                }
            }

            UiCommand::ChangeEsp32Wifi { ssid, password } => {
                match usb_client.change_wifi(&ssid, &password) {
                    Ok(msg) => {
                        emit(
                            &ev_tx,
                            &ctx,
                            UiEvent::SerialMonitorLine {
                                timestamp: format_time(),
                                direction: "TX",
                                text: format!("CHANGE_WIFI: {ssid} [SANDI DISEMBUNYIKAN]"),
                                is_error: false,
                            },
                        );
                        emit(
                            &ev_tx,
                            &ctx,
                            UiEvent::Toast {
                                is_error: false,
                                message: msg,
                            },
                        );
                    }
                    Err(err) => emit(
                        &ev_tx,
                        &ctx,
                        UiEvent::Toast {
                            is_error: true,
                            message: err.to_string(),
                        },
                    ),
                }
            }

            UiCommand::ScanEsp32Wifi => {
                if let Err(err) = usb_client.scan_wifi_networks() {
                    emit(
                        &ev_tx,
                        &ctx,
                        UiEvent::Toast {
                            is_error: true,
                            message: err.to_string(),
                        },
                    );
                }
            }

            UiCommand::RequestEsp32Info => {
                if let Err(err) = usb_client.request_device_info() {
                    emit(
                        &ev_tx,
                        &ctx,
                        UiEvent::Toast {
                            is_error: true,
                            message: err.to_string(),
                        },
                    );
                }
            }

            UiCommand::PingEsp32Usb => {
                if let Err(err) = usb_client.ping_fire() {
                    emit(
                        &ev_tx,
                        &ctx,
                        UiEvent::Toast {
                            is_error: true,
                            message: err.to_string(),
                        },
                    );
                }
            }

            UiCommand::RestartEsp32Usb => {
                if let Err(err) = usb_client.restart_device() {
                    emit(
                        &ev_tx,
                        &ctx,
                        UiEvent::Toast {
                            is_error: true,
                            message: err.to_string(),
                        },
                    );
                }
            }

            UiCommand::DiscoverAndConnectWifi => {
                if let Some(prev) = heartbeat_handle.take() {
                    prev.stop().await;
                }
                let hb_interval = hot_path.lock().await.config.heartbeat_interval.max(1.0);
                let wifi_c = wifi_client.clone();
                let transport_c = transport.clone();
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();

                emit_log(
                    &ev_tx,
                    &ctx,
                    LogLevel::Esp32,
                    "WIFI",
                    "Mencari ESP32 melalui mDNS & UDP Broadcast...",
                );
                match wifi_c.discover_and_connect().await {
                    Ok(()) => {
                        emit_log(
                            &ev_tx_c,
                            &ctx_c,
                            LogLevel::Success,
                            "WIFI",
                            "Terhubung ke ESP32 melalui Wi-Fi TCP!",
                        );
                        heartbeat_handle = Some(spawn_wifi_heartbeat(
                            wifi_c,
                            transport_c.clone(),
                            hb_interval,
                            ev_tx_c.clone(),
                            ctx_c.clone(),
                        ));
                    }
                    Err(err) => {
                        emit_log(&ev_tx_c, &ctx_c, LogLevel::Error, "WIFI", err.to_string());
                        emit(
                            &ev_tx_c,
                            &ctx_c,
                            UiEvent::Toast {
                                is_error: true,
                                message: err.to_string(),
                            },
                        );
                    }
                }
                emit(
                    &ev_tx,
                    &ctx,
                    UiEvent::TransportSnapshot(transport.status_snapshot().await),
                );
            }

            UiCommand::ConnectWifiManual { ip, port } => {
                if let Some(prev) = heartbeat_handle.take() {
                    prev.stop().await;
                }
                let hb_interval = hot_path.lock().await.config.heartbeat_interval.max(1.0);
                let wifi_c = wifi_client.clone();
                match wifi_c.connect_tcp(&ip, Some(port), None).await {
                    Ok(()) => {
                        emit_log(
                            &ev_tx,
                            &ctx,
                            LogLevel::Success,
                            "WIFI",
                            format!("Terhubung manual ke ESP32 {ip}:{port}"),
                        );
                        heartbeat_handle = Some(spawn_wifi_heartbeat(
                            wifi_c,
                            transport.clone(),
                            hb_interval,
                            ev_tx.clone(),
                            ctx.clone(),
                        ));
                    }
                    Err(err) => {
                        emit_log(&ev_tx, &ctx, LogLevel::Error, "WIFI", err.to_string());
                        emit(
                            &ev_tx,
                            &ctx,
                            UiEvent::Toast {
                                is_error: true,
                                message: err.to_string(),
                            },
                        );
                    }
                }
                emit(
                    &ev_tx,
                    &ctx,
                    UiEvent::TransportSnapshot(transport.status_snapshot().await),
                );
            }

            UiCommand::DisconnectWifi => {
                if let Some(prev) = heartbeat_handle.take() {
                    prev.stop().await;
                }
                wifi_client.disconnect(false, None).await;
                emit_log(
                    &ev_tx,
                    &ctx,
                    LogLevel::Info,
                    "WIFI",
                    "Koneksi Wi-Fi ESP32 ditutup.",
                );
                emit(
                    &ev_tx,
                    &ctx,
                    UiEvent::TransportSnapshot(transport.status_snapshot().await),
                );
            }

            UiCommand::PushRelaysToEsp32(relays) => {
                let transport_c = transport.clone();
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    match transport_c.set_relays(&relays).await {
                        Ok((route, _)) => {
                            let msg = format!(
                                "{} channel output tersimpan & tersinkron via {}.",
                                relays.len(),
                                route.label()
                            );
                            emit_log(&ev_tx_c, &ctx_c, LogLevel::Success, "RELAY", &msg);
                            emit(
                                &ev_tx_c,
                                &ctx_c,
                                UiEvent::Toast {
                                    is_error: false,
                                    message: msg,
                                },
                            );
                        }
                        Err(err) => {
                            emit_log(&ev_tx_c, &ctx_c, LogLevel::Error, "RELAY", err.to_string());
                            emit(
                                &ev_tx_c,
                                &ctx_c,
                                UiEvent::Toast {
                                    is_error: true,
                                    message: err.to_string(),
                                },
                            );
                        }
                    }
                });
            }

            UiCommand::PullRelaysFromEsp32 => {
                let transport_c = transport.clone();
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    match transport_c.get_relays().await {
                        Ok((route, relays)) => {
                            let msg = format!(
                                "Berhasil membaca {} channel dari ESP32 ({}).",
                                relays.len(),
                                route.label()
                            );
                            emit_log(&ev_tx_c, &ctx_c, LogLevel::Success, "RELAY", &msg);
                            emit(&ev_tx_c, &ctx_c, UiEvent::RelaysPulledFromEsp32(relays));
                            emit(
                                &ev_tx_c,
                                &ctx_c,
                                UiEvent::Toast {
                                    is_error: false,
                                    message: msg,
                                },
                            );
                        }
                        Err(err) => emit(
                            &ev_tx_c,
                            &ctx_c,
                            UiEvent::Toast {
                                is_error: true,
                                message: err.to_string(),
                            },
                        ),
                    }
                });
            }

            UiCommand::TestSingleRelay {
                pin,
                active_low,
                duration_ms,
            } => {
                let transport_c = transport.clone();
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    match transport_c.test_relay(pin, active_low, duration_ms).await {
                        Ok((route, _)) => emit(
                            &ev_tx_c,
                            &ctx_c,
                            UiEvent::Toast {
                                is_error: false,
                                message: format!(
                                    "Test GPIO {pin} ({duration_ms} ms) aktif via {}.",
                                    route.label()
                                ),
                            },
                        ),
                        Err(err) => emit(
                            &ev_tx_c,
                            &ctx_c,
                            UiEvent::Toast {
                                is_error: true,
                                message: err.to_string(),
                            },
                        ),
                    }
                });
            }

            UiCommand::TriggerRelaysManual {
                target_ids,
                duration_ms,
                force,
            } => {
                let transport_c = transport.clone();
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    match transport_c
                        .trigger_relays(&target_ids, duration_ms, force)
                        .await
                    {
                        Ok((route, _)) => emit(
                            &ev_tx_c,
                            &ctx_c,
                            UiEvent::Toast {
                                is_error: false,
                                message: format!(
                                    "Kombo [{}] diaktifkan via {}.",
                                    target_ids.join(", "),
                                    route.label()
                                ),
                            },
                        ),
                        Err(err) => emit(
                            &ev_tx_c,
                            &ctx_c,
                            UiEvent::Toast {
                                is_error: true,
                                message: err.to_string(),
                            },
                        ),
                    }
                });
            }

            UiCommand::StopAllRelays => {
                let transport_c = transport.clone();
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    match transport_c.stop_all_relays().await {
                        Ok(route) => {
                            let msg = format!(
                                "STOP DARURAT: Seluruh aktuator dimatikan via {}!",
                                route.label()
                            );
                            emit_log(&ev_tx_c, &ctx_c, LogLevel::Warn, "STOP", &msg);
                            emit(
                                &ev_tx_c,
                                &ctx_c,
                                UiEvent::Toast {
                                    is_error: false,
                                    message: msg,
                                },
                            );
                        }
                        Err(err) => emit(
                            &ev_tx_c,
                            &ctx_c,
                            UiEvent::Toast {
                                is_error: true,
                                message: err.to_string(),
                            },
                        ),
                    }
                });
            }

            UiCommand::VerifySignature => {
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    let report = tokio::task::spawn_blocking(|| {
                        let base = resolve_app_base_dir();
                        let cer = base.join("certs").join("qhiran_codesign.cer");
                        let manifest = base.join("certs").join("author_signature.json");
                        verify_application_signature_with_embedded_cer(
                            EMBEDDED_QHIRAN_CER,
                            &cer,
                            &manifest,
                            Some(&base),
                            None,
                        )
                    })
                    .await;
                    if let Ok(rep) = report {
                        emit(&ev_tx_c, &ctx_c, UiEvent::SignatureReport(Box::new(rep)));
                    }
                });
            }

            UiCommand::CheckConnectorUpdate => {
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    let manifest_url = resolve_release_manifest_url();
                    let res = match ConnectorUpdater::new(
                        ConnectorStoragePaths::default_os(),
                        EMBEDDED_QHIRAN_CER,
                        manifest_url,
                    ) {
                        Ok(upd) => {
                            let current = upd.installed_state().map_or_else(
                                || env!("CARGO_PKG_VERSION").to_string(),
                                |s| s.version,
                            );
                            upd.check_for_update(&current)
                                .await
                                .map_err(|e| e.to_string())
                        }
                        Err(err) => Err(err.to_string()),
                    };
                    emit(&ev_tx_c, &ctx_c, UiEvent::UpdateCheckDone(res));
                });
            }

            UiCommand::InstallConnectorUpdate(manifest) => {
                let ev_tx_c = ev_tx.clone();
                let ctx_c = ctx.clone();
                tokio::spawn(async move {
                    let manifest_url = resolve_release_manifest_url();
                    let res = match ConnectorUpdater::new(
                        ConnectorStoragePaths::default_os(),
                        EMBEDDED_QHIRAN_CER,
                        manifest_url,
                    ) {
                        Ok(upd) => upd
                            .download_and_install(&manifest, true)
                            .await
                            .map_err(|e| e.to_string()),
                        Err(err) => Err(err.to_string()),
                    };
                    emit(&ev_tx_c, &ctx_c, UiEvent::UpdateInstallDone(res));
                });
            }

            UiCommand::RollbackConnectorUpdate => {
                let msg = match ConnectorUpdater::new(
                    ConnectorStoragePaths::default_os(),
                    EMBEDDED_QHIRAN_CER,
                    resolve_release_manifest_url(),
                )
                .and_then(|u| u.rollback())
                {
                    Ok(true) => {
                        "Berhasil memulihkan konektor ke versi cadangan sebelumnya.".to_string()
                    }
                    Ok(false) => "Tidak ditemukan versi cadangan konektor sebelumnya.".to_string(),
                    Err(err) => format!("Gagal melakukan rollback: {err}"),
                };
                emit(&ev_tx, &ctx, UiEvent::UpdateStatusMessage(msg));
            }

            UiCommand::ResetConnectorToBundled => {
                let msg = match ConnectorUpdater::new(
                    ConnectorStoragePaths::default_os(),
                    EMBEDDED_QHIRAN_CER,
                    resolve_release_manifest_url(),
                )
                .and_then(|u| u.reset_to_bundled())
                {
                    Ok(()) => "Konektor & konfigurasi protokol dikembalikan ke bawaan aplikasi."
                        .to_string(),
                    Err(err) => format!("Gagal mereset konektor: {err}"),
                };
                emit(&ev_tx, &ctx, UiEvent::UpdateStatusMessage(msg));
            }

            UiCommand::Shutdown => {
                if let Some(prev) = live_cancel.take() {
                    prev.cancel();
                }
                if let Some(prev) = heartbeat_handle.take() {
                    prev.stop().await;
                }
                transport.disconnect_all().await;
                break;
            }
        }
    }
}

fn spawn_wifi_heartbeat(
    wifi: Esp32WifiClient,
    transport: Esp32TransportManager,
    interval_secs: f64,
    ev_tx: mpsc::UnboundedSender<UiEvent>,
    ctx: egui::Context,
) -> HeartbeatHandle {
    let (hb_tx, mut hb_rx) = mpsc::channel::<HeartbeatEvent>(32);
    let handle = HeartbeatHandle::start_wifi(
        wifi,
        HeartbeatConfig {
            interval: Duration::from_secs_f64(interval_secs.clamp(1.0, 30.0)),
            ..HeartbeatConfig::default()
        },
        hb_tx,
    );
    tokio::spawn(async move {
        while let Some(ev) = hb_rx.recv().await {
            match ev {
                HeartbeatEvent::Telemetry(_) => {
                    emit(
                        &ev_tx,
                        &ctx,
                        UiEvent::TransportSnapshot(transport.status_snapshot().await),
                    );
                }
                HeartbeatEvent::CutDetected { reason } => {
                    emit_log(&ev_tx, &ctx, LogLevel::Warn, "WIFI", &reason);
                    emit(
                        &ev_tx,
                        &ctx,
                        UiEvent::Toast {
                            is_error: true,
                            message: reason,
                        },
                    );
                    emit(
                        &ev_tx,
                        &ctx,
                        UiEvent::TransportSnapshot(transport.status_snapshot().await),
                    );
                }
            }
        }
    });
    handle
}

async fn handle_tiktok_event(
    ev: TikTokEvent,
    hp_arc: &Arc<Mutex<HotPathEngine>>,
    transport: &Esp32TransportManager,
    ev_tx: &mpsc::UnboundedSender<UiEvent>,
    ctx: &egui::Context,
) {
    match ev {
        TikTokEvent::Connected { unique_id, room_id } => {
            emit(
                ev_tx,
                ctx,
                UiEvent::LiveConnectionState {
                    running: true,
                    status_label: format!("LIVE · @{unique_id}"),
                    room_id: Some(room_id),
                },
            );
            emit_log(
                ev_tx,
                ctx,
                LogLevel::Success,
                "LIVE",
                format!("Terhubung ke siaran @{unique_id} (Room {room_id})."),
            );
        }
        TikTokEvent::Comment { user, comment } => {
            emit_log(
                ev_tx,
                ctx,
                LogLevel::Comment,
                "CHAT",
                format!("{user}: {comment}"),
            );
            let stats = evaluate_and_dispatch(
                hp_arc,
                transport,
                EventType::Comment,
                1,
                &user,
                "",
                ev_tx,
                ctx,
            )
            .await;
            emit(
                ev_tx,
                ctx,
                UiEvent::LiveCountersDelta {
                    comments: 1,
                    likes: 0,
                    gifts: 0,
                    follows_shares: 0,
                    stats,
                },
            );
        }
        TikTokEvent::Like { user, count } => {
            let safe_count = count.max(1);
            emit_log(
                ev_tx,
                ctx,
                LogLevel::Like,
                "LIKE",
                format!("{user} mengirim +{safe_count} Tap-Tap Like"),
            );
            let stats = evaluate_and_dispatch(
                hp_arc,
                transport,
                EventType::Like,
                safe_count,
                &user,
                "",
                ev_tx,
                ctx,
            )
            .await;
            emit(
                ev_tx,
                ctx,
                UiEvent::LiveCountersDelta {
                    comments: 0,
                    likes: u64::from(safe_count),
                    gifts: 0,
                    follows_shares: 0,
                    stats,
                },
            );
        }
        TikTokEvent::Gift {
            user,
            gift_id,
            gift_name,
            diamond_count,
            repeat_count,
            streaking,
            group_id,
        } => {
            let processed = {
                let mut hp = hp_arc.lock().await;
                let mode: GiftStreakMode = hp.config.gift_streak_mode;
                let input = GiftInput::new(
                    user.clone(),
                    gift_id.to_string(),
                    gift_name.clone(),
                    diamond_count,
                    repeat_count,
                    streaking,
                )
                .with_group_id(group_id.to_string())
                .with_mode(mode);
                hp.streak_tracker.process_gift_now(&input)
            };

            let Some(gift) = processed else {
                return;
            };
            emit_log(
                ev_tx,
                ctx,
                LogLevel::Gift,
                "GIFT",
                format!(
                    "{user} mengirim {} x{} ({} Koin)",
                    gift.gift_name, gift.repeat_count, gift.coins
                ),
            );
            let stats = evaluate_and_dispatch(
                hp_arc,
                transport,
                EventType::Gift,
                gift.coins,
                &user,
                &gift.gift_name,
                ev_tx,
                ctx,
            )
            .await;
            emit(
                ev_tx,
                ctx,
                UiEvent::LiveCountersDelta {
                    comments: 0,
                    likes: 0,
                    gifts: u64::from(gift.repeat_count),
                    follows_shares: 0,
                    stats,
                },
            );
        }
        TikTokEvent::Follow { user } => {
            emit_log(
                ev_tx,
                ctx,
                LogLevel::Follow,
                "FOLLOW",
                format!("{user} mulai mengikuti siaran"),
            );
            let stats = evaluate_and_dispatch(
                hp_arc,
                transport,
                EventType::Follow,
                1,
                &user,
                "",
                ev_tx,
                ctx,
            )
            .await;
            emit(
                ev_tx,
                ctx,
                UiEvent::LiveCountersDelta {
                    comments: 0,
                    likes: 0,
                    gifts: 0,
                    follows_shares: 1,
                    stats,
                },
            );
        }
        TikTokEvent::Share { user } => {
            emit_log(
                ev_tx,
                ctx,
                LogLevel::Share,
                "SHARE",
                format!("{user} membagikan siaran LIVE"),
            );
            let stats = evaluate_and_dispatch(
                hp_arc,
                transport,
                EventType::Share,
                1,
                &user,
                "",
                ev_tx,
                ctx,
            )
            .await;
            emit(
                ev_tx,
                ctx,
                UiEvent::LiveCountersDelta {
                    comments: 0,
                    likes: 0,
                    gifts: 0,
                    follows_shares: 1,
                    stats,
                },
            );
        }
        TikTokEvent::StreamPaused => {
            emit_log(
                ev_tx,
                ctx,
                LogLevel::Warn,
                "LIVE",
                "Siaran dijeda sementara oleh host.",
            );
        }
        TikTokEvent::StreamUnpaused => {
            emit_log(
                ev_tx,
                ctx,
                LogLevel::Info,
                "LIVE",
                "Siaran dilanjutkan kembali.",
            );
        }
        TikTokEvent::StreamEnded => {
            emit_log(
                ev_tx,
                ctx,
                LogLevel::Warn,
                "LIVE",
                "Siaran LIVE telah berakhir.",
            );
        }
        TikTokEvent::Disconnected { reason } => {
            emit_log(
                ev_tx,
                ctx,
                LogLevel::Info,
                "LIVE",
                format!("Sesi Webcast selesai: {reason}"),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn evaluate_and_dispatch(
    hp_arc: &Arc<Mutex<HotPathEngine>>,
    transport: &Esp32TransportManager,
    event_type: EventType,
    value: u32,
    user: &str,
    gift_name: &str,
    ev_tx: &mpsc::UnboundedSender<UiEvent>,
    ctx: &egui::Context,
) -> RateLimiterStats {
    let (allowed, eval, stats) = {
        let mut hp = hp_arc.lock().await;
        let fwd = &hp.config.forward_events;
        let enabled = match event_type {
            EventType::Comment => fwd.comment,
            EventType::Like => fwd.like,
            EventType::Gift => fwd.gift,
            EventType::Follow => fwd.follow,
            EventType::Share => fwd.share,
        };
        if !enabled {
            return hp.rate_limiter.get_stats();
        }
        let eval = hp
            .rate_limiter
            .should_forward_now(event_type, value, gift_name);
        (true, eval, hp.rate_limiter.get_stats())
    };

    if !allowed || !eval.should_forward {
        return stats;
    }

    if !transport.is_connected().await {
        return stats;
    }

    for dispatch in &eval.dispatches {
        let send_res = if !dispatch.ids.is_empty() {
            transport
                .send_trigger_relays(&dispatch.ids, dispatch.duration_ms, false)
                .await
        } else {
            transport.send_event(event_type, value, user).await
        };
        match send_res {
            Ok(ActiveTransport::UsbDirect) => emit_log(
                ev_tx,
                ctx,
                LogLevel::Esp32,
                "USB",
                format!(
                    "[{}] -> {}",
                    dispatch.rule_name,
                    dispatch.relay_names.join(", ")
                ),
            ),
            Ok(ActiveTransport::WifiTcp) => emit_log(
                ev_tx,
                ctx,
                LogLevel::Esp32,
                "WIFI",
                format!(
                    "[{}] -> {}",
                    dispatch.rule_name,
                    dispatch.relay_names.join(", ")
                ),
            ),
            Ok(ActiveTransport::None) => {}
            Err(err) => emit_log(
                ev_tx,
                ctx,
                LogLevel::Error,
                "ESP32",
                format!("Gagal meneruskan ke ESP32: {err}"),
            ),
        }
    }

    stats
}

fn resolve_app_base_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("certs").is_dir() {
                return dir.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}
