//! Watchdog Heartbeat asinkron (`PING`/`PONG`) & Cut Detection untuk koneksi ESP32 Wi-Fi TCP.

use std::time::Duration;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::wifi_client::{Esp32Telemetry, Esp32WifiClient};

pub const DEFAULT_HEARTBEAT_INTERVAL_SECS: u64 = 3;
pub const DEFAULT_HEARTBEAT_TIMEOUT_SECS: u64 = 2;
pub const DEFAULT_MAX_MISSED_HEARTBEATS: u32 = 2;

/// Parameter konfigurasi watchdog heartbeat.
#[derive(Debug, Clone, Copy)]
pub struct HeartbeatConfig {
    pub interval: Duration,
    pub timeout: Duration,
    pub max_missed: u32,
}

impl Default for HeartbeatConfig {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(DEFAULT_HEARTBEAT_INTERVAL_SECS),
            timeout: Duration::from_secs(DEFAULT_HEARTBEAT_TIMEOUT_SECS),
            max_missed: DEFAULT_MAX_MISSED_HEARTBEATS,
        }
    }
}

/// Event yang dikirim oleh watchdog heartbeat ke layer aplikasi/UI.
#[derive(Debug, Clone)]
pub enum HeartbeatEvent {
    Telemetry(Esp32Telemetry),
    CutDetected { reason: String },
}

/// Handle penghenti watchdog heartbeat yang aman (structured concurrency via [`CancellationToken`]).
pub struct HeartbeatHandle {
    cancel: CancellationToken,
    task: Option<JoinHandle<()>>,
}

impl HeartbeatHandle {
    /// Memulai watchdog heartbeat untuk [`Esp32WifiClient`].
    pub fn start_wifi(
        client: Esp32WifiClient,
        config: HeartbeatConfig,
        events_tx: mpsc::Sender<HeartbeatEvent>,
    ) -> Self {
        let cancel = CancellationToken::new();
        let child_cancel = cancel.clone();

        let task = tokio::spawn(async move {
            let mut missed: u32 = 0;

            loop {
                tokio::select! {
                    () = child_cancel.cancelled() => {
                        return;
                    }
                    () = tokio::time::sleep(config.interval) => {}
                }

                if !client.is_connected().await {
                    return;
                }

                match client.ping(config.timeout).await {
                    Ok(telemetry) => {
                        missed = 0;
                        let _ = events_tx.send(HeartbeatEvent::Telemetry(telemetry)).await;
                    }
                    Err((fatal, err_msg)) => {
                        missed = missed.saturating_add(1);
                        if fatal || missed >= config.max_missed.max(1) {
                            let reason = format!("Koneksi ESP32 terputus ({err_msg}).");
                            client.disconnect(true, Some(&reason)).await;
                            let _ = events_tx.send(HeartbeatEvent::CutDetected { reason }).await;
                            return;
                        }
                    }
                }
            }
        });

        Self {
            cancel,
            task: Some(task),
        }
    }

    /// Membatalkan dan menunggu watchdog berhenti dengan bersih.
    pub async fn stop(mut self) {
        self.cancel.cancel();
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }

    /// Membatalkan watchdog secara non-blocking (mis. saat `Drop`).
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

impl Drop for HeartbeatHandle {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
