//! Unified [`Esp32TransportManager`] — implementasi **ADR-005 Smart Hybrid**:
//! merutekan seluruh event TikTok LIVE & perintah relay secara mulus melalui:
//! - **`USB_DIRECT` (Default):** USB Serial 100% langsung (radio Wi-Fi ESP32 OFF, latensi < 2 ms)
//! - **`WIFI_ONLY`:** Wi-Fi TCP nirkabel (kompatibel penuh v2.0 & v3.0)
//! - **`HYBRID_FAILOVER`:** USB utama + otomatis berpindah ke Wi-Fi TCP < 1 ms bila kabel USB terputus!

use std::sync::Arc;

use iot_core::{Esp32CommMode, EventType, RelayConfig};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use tracing::{info, warn};

use crate::error::Esp32Error;
use crate::serial_client::{Esp32SerialClient, UsbTelemetry};
use crate::wifi_client::{Esp32Telemetry, Esp32WifiClient};

/// Jalur fisik yang sedang melayani lalu lintas perintah ESP32.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActiveTransport {
    None,
    UsbDirect,
    WifiTcp,
}

impl ActiveTransport {
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "Tidak Terhubung",
            Self::UsbDirect => "USB Wired Direct",
            Self::WifiTcp => "Wi-Fi Wireless",
        }
    }
}

/// Ringkasan terpadu status komunikasi ESP32 untuk header UI & diagnostik.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportStatusSnapshot {
    pub configured_mode: Esp32CommMode,
    pub active_transport: ActiveTransport,
    pub usb: UsbTelemetry,
    pub wifi: Esp32Telemetry,
}

/// Pengelola transport terpadu USB Serial + Wi-Fi TCP + Hybrid Auto-Failover.
#[derive(Clone)]
pub struct Esp32TransportManager {
    mode: Arc<RwLock<Esp32CommMode>>,
    usb: Arc<Esp32SerialClient>,
    wifi: Esp32WifiClient,
}

impl Esp32TransportManager {
    pub fn new(mode: Esp32CommMode, usb: Arc<Esp32SerialClient>, wifi: Esp32WifiClient) -> Self {
        Self {
            mode: Arc::new(RwLock::new(mode)),
            usb,
            wifi,
        }
    }

    pub fn usb(&self) -> &Arc<Esp32SerialClient> {
        &self.usb
    }

    pub fn wifi(&self) -> &Esp32WifiClient {
        &self.wifi
    }

    pub async fn mode(&self) -> Esp32CommMode {
        *self.mode.read().await
    }

    /// Mengubah mode transport lokal sekaligus menyinkronkan ke firmware ESP32 v3.0 bila terhubung.
    /// Jika firmware v2.0 menolak `SET_COMM_MODE`, mode lokal tetap diperbarui tanpa error fatal.
    pub async fn set_mode(&self, new_mode: Esp32CommMode) -> Result<bool, Esp32Error> {
        {
            let mut guard = self.mode.write().await;
            *guard = new_mode;
        }

        let mut firmware_synced = false;
        if self.usb.is_connected() {
            match self.usb.set_comm_mode(new_mode).await {
                Ok(_) => firmware_synced = true,
                Err(err) => {
                    warn!(error = %err, "Sinkronisasi SET_COMM_MODE via USB dilewati (kemungkinan firmware v2.0)");
                }
            }
        } else if self.wifi.is_connected().await {
            match self.wifi.set_comm_mode(new_mode).await {
                Ok(_) => firmware_synced = true,
                Err(err) => {
                    warn!(error = %err, "Sinkronisasi SET_COMM_MODE via Wi-Fi dilewati (kemungkinan firmware v2.0)");
                }
            }
        }

        info!(
            mode = new_mode.as_wire_str(),
            firmware_synced, "Mode transport ESP32 diperbarui"
        );
        Ok(firmware_synced)
    }

    /// Menentukan jalur aktif saat ini berdasarkan mode dan ketersediaan koneksi.
    pub async fn active_transport(&self) -> ActiveTransport {
        let mode = self.mode().await;
        let usb_up = self.usb.is_connected();
        let wifi_up = self.wifi.is_connected().await;

        match mode {
            Esp32CommMode::UsbDirect => {
                if usb_up {
                    ActiveTransport::UsbDirect
                } else {
                    ActiveTransport::None
                }
            }
            Esp32CommMode::WifiOnly => {
                if wifi_up {
                    ActiveTransport::WifiTcp
                } else {
                    ActiveTransport::None
                }
            }
            Esp32CommMode::HybridFailover => {
                if usb_up {
                    ActiveTransport::UsbDirect
                } else if wifi_up {
                    ActiveTransport::WifiTcp
                } else {
                    ActiveTransport::None
                }
            }
        }
    }

    pub async fn is_connected(&self) -> bool {
        self.active_transport().await != ActiveTransport::None
    }

    pub async fn status_snapshot(&self) -> TransportStatusSnapshot {
        TransportStatusSnapshot {
            configured_mode: self.mode().await,
            active_transport: self.active_transport().await,
            usb: self.usb.telemetry(),
            wifi: self.wifi.telemetry().await,
        }
    }

    // =====================================================
    // ROUTING PERINTAH DENGAN HYBRID AUTO-FAILOVER
    // =====================================================

    /// Mengirim event TikTok LIVE terstruktur melalui jalur aktif (otomatis failover pada mode Hybrid).
    pub async fn send_event(
        &self,
        event_type: EventType,
        value: u32,
        user: &str,
    ) -> Result<ActiveTransport, Esp32Error> {
        let mode = self.mode().await;
        match mode {
            Esp32CommMode::UsbDirect => {
                self.usb.send_event(event_type, value, user)?;
                Ok(ActiveTransport::UsbDirect)
            }
            Esp32CommMode::WifiOnly => {
                self.wifi.send_event(event_type, value, user).await?;
                Ok(ActiveTransport::WifiTcp)
            }
            Esp32CommMode::HybridFailover => {
                if self.usb.is_connected() {
                    if self.usb.send_event(event_type, value, user).is_ok() {
                        return Ok(ActiveTransport::UsbDirect);
                    }
                    warn!("Pengiriman event via USB gagal; melakukan auto-failover ke Wi-Fi TCP");
                }
                if self.wifi.is_connected().await {
                    self.wifi.send_event(event_type, value, user).await?;
                    return Ok(ActiveTransport::WifiTcp);
                }
                Err(Esp32Error::NotConnected(
                    "Baik jalur USB maupun Wi-Fi tidak terhubung.".to_string(),
                ))
            }
        }
    }

    /// Mengirim pemicu kombo/relay fire-and-forget (jalur panas TikTok LIVE).
    pub async fn send_trigger_relays(
        &self,
        target_ids: &[String],
        duration_ms: u32,
        force: bool,
    ) -> Result<ActiveTransport, Esp32Error> {
        let mode = self.mode().await;
        match mode {
            Esp32CommMode::UsbDirect => {
                self.usb
                    .send_trigger_relays(target_ids, duration_ms, force)?;
                Ok(ActiveTransport::UsbDirect)
            }
            Esp32CommMode::WifiOnly => {
                self.wifi
                    .send_trigger_relays(target_ids, duration_ms, force)
                    .await?;
                Ok(ActiveTransport::WifiTcp)
            }
            Esp32CommMode::HybridFailover => {
                if self.usb.is_connected() {
                    if self
                        .usb
                        .send_trigger_relays(target_ids, duration_ms, force)
                        .is_ok()
                    {
                        return Ok(ActiveTransport::UsbDirect);
                    }
                    warn!("Trigger relay via USB gagal; melakukan auto-failover ke Wi-Fi TCP");
                }
                if self.wifi.is_connected().await {
                    self.wifi
                        .send_trigger_relays(target_ids, duration_ms, force)
                        .await?;
                    return Ok(ActiveTransport::WifiTcp);
                }
                Err(Esp32Error::NotConnected(
                    "Baik jalur USB maupun Wi-Fi tidak terhubung.".to_string(),
                ))
            }
        }
    }

    /// Menyimpan konfigurasi daftar relay ke ESP32 melalui jalur aktif (dengan failover Hybrid).
    pub async fn set_relays(
        &self,
        relays: &[RelayConfig],
    ) -> Result<(ActiveTransport, serde_json::Value), Esp32Error> {
        match self.active_transport().await {
            ActiveTransport::UsbDirect => {
                let res = self.usb.set_relays(relays).await;
                match res {
                    Ok(v) => Ok((ActiveTransport::UsbDirect, v)),
                    Err(err)
                        if self.mode().await == Esp32CommMode::HybridFailover
                            && self.wifi.is_connected().await =>
                    {
                        warn!(error = %err, "SET_RELAYS USB gagal; mencoba failover Wi-Fi");
                        let v = self.wifi.set_relays(relays).await?;
                        Ok((ActiveTransport::WifiTcp, v))
                    }
                    Err(err) => Err(err),
                }
            }
            ActiveTransport::WifiTcp => {
                let v = self.wifi.set_relays(relays).await?;
                Ok((ActiveTransport::WifiTcp, v))
            }
            ActiveTransport::None => Err(Esp32Error::NotConnected(
                "Hubungkan ESP32 melalui USB atau Wi-Fi terlebih dahulu.".to_string(),
            )),
        }
    }

    /// Membaca daftar relay tersimpan di ESP32 melalui jalur aktif.
    pub async fn get_relays(&self) -> Result<(ActiveTransport, Vec<RelayConfig>), Esp32Error> {
        match self.active_transport().await {
            ActiveTransport::UsbDirect => {
                let relays = self.usb.get_relays().await?;
                Ok((ActiveTransport::UsbDirect, relays))
            }
            ActiveTransport::WifiTcp => {
                let relays = self.wifi.get_relays().await?;
                Ok((ActiveTransport::WifiTcp, relays))
            }
            ActiveTransport::None => Err(Esp32Error::NotConnected(
                "Hubungkan ESP32 melalui USB atau Wi-Fi terlebih dahulu.".to_string(),
            )),
        }
    }

    /// Menguji nyala 1 relay melalui jalur aktif.
    pub async fn test_relay(
        &self,
        pin: i32,
        active_low: bool,
        duration_ms: u32,
    ) -> Result<(ActiveTransport, serde_json::Value), Esp32Error> {
        match self.active_transport().await {
            ActiveTransport::UsbDirect => {
                let v = self.usb.test_relay(pin, active_low, duration_ms).await?;
                Ok((ActiveTransport::UsbDirect, v))
            }
            ActiveTransport::WifiTcp => {
                let v = self.wifi.test_relay(pin, active_low, duration_ms).await?;
                Ok((ActiveTransport::WifiTcp, v))
            }
            ActiveTransport::None => Err(Esp32Error::NotConnected(
                "Hubungkan ESP32 melalui USB atau Wi-Fi terlebih dahulu.".to_string(),
            )),
        }
    }

    /// Memicu 1/multi/ALL relay dengan konfirmasi melalui jalur aktif.
    pub async fn trigger_relays(
        &self,
        target_ids: &[String],
        duration_ms: u32,
        force: bool,
    ) -> Result<(ActiveTransport, serde_json::Value), Esp32Error> {
        match self.active_transport().await {
            ActiveTransport::UsbDirect => {
                let v = self
                    .usb
                    .trigger_relays(target_ids, duration_ms, force)
                    .await?;
                Ok((ActiveTransport::UsbDirect, v))
            }
            ActiveTransport::WifiTcp => {
                let v = self
                    .wifi
                    .trigger_relays(target_ids, duration_ms, force)
                    .await?;
                Ok((ActiveTransport::WifiTcp, v))
            }
            ActiveTransport::None => Err(Esp32Error::NotConnected(
                "Hubungkan ESP32 melalui USB atau Wi-Fi terlebih dahulu.".to_string(),
            )),
        }
    }

    /// Stop Darurat: mematikan seluruh relay via jalur aktif (pada mode Hybrid mencoba keduanya demi keamanan!).
    pub async fn stop_all_relays(&self) -> Result<ActiveTransport, Esp32Error> {
        match self.mode().await {
            Esp32CommMode::UsbDirect => {
                let _ = self.usb.stop_all_relays().await?;
                Ok(ActiveTransport::UsbDirect)
            }
            Esp32CommMode::WifiOnly => {
                let _ = self.wifi.stop_all_relays().await?;
                Ok(ActiveTransport::WifiTcp)
            }
            Esp32CommMode::HybridFailover => {
                if self.usb.is_connected() && self.usb.stop_all_relays().await.is_ok() {
                    return Ok(ActiveTransport::UsbDirect);
                }
                if self.wifi.is_connected().await && self.wifi.stop_all_relays().await.is_ok() {
                    return Ok(ActiveTransport::WifiTcp);
                }
                Err(Esp32Error::NotConnected(
                    "Tidak dapat mengirim Stop Darurat: ESP32 belum terhubung.".to_string(),
                ))
            }
        }
    }

    /// Memutus seluruh jalur aktif secara bersih saat aplikasi ditutup.
    pub async fn disconnect_all(&self) {
        let _ = self.usb.disconnect();
        self.wifi.disconnect(false, None).await;
    }
}
