//! `TrinityStudioApp` — Root Shell aplikasi desktop minimalis `egui`/`eframe`:
//! Left Navigation Sidebar (220 px), Header Ringkas dengan Hybrid Light/Dark Switcher,
//! Splash Screen porselen-emas, Notifikasi Popup Melayang (Floating Overlay Toast),
//! 4 Halaman Utama, 5 Dialog Modal, dan Graceful Shutdown bersih.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Shadow, Stroke,
    TextureHandle,
};
use iot_core::{format_time, AppConfig, RateLimiterStats, StreamerDatabase, UiThemeMode};
use iot_esp32::{ActiveTransport, LineEnding};

use crate::bridge::{ActivityLogEntry, BackendBridge, LogLevel, UiCommand, UiEvent};
use crate::splash::{load_adaptive_logo_textures, SplashPlayer};
use crate::state::{
    ActuatorSubTab, AppState, NavPage, RelayEditorForm, RuleEditorForm, SerialLogLine,
    SimulatorState,
};
use crate::theme::{
    apply_theme, danger_button, gold_divider, install_system_fonts, paint_studio_backdrop,
    paint_top_metallic_lip, painted_close_button, palette, status_pill, theme_toggle_pill,
    StudioTextures, ThemePalette, CLIENT_BRAND_NAME, CLIENT_BRAND_SUB, CREATOR_CREDIT,
};
use crate::views;

const TOAST_LIFETIME: Duration = Duration::from_millis(5_500);

#[cfg(feature = "guide-capture")]
struct GuideCaptureRunner {
    out_dir: PathBuf,
    step: usize,
    wait_frames: u8,
    requested: bool,
}

pub struct TrinityStudioApp {
    state: AppState,
    splash: SplashPlayer,
    logo_mark_light: Option<TextureHandle>,
    logo_mark_dark: Option<TextureHandle>,
    textures: StudioTextures,
    applied_theme: UiThemeMode,
    #[cfg(feature = "guide-capture")]
    capture: Option<GuideCaptureRunner>,
}

impl TrinityStudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, String> {
        install_system_fonts(&cc.egui_ctx);

        #[cfg(feature = "guide-capture")]
        let capture_dir = std::env::var("TRINITY_CAPTURE_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);

        #[cfg(feature = "guide-capture")]
        let (config, streamer_db) = if capture_dir.is_some() {
            let tmp_cfg = std::env::temp_dir()
                .join("trinity_guide_capture_demo")
                .join("config.json");
            let mut cfg = AppConfig::load_or_default(Some(tmp_cfg));
            let (relays, rules) = iot_core::build_rig_12ch_active_high_preset();
            cfg.data_mut().relays = relays;
            cfg.data_mut().trigger_rules = rules;
            cfg.data_mut().ui_theme = UiThemeMode::Light;
            cfg.data_mut().last_username = "trinity_host_utama".to_string();
            cfg.data_mut().last_serial_port = "COM3".to_string();
            cfg.data_mut().last_manual_ip = "192.168.1.50".to_string();

            let db = StreamerDatabase::open_in_memory()
                .map_err(|e| format!("Gagal membuat DB demo: {e}"))?;
            let _ = db.add_streamer("trinity_host_utama", "Studio A", true, true);
            let _ = db.add_streamer("trinity_talent_02", "Studio B", false, true);
            let _ = db.add_streamer("trinity_show_night", "Prime Time", false, true);
            (cfg, Arc::new(db))
        } else {
            let cfg = AppConfig::load_or_default(None);
            let db = Arc::new(
                StreamerDatabase::open(None)
                    .or_else(|_| StreamerDatabase::open_in_memory())
                    .map_err(|e| format!("Gagal membuka database streamer: {e}"))?,
            );
            (cfg, db)
        };

        #[cfg(not(feature = "guide-capture"))]
        let (config, streamer_db) = {
            let cfg = AppConfig::load_or_default(None);
            let db = Arc::new(
                StreamerDatabase::open(None)
                    .or_else(|_| StreamerDatabase::open_in_memory())
                    .map_err(|e| format!("Gagal membuka database streamer: {e}"))?,
            );
            (cfg, db)
        };

        let initial_theme = config.data().ui_theme;
        apply_theme(&cc.egui_ctx, initial_theme);

        let streamers = streamer_db.list_streamers().unwrap_or_default();

        let bridge = BackendBridge::start(
            cc.egui_ctx.clone(),
            config.data().clone(),
            Arc::clone(&streamer_db),
        )
        .map_err(|e| format!("Gagal memulai runtime Tokio: {e}"))?;

        let default_user = if !config.data().last_username.trim().is_empty() {
            config.data().last_username.clone()
        } else {
            streamers
                .first()
                .map(|s| s.username.clone())
                .unwrap_or_default()
        };

        let mut initial_logs = VecDeque::with_capacity(64);
        initial_logs.push_back(ActivityLogEntry {
            timestamp: format_time(),
            level: LogLevel::Info,
            tag: "SYSTEM",
            message: format!(
                "Trinity Live Studio v{} siap (Mode ESP32: {}).",
                env!("CARGO_PKG_VERSION"),
                config.data().esp32_comm_mode.as_wire_str()
            ),
        });

        let selected_usb_port = config.data().last_serial_port.clone();
        let selected_baudrate = config.data().default_baudrate.clone();
        let manual_ip_input = config.data().last_manual_ip.clone();
        let active_relays = config.data().relays.iter().filter(|r| r.enabled).count();
        let active_triggers = config
            .data()
            .trigger_rules
            .iter()
            .filter(|t| t.enabled)
            .count();

        let auto_detect_startup = config.data().auto_detect_live_on_startup;
        let auto_detect_targets: Vec<String> = streamers
            .iter()
            .filter(|s| s.auto_detect)
            .map(|s| s.username.clone())
            .collect();

        #[allow(unused_mut)]
        let mut state = AppState {
            current_page: NavPage::LiveMonitor,
            config,
            streamer_db,
            streamers,
            bridge,
            toast: None,
            transport_snapshot: None,
            username_input: default_user,
            new_streamer_label: String::new(),
            live_running: false,
            live_status_label: "Standby".to_string(),
            live_room_id: None,
            manual_ip_input,
            total_comments: 0,
            total_likes: 0,
            total_gifts: 0,
            total_follows_shares: 0,
            rate_limiter_stats: RateLimiterStats {
                forwarded: 0,
                suppressed: 0,
                active_rules: active_relays,
                active_triggers,
            },
            activity_logs: initial_logs,
            log_auto_scroll: true,
            actuator_tab: ActuatorSubTab::Outputs,
            relay_form: RelayEditorForm::default(),
            rule_form: RuleEditorForm::default(),
            simulator: SimulatorState::default(),
            profile_dialog_open: false,
            wiring_dialog_open: false,
            usb_boards: Vec::new(),
            selected_usb_port,
            selected_baudrate,
            wifi_ssid_input: String::new(),
            wifi_pass_input: String::new(),
            wifi_pass_visible: false,
            scanned_wifi_networks: Vec::new(),
            wifi_picker_open: false,
            device_info_json: None,
            serial_logs: VecDeque::with_capacity(128),
            serial_auto_scroll: true,
            serial_send_input: String::new(),
            serial_line_ending: LineEnding::NewLine,
            board_scanner_open: false,
            last_board_scan_at: Instant::now(),
            auth_key_visible: false,
            euler_key_visible: false,
            signature_dialog_open: false,
            signature_report: None,
            update_checking: false,
            update_installing: false,
            update_check_result: None,
            update_status_text: String::new(),
            update_status_is_error: false,
        };

        let external_splash = external_asset_override("splash.gif");
        #[allow(unused_mut)]
        let mut splash = SplashPlayer::load(external_splash.as_deref());
        let (logo_mark_light, logo_mark_dark) = load_adaptive_logo_textures(&cc.egui_ctx);
        let textures = StudioTextures::build(&cc.egui_ctx);

        #[cfg(feature = "guide-capture")]
        let capture = if let Some(dir) = capture_dir {
            let _ = std::fs::create_dir_all(&dir);
            populate_demo_state_for_capture(&mut state);
            splash.skip_immediately();
            Some(GuideCaptureRunner {
                out_dir: dir,
                step: 0,
                wait_frames: 6,
                requested: false,
            })
        } else {
            if auto_detect_startup && !auto_detect_targets.is_empty() {
                state.bridge.send(UiCommand::DetectLiveFromDb {
                    usernames: auto_detect_targets,
                });
            }
            None
        };

        #[cfg(not(feature = "guide-capture"))]
        if auto_detect_startup && !auto_detect_targets.is_empty() {
            state.bridge.send(UiCommand::DetectLiveFromDb {
                usernames: auto_detect_targets,
            });
        }

        Ok(Self {
            state,
            splash,
            logo_mark_light,
            logo_mark_dark,
            textures,
            applied_theme: initial_theme,
            #[cfg(feature = "guide-capture")]
            capture,
        })
    }

    fn current_palette(&self) -> ThemePalette {
        palette(self.state.config.data().ui_theme)
    }

    fn sync_theme_if_changed(&mut self, ctx: &egui::Context) {
        let desired = self.state.config.data().ui_theme;
        if desired != self.applied_theme {
            apply_theme(ctx, desired);
            self.applied_theme = desired;
        }
    }

    fn process_backend_events(&mut self) {
        let events = self.state.bridge.drain_events();
        for ev in events {
            match ev {
                UiEvent::ActivityLog(entry) => self.state.push_activity_log(entry),
                UiEvent::SerialMonitorLine {
                    timestamp,
                    direction,
                    text,
                    is_error,
                } => self.state.push_serial_log(SerialLogLine {
                    timestamp,
                    direction,
                    text,
                    is_error,
                }),
                UiEvent::LiveConnectionState {
                    running,
                    status_label,
                    room_id,
                } => {
                    self.state.live_running = running;
                    self.state.live_status_label = status_label;
                    self.state.live_room_id = room_id;
                }
                UiEvent::LiveCountersDelta {
                    comments,
                    likes,
                    gifts,
                    follows_shares,
                    stats,
                } => {
                    self.state.total_comments += comments;
                    self.state.total_likes += likes;
                    self.state.total_gifts += gifts;
                    self.state.total_follows_shares += follows_shares;
                    self.state.rate_limiter_stats = stats;
                }
                UiEvent::SingleLiveCheckResult {
                    username,
                    is_live,
                    error,
                } => {
                    if let Some(err) = error {
                        self.state
                            .push_toast(true, format!("Cek LIVE @{username}: {err}"));
                        self.state.push_activity_log(ActivityLogEntry {
                            timestamp: format_time(),
                            level: LogLevel::Error,
                            tag: "CHECK",
                            message: format!("@{username}: {err}"),
                        });
                    } else if is_live {
                        let _ = self.state.streamer_db.mark_live_seen(&username);
                        self.state.refresh_streamers();
                        self.state
                            .push_toast(false, format!("@{username} sedang aktif LIVE sekarang!"));
                        self.state.push_activity_log(ActivityLogEntry {
                            timestamp: format_time(),
                            level: LogLevel::Success,
                            tag: "CHECK",
                            message: format!("@{username} terdeteksi sedang LIVE!"),
                        });
                    } else {
                        self.state
                            .push_toast(false, format!("@{username} sedang OFFLINE."));
                        self.state.push_activity_log(ActivityLogEntry {
                            timestamp: format_time(),
                            level: LogLevel::Info,
                            tag: "CHECK",
                            message: format!("@{username} sedang OFFLINE."),
                        });
                    }
                }
                UiEvent::DbLiveDetectionDone(report) => {
                    self.state.refresh_streamers();
                    if let Some(primary) = report.primary_live {
                        self.state.username_input = primary.clone();
                        self.state.push_toast(
                            false,
                            format!(
                                "Ditemukan {} akun sedang LIVE! Dipilih otomatis: @{primary}",
                                report.live_users.len()
                            ),
                        );
                    } else {
                        self.state.push_toast(
                            false,
                            format!(
                                "Selesai memeriksa {} akun streamer — belum ada yang LIVE.",
                                report.checked
                            ),
                        );
                    }
                }
                UiEvent::UsbBoardsScanned(boards) => {
                    if self.state.selected_usb_port.is_empty() {
                        if let Some(first) = boards.first() {
                            self.state.selected_usb_port = first.device.clone();
                        }
                    }
                    self.state.usb_boards = boards;
                }
                UiEvent::TransportSnapshot(snap) => {
                    self.state.transport_snapshot = Some(snap);
                }
                UiEvent::DeviceInfoReceived(val) => {
                    self.state.device_info_json = Some(val);
                }
                UiEvent::WifiScanReceived(nets) => {
                    self.state.scanned_wifi_networks = nets;
                }
                UiEvent::RelaysPulledFromEsp32(relays) => {
                    self.state.config.data_mut().relays = relays;
                    self.state.save_and_sync_config();
                }
                UiEvent::Toast { is_error, message } => {
                    self.state.push_toast(is_error, message);
                }
                UiEvent::SignatureReport(rep) => {
                    self.state.signature_report = Some(*rep);
                }
                UiEvent::UpdateCheckDone(res) => {
                    self.state.update_checking = false;
                    match res {
                        Ok(check) => {
                            self.state.update_status_is_error = false;
                            self.state.update_status_text = if check.update_available {
                                format!("Pembaruan v{} tersedia.", check.latest_version)
                            } else if !check.release_notes.is_empty() {
                                check.release_notes.clone()
                            } else {
                                "Konektor Anda sudah versi paling mutakhir.".to_string()
                            };
                            self.state.update_check_result = Some(check);
                        }
                        Err(err) => {
                            self.state.update_status_is_error = true;
                            self.state.update_check_result = None;
                            self.state.update_status_text = err;
                        }
                    }
                }
                UiEvent::UpdateInstallDone(res) => {
                    self.state.update_installing = false;
                    match res {
                        Ok(rep) => {
                            self.state.update_status_is_error = false;
                            self.state.update_status_text = rep.message.clone();
                            self.state.push_toast(false, rep.message);
                        }
                        Err(err) => {
                            self.state.update_status_is_error = true;
                            self.state.update_status_text = format!("Pembaruan dibatalkan: {err}");
                            self.state.push_toast(true, err);
                        }
                    }
                }
                UiEvent::UpdateStatusMessage(msg) => {
                    self.state.update_status_is_error = false;
                    self.state.update_status_text = msg.clone();
                    self.state.push_toast(false, msg);
                }
            }
        }
    }

    fn show_left_sidebar(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let mode = pal.mode;
        egui::SidePanel::left("trinity_left_sidebar")
            .resizable(false)
            .exact_width(220.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .inner_margin(Margin::symmetric(14, 16)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect().expand2(egui::vec2(14.0_f32, 16.0_f32));
                paint_studio_backdrop(ui, mode, &self.textures, panel_rect, None);

                // Brand Header Klien: Trinity Rise Agency (Emblem Adaptif Terang/Gelap + Tipografi Natif)
                let active_logo = if mode.is_dark() {
                    self.logo_mark_dark.as_ref()
                } else {
                    self.logo_mark_light.as_ref()
                };

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if let Some(logo) = active_logo {
                        let pedestal_fill = if mode.is_dark() {
                            Color32::from_rgb(0x19, 0x16, 0x12)
                        } else {
                            Color32::from_rgb(0xFF, 0xFD, 0xF8)
                        };
                        egui::Frame::new()
                            .fill(pedestal_fill)
                            .stroke(Stroke::new(1.0_f32, pal.border_gold_soft))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(3))
                            .show(ui, |ui| {
                                ui.image((logo.id(), egui::vec2(36.0, 36.0)));
                            });
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.5;
                        ui.label(
                            RichText::new(CLIENT_BRAND_NAME)
                                .size(14.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(CLIENT_BRAND_SUB)
                                .size(9.5)
                                .strong()
                                .color(pal.brand_gold_text),
                        );
                    });
                });

                ui.add_space(12.0);
                gold_divider(ui, pal);
                ui.add_space(10.0);

                // 4 Item Navigasi Utama dengan Indikator Pil Emas Sampanye
                for page in NavPage::ALL {
                    let is_active = self.state.current_page == page;
                    let bg = if is_active {
                        if mode.is_dark() {
                            Color32::from_rgba_unmultiplied(0xDF, 0xC3, 0x88, 22)
                        } else {
                            Color32::from_rgba_unmultiplied(0xC9, 0xA6, 0x5B, 34)
                        }
                    } else {
                        Color32::TRANSPARENT
                    };
                    let txt_col = if is_active {
                        pal.brand_gold_text
                    } else {
                        pal.text_secondary
                    };

                    let btn = egui::Button::new(
                        RichText::new(format!("   {}", page.title()))
                            .size(13.0)
                            .strong()
                            .color(txt_col),
                    )
                    .fill(bg)
                    .stroke(if is_active {
                        Stroke::new(1.0_f32, pal.border_gold_soft)
                    } else {
                        Stroke::NONE
                    })
                    .corner_radius(CornerRadius::same(7));

                    let resp = ui.add_sized([ui.available_width(), 34.0], btn);
                    if is_active {
                        let r = resp.rect;
                        let pill = Rect::from_min_size(
                            Pos2::new(r.left() + 4.0_f32, r.top() + 7.0_f32),
                            egui::vec2(3.0_f32, r.height() - 14.0_f32),
                        );
                        ui.painter()
                            .rect_filled(pill, CornerRadius::same(2), pal.brand_gold);
                    }
                    if resp.clicked() {
                        self.state.current_page = page;
                    }
                    ui.add_space(3.0);
                }

                // Footer Sidebar: Status Transport ESP32 + Kredit Halus QHIRAN
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(CREATOR_CREDIT)
                                    .size(10.0)
                                    .color(pal.text_muted),
                            )
                            .frame(false),
                        )
                        .on_hover_text(
                            "Klik untuk melihat Lisensi & Verifikasi Tanda Tangan Digital",
                        )
                        .clicked()
                    {
                        self.state.signature_dialog_open = true;
                        self.state.bridge.send(UiCommand::VerifySignature);
                    }

                    ui.add_space(8.0);
                    gold_divider(ui, pal);
                    ui.add_space(8.0);

                    // Kartu Ringkas Transport ESP32
                    let active = self.state.active_transport();
                    let usb_ok = self.state.is_usb_connected();
                    let wifi_ok = self.state.is_wifi_connected();

                    let usb_dot = if usb_ok {
                        pal.status_ok
                    } else {
                        pal.text_muted
                    };
                    let wifi_dot = if wifi_ok {
                        pal.status_ok
                    } else {
                        pal.text_muted
                    };
                    let usb_port = self
                        .state
                        .transport_snapshot
                        .as_ref()
                        .and_then(|s| s.usb.port.clone())
                        .unwrap_or_else(|| "Standby".to_string());
                    let wifi_ip = self
                        .state
                        .transport_snapshot
                        .as_ref()
                        .and_then(|s| s.wifi.ip.clone())
                        .unwrap_or_else(|| "Standby".to_string());

                    let card_resp = egui::Frame::new()
                        .fill(pal.bg_surface_hi)
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                egui::vec2(ui.available_width(), 82.0_f32),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.label(
                                        RichText::new("TRANSPORT ESP32")
                                            .size(9.5)
                                            .strong()
                                            .color(pal.brand_gold_text),
                                    );
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        paint_status_dot(ui, usb_dot);
                                        ui.label(
                                            RichText::new(format!("USB: {usb_port}"))
                                                .size(11.0)
                                                .color(pal.text_primary),
                                        );
                                    });
                                    ui.horizontal(|ui| {
                                        paint_status_dot(ui, wifi_dot);
                                        ui.label(
                                            RichText::new(format!("Wi-Fi: {wifi_ip}"))
                                                .size(11.0)
                                                .color(pal.text_secondary),
                                        );
                                    });
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(format!("Aktif: {}", active.label()))
                                            .size(10.5)
                                            .color(if active == ActiveTransport::None {
                                                pal.text_muted
                                            } else {
                                                pal.brand_gold_text
                                            }),
                                    );
                                },
                            );
                        });
                    paint_top_metallic_lip(ui, pal, card_resp.response.rect, 8.0_f32);
                });
            });
    }

    fn show_top_header(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let mode = pal.mode;
        egui::TopBottomPanel::top("trinity_top_header")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_header)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                let hdr_rect = ui.max_rect().expand2(egui::vec2(16.0_f32, 10.0_f32));
                paint_studio_backdrop(ui, mode, &self.textures, hdr_rect, None);

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new(self.state.current_page.title())
                                .size(17.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(self.state.current_page.subtitle())
                                .size(11.5)
                                .color(pal.text_secondary),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(danger_button("Stop Darurat")).clicked() {
                            self.state.bridge.send(UiCommand::StopAllRelays);
                        }

                        ui.add_space(6.0);
                        let active = self.state.active_transport();
                        let (pill_text, pill_col) = match active {
                            ActiveTransport::UsbDirect => ("USB Direct Aktif", pal.status_ok),
                            ActiveTransport::WifiTcp => ("Wi-Fi TCP Aktif", pal.status_ok),
                            ActiveTransport::None => ("ESP32 Offline", pal.text_muted),
                        };
                        status_pill(ui, pal, pill_text, pill_col);

                        if self.state.live_running {
                            ui.add_space(4.0);
                            status_pill(ui, pal, "LIVE AKTIF", pal.brand_rose);
                        }

                        ui.add_space(6.0);
                        if let Some(new_mode) = theme_toggle_pill(ui, pal, mode) {
                            self.state.config.data_mut().ui_theme = new_mode;
                            self.state.save_and_sync_config();
                            apply_theme(ctx, new_mode);
                            self.applied_theme = new_mode;
                        }
                    });
                });
            });
    }

    /// Popup notifikasi melayang (*Floating Toast Overlay*) di atas layar utama
    /// sehingga muncul tanpa pernah menggeser atau mengganggu tata letak utama!
    fn show_floating_toast(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(toast) = &self.state.toast else {
            return;
        };
        let elapsed = toast.created_at.elapsed();
        if elapsed > TOAST_LIFETIME {
            self.state.toast = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(50));

        let accent = if toast.is_error {
            pal.status_err
        } else {
            pal.status_ok
        };
        let title = if toast.is_error {
            "Perhatian"
        } else {
            "Berhasil"
        };
        let msg = toast.message.clone();
        let remaining_frac = (1.0_f32 - elapsed.as_secs_f32() / TOAST_LIFETIME.as_secs_f32())
            .clamp(0.0_f32, 1.0_f32);
        let mut dismiss = false;

        let card_bg = if pal.mode.is_dark() {
            Color32::from_rgb(0x1E, 0x1A, 0x16)
        } else {
            Color32::from_rgb(0xFF, 0xFF, 0xFF)
        };
        let border_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 145);

        egui::Area::new(egui::Id::new("trinity_floating_toast_overlay"))
            .order(egui::Order::Foreground)
            .interactable(true)
            .anchor(Align2::RIGHT_TOP, egui::vec2(-18.0_f32, 70.0_f32))
            .show(ctx, |ui| {
                let frame_resp = egui::Frame::new()
                    .fill(card_bg)
                    .stroke(Stroke::new(1.0_f32, border_col))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin {
                        left: 14,
                        right: 12,
                        top: 10,
                        bottom: 11,
                    })
                    .shadow(Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 1,
                        color: if pal.mode.is_dark() {
                            Color32::from_rgba_unmultiplied(0, 0, 0, 170)
                        } else {
                            Color32::from_rgba_unmultiplied(24, 18, 10, 52)
                        },
                    })
                    .show(ui, |ui| {
                        ui.set_min_width(290.0);
                        ui.set_max_width(400.0);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;

                            // Ikon status bulat vektor (bebas kotak □)
                            let (badge_rect, _) = ui.allocate_exact_size(
                                egui::vec2(22.0_f32, 22.0_f32),
                                egui::Sense::hover(),
                            );
                            let c = badge_rect.center();
                            ui.painter().circle_filled(
                                c,
                                11.0_f32,
                                Color32::from_rgba_unmultiplied(
                                    accent.r(),
                                    accent.g(),
                                    accent.b(),
                                    34,
                                ),
                            );
                            ui.painter()
                                .circle_stroke(c, 10.5_f32, Stroke::new(1.2_f32, accent));
                            if toast.is_error {
                                // Tanda seru `!` vektor
                                ui.painter().line_segment(
                                    [Pos2::new(c.x, c.y - 5.0_f32), Pos2::new(c.x, c.y + 1.0_f32)],
                                    Stroke::new(2.0_f32, accent),
                                );
                                ui.painter().circle_filled(
                                    Pos2::new(c.x, c.y + 4.5_f32),
                                    1.3_f32,
                                    accent,
                                );
                            } else {
                                // Centang vektor
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(c.x - 4.5_f32, c.y + 0.5_f32),
                                        Pos2::new(c.x - 1.2_f32, c.y + 3.8_f32),
                                    ],
                                    Stroke::new(2.0_f32, accent),
                                );
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(c.x - 1.2_f32, c.y + 3.8_f32),
                                        Pos2::new(c.x + 5.0_f32, c.y - 3.6_f32),
                                    ],
                                    Stroke::new(2.0_f32, accent),
                                );
                            }

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(title).strong().size(12.5).color(accent),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if painted_close_button(ui, 18.0_f32, pal.text_muted)
                                                .on_hover_text("Tutup notifikasi")
                                                .clicked()
                                            {
                                                dismiss = true;
                                            }
                                        },
                                    );
                                });
                                ui.label(RichText::new(&msg).size(12.0).color(pal.text_primary));
                            });
                        });
                    });

                let r = frame_resp.response.rect;
                // Bilah aksen kiri vertikal 4 px
                let left_bar = Rect::from_min_size(
                    Pos2::new(r.left() + 1.0_f32, r.top() + 8.0_f32),
                    egui::vec2(3.5_f32, (r.height() - 16.0_f32).max(8.0_f32)),
                );
                ui.painter()
                    .rect_filled(left_bar, CornerRadius::same(2), accent);

                // Bilah hitung mundur tipis di dasar popup
                let prog_w = ((r.width() - 20.0_f32) * remaining_frac).max(0.0_f32);
                if prog_w > 1.0_f32 {
                    let bar = Rect::from_min_size(
                        Pos2::new(r.left() + 10.0_f32, r.bottom() - 3.5_f32),
                        egui::vec2(prog_w, 2.2_f32),
                    );
                    ui.painter().rect_filled(
                        bar,
                        CornerRadius::same(2),
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 160),
                    );
                }
            });

        if dismiss {
            self.state.toast = None;
        }
    }

    #[cfg(feature = "guide-capture")]
    fn drive_guide_capture(&mut self, ctx: &egui::Context) {
        let Some(cap) = self.capture.as_mut() else {
            return;
        };

        // Cek apakah screenshot hasil ViewportCommand::Screenshot baru tiba
        let mut captured_img: Option<Arc<egui::ColorImage>> = None;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    captured_img = Some(Arc::clone(image));
                }
            }
        });

        let scenes: &[&str] = &[
            "01_live_monitor_light.png",
            "02_live_monitor_floating_toast.png",
            "03_live_monitor_dark_hybrid.png",
            "04_esp32_device_usb.png",
            "05_board_scanner_dialog.png",
            "06_actuator_outputs.png",
            "07_actuator_rules.png",
            "08_profile_presets_dialog.png",
            "09_simulator_dialog.png",
            "10_wiring_guide_dialog.png",
            "11_settings_page.png",
            "12_signature_dialog.png",
        ];

        if let Some(img) = captured_img {
            if cap.requested && cap.step < scenes.len() {
                let filename = scenes[cap.step];
                let out_path = cap.out_dir.join(filename);
                let rgba: Vec<u8> = img
                    .pixels
                    .iter()
                    .flat_map(|c| [c.r(), c.g(), c.b(), c.a()])
                    .collect();
                if let Some(buf) =
                    image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, rgba)
                {
                    let _ = buf.save(&out_path);
                    eprintln!("[GUIDE-CAPTURE] Saved {}", out_path.display());
                }
                cap.step += 1;
                cap.requested = false;
                cap.wait_frames = 5;
            }
        }

        if cap.step >= scenes.len() {
            eprintln!(
                "[GUIDE-CAPTURE] All {} screenshots captured cleanly.",
                scenes.len()
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Siapkan state UI untuk scene saat ini
        let current_step = cap.step;
        configure_scene_for_step(&mut self.state, current_step);
        self.sync_theme_if_changed(ctx);

        if let Some(cap) = self.capture.as_mut() {
            if !cap.requested {
                if cap.wait_frames > 0 {
                    cap.wait_frames -= 1;
                    ctx.request_repaint();
                } else {
                    cap.requested = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                        egui::UserData::default(),
                    ));
                    ctx.request_repaint();
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
    }
}

impl eframe::App for TrinityStudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(feature = "guide-capture")]
        let skip_live_events = self.capture.is_some();
        #[cfg(not(feature = "guide-capture"))]
        let skip_live_events = false;

        if !skip_live_events {
            self.process_backend_events();
        }
        self.sync_theme_if_changed(ctx);

        #[cfg(feature = "guide-capture")]
        self.drive_guide_capture(ctx);

        if !self.splash.is_finished() {
            self.splash.show(ctx, self.logo_mark_light.as_ref());
            return;
        }

        let pal = self.current_palette();
        let mode = pal.mode;

        self.show_left_sidebar(ctx, &pal);
        self.show_top_header(ctx, &pal);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_canvas)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                let bg_rect = ui.max_rect().expand(14.0_f32);
                paint_studio_backdrop(
                    ui,
                    mode,
                    &self.textures,
                    bg_rect,
                    Some(Pos2::new(
                        bg_rect.left() + 260.0_f32,
                        bg_rect.top() + 80.0_f32,
                    )),
                );

                match self.state.current_page {
                    NavPage::LiveMonitor => views::home_view::show(ui, &mut self.state, &pal),
                    NavPage::Actuator => views::actuator_view::show(ui, &mut self.state, &pal),
                    NavPage::Esp32Device => views::device_view::show(ui, &mut self.state, &pal),
                    NavPage::Settings => views::settings_view::show(ui, &mut self.state, &pal),
                }
            });

        // 5 Modal Dialogs
        views::actuator_dialogs::show_all(ctx, &mut self.state, &pal);
        views::board_scanner::show(ctx, &mut self.state, &pal);
        views::signature_dialog::show(ctx, &mut self.state, &pal);

        // Floating Overlay Toast — selalu di atas layar utama, nol pergeseran tata letak!
        self.show_floating_toast(ctx, &pal);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        #[cfg(feature = "guide-capture")]
        if self.capture.is_some() {
            self.state.bridge.send(UiCommand::Shutdown);
            return;
        }
        let _ = self.state.config.save();
        self.state.bridge.send(UiCommand::Shutdown);
    }
}

fn paint_status_dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0_f32, 8.0_f32), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.2_f32, color);
}

fn external_asset_override(filename: &str) -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("assets").join(filename);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(feature = "guide-capture")]
fn populate_demo_state_for_capture(state: &mut AppState) {
    use iot_esp32::{BoardInfo, Esp32Telemetry, TransportStatusSnapshot, UsbTelemetry};
    use iot_security::{
        ApplicationSignatureReport, AuthenticodeReport, AuthenticodeStatus, ManifestStatus,
        ManifestVerificationResult,
    };

    state.live_running = true;
    state.live_status_label = "LIVE · @trinity_host_utama".to_string();
    state.live_room_id = Some(7489_2015_8821);
    state.total_comments = 184;
    state.total_likes = 4_920;
    state.total_gifts = 37;
    state.total_follows_shares = 29;
    state.rate_limiter_stats = RateLimiterStats {
        forwarded: 52,
        suppressed: 118,
        active_rules: 12,
        active_triggers: 14,
    };

    state.transport_snapshot = Some(TransportStatusSnapshot {
        configured_mode: iot_core::Esp32CommMode::UsbDirect,
        active_transport: ActiveTransport::UsbDirect,
        usb: UsbTelemetry {
            connected: true,
            port: Some("COM3".to_string()),
            baudrate: 115_200,
            firmware: Some("3.0.0-FreeRTOS".to_string()),
            chip: Some("ESP32-D0WDQ6".to_string()),
            comm_mode: Some(iot_core::Esp32CommMode::UsbDirect),
            free_heap: Some(248_320),
            relay_count: Some(12),
        },
        wifi: Esp32Telemetry {
            connected: false,
            status: "Standby (Wi-Fi OFF)".to_string(),
            ip: None,
            mac: Some("A4:CF:12:8B:44:10".to_string()),
            ssid: Some("TrinityStudio_2.4G".to_string()),
            rssi: Some(-52),
            firmware: Some("3.0.0-FreeRTOS".to_string()),
            comm_mode: Some(iot_core::Esp32CommMode::UsbDirect),
            relay_count: Some(12),
        },
    });

    state.activity_logs.clear();
    for (ts, lvl, tag, msg) in [
        (
            "19:40:01",
            LogLevel::Info,
            "SYSTEM",
            "Trinity Live Studio v3.0.0 siap (Mode ESP32: USB_DIRECT).",
        ),
        (
            "19:40:04",
            LogLevel::Success,
            "USB",
            "Terhubung ke ESP32 melalui USB Direct pada COM3 (115200 bps).",
        ),
        (
            "19:40:08",
            LogLevel::Success,
            "LIVE",
            "Terhubung ke siaran LIVE @trinity_host_utama (Room #748920158821).",
        ),
        (
            "19:40:15",
            LogLevel::Like,
            "LIKE",
            "@viewer_sari mengirim 50 Tap-Tap -> Valve M1-Ch1 (GPIO 22, 600 ms).",
        ),
        (
            "19:40:21",
            LogLevel::Gift,
            "GIFT",
            "@sultan_rizky mengirim Rose x5 (5 Koin) -> Valve M1-Ch2 (GPIO 21).",
        ),
        (
            "19:40:28",
            LogLevel::Gift,
            "GIFT",
            "@vip_anita mengirim Confetti (200 Koin) -> KOMBO Valve 2 + Valve 3!",
        ),
        (
            "19:40:28",
            LogLevel::Esp32,
            "ESP32",
            "USB Direct OK · Latensi 1.1 ms · 2 aktuator dieksekusi serentak.",
        ),
        (
            "19:40:34",
            LogLevel::Follow,
            "FOLLOW",
            "@penonton_baru mulai mengikuti host.",
        ),
        (
            "19:40:41",
            LogLevel::Comment,
            "CHAT",
            "@budi_live: Keren banget efek airnya langsung nyala!",
        ),
    ] {
        state.activity_logs.push_back(ActivityLogEntry {
            timestamp: ts.to_string(),
            level: lvl,
            tag,
            message: msg.to_string(),
        });
    }

    state.usb_boards = vec![
        BoardInfo {
            device: "COM3".to_string(),
            board_name: "ESP32 Dev Module (CP210x)".to_string(),
            chip_label: "Silicon Labs CP210x".to_string(),
            is_esp32: true,
            vid: Some(0x10C4),
            pid: Some(0xEA60),
            vid_pid: "10C4:EA60".to_string(),
            description: "Silicon Labs CP210x USB to UART Bridge (COM3)".to_string(),
            manufacturer: "Silicon Labs".to_string(),
            serial_number: "0001".to_string(),
            hwid: "USB VID:PID=10C4:EA60 SER=0001".to_string(),
            display_label: "COM3 — ESP32 Dev Module (CP210x)".to_string(),
        },
        BoardInfo {
            device: "COM5".to_string(),
            board_name: "ESP32 Dev Module (CH340)".to_string(),
            chip_label: "WCH CH340".to_string(),
            is_esp32: true,
            vid: Some(0x1A86),
            pid: Some(0x7523),
            vid_pid: "1A86:7523".to_string(),
            description: "USB-SERIAL CH340 (COM5)".to_string(),
            manufacturer: "wch.cn".to_string(),
            serial_number: "CH340-02".to_string(),
            hwid: "USB VID:PID=1A86:7523 SER=CH340-02".to_string(),
            display_label: "COM5 — ESP32 Dev Module (CH340)".to_string(),
        },
    ];

    state.wifi_ssid_input = "TrinityStudio_2.4G".to_string();
    state.device_info_json = Some(serde_json::json!({
        "device_id": "QHIRAN_TIKTOK_ESP32_01",
        "firmware": "3.0.0-FreeRTOS",
        "comm_mode": "USB_DIRECT",
        "chip": "ESP32-D0WDQ6 (Dual Core 240 MHz)",
        "free_heap": 248320,
        "ssid": "TrinityStudio_2.4G",
        "ip": "Standby (Wi-Fi OFF)",
        "rssi": "-52",
        "mac": "A4:CF:12:8B:44:10",
        "relay_count": 12
    }));

    state.serial_logs.clear();
    for (ts, dir, txt) in [
        ("19:40:04", "RX", "[BOOT] Trinity ESP32 Firmware v3.0.0 Dual-Core FreeRTOS Ready"),
        ("19:40:04", "RX", "[MODE] Active Transport = USB_DIRECT (Wi-Fi Radio OFF)"),
        ("19:40:05", "TX", "GET_INFO"),
        ("19:40:05", "RX", "INFO:{\"device_id\":\"QHIRAN_TIKTOK_ESP32_01\",\"relay_count\":12,\"free_heap\":248320}"),
        ("19:40:28", "TX", "TRIGGER_RELAYS:{\"ids\":[\"ch2\",\"ch3\"],\"duration_ms\":1500}"),
        ("19:40:28", "RX", "RELAY_TRIGGERED:OK (2 channels active)"),
    ] {
        state.serial_logs.push_back(SerialLogLine {
            timestamp: ts.to_string(),
            direction: dir,
            text: txt.to_string(),
            is_error: false,
        });
    }

    state.update_status_text =
        "Konektor TikTok LIVE Anda sudah versi paling mutakhir (v3.0.0).".to_string();
    state.signature_report = Some(ApplicationSignatureReport {
        overall_valid: true,
        manifest: ManifestVerificationResult {
            valid: true,
            status: ManifestStatus::Valid,
            message: "Tanda tangan kriptografi RSA-4096 + SHA-256 VALID (Seluruh berkas utuh).".to_string(),
            creator: "Muh. Qhiran. N (QHIRAN)".to_string(),
            organization: "QHIRAN Studio".to_string(),
            app_name: "Trinity Live Studio (Engineered by QHIRAN)".to_string(),
            app_version: "3.0.0".to_string(),
            key_bits: Some(4096),
            cert_thumbprint_sha256: Some("90:53:3F:D2:BB:E1:CF:D8:6F:AD:FD:52:E0:CF:23:F0:42:DC:CA:7D:E2:A0:7C:79:3C:B1:6E:84:B4:9B:A0:A9".to_string()),
            cert_thumbprint_sha1: Some("7C3537784DC6BFE21916ED5C0F7CDF42DD0BD739".to_string()),
            signed_at_utc: Some("2026-12-31 05:17:02 UTC".to_string()),
            algorithm: Some("RSA-4096-PKCS1-v1_5-SHA256".to_string()),
            signed_files_count: 8,
            tampered_files: Vec::new(),
        },
        authenticode: AuthenticodeReport {
            checked: true,
            status: AuthenticodeStatus::SelfSignedIntact,
            windows_status: "UnknownError".to_string(),
            message: "Tanda tangan Authenticode PE SHA-256 terverifikasi utuh (Sertifikat Resmi QHIRAN Studio).".to_string(),
            signer_subject: "CN=QHIRAN, O=QHIRAN Studio, OU=Trinity Live Studio, C=ID".to_string(),
            signer_issuer: "CN=QHIRAN, O=QHIRAN Studio, OU=Trinity Live Studio, C=ID".to_string(),
            thumbprint_sha1: "7C3537784DC6BFE21916ED5C0F7CDF42DD0BD739".to_string(),
            algorithm: "sha256RSA".to_string(),
            timestamper: "DigiCert SHA256 RSA4096 Timestamp Responder".to_string(),
            exe_path: "Trinity Live Studio.exe".to_string(),
            exe_sha256: "A7F91E3C8B2D40F561E84D9C20A314B6E8D1C42F99107B3A5E2C8D4F1A609C7B".to_string(),
        },
    });
}

#[cfg(feature = "guide-capture")]
fn configure_scene_for_step(state: &mut AppState, step: usize) {
    // Reset all modal dialogs & toast by default
    state.board_scanner_open = false;
    state.profile_dialog_open = false;
    state.simulator.open = false;
    state.wiring_dialog_open = false;
    state.signature_dialog_open = false;
    state.toast = None;
    state.config.data_mut().ui_theme = UiThemeMode::Light;

    match step {
        0 => {
            state.current_page = NavPage::LiveMonitor;
        }
        1 => {
            state.current_page = NavPage::LiveMonitor;
            state.toast = Some(crate::state::ToastBanner {
                is_error: false,
                message: "Terhubung ke ESP32 USB Direct (COM3) — seluruh 12 channel aktuator siap siaran!".to_string(),
                created_at: Instant::now(),
            });
        }
        2 => {
            state.current_page = NavPage::LiveMonitor;
            state.config.data_mut().ui_theme = UiThemeMode::Dark;
            state.toast = Some(crate::state::ToastBanner {
                is_error: true,
                message: "Contoh notifikasi peringatan melayang di atas layar utama tanpa menggeser tata letak.".to_string(),
                created_at: Instant::now(),
            });
        }
        3 => {
            state.current_page = NavPage::Esp32Device;
        }
        4 => {
            state.current_page = NavPage::Esp32Device;
            state.board_scanner_open = true;
        }
        5 => {
            state.current_page = NavPage::Actuator;
            state.actuator_tab = ActuatorSubTab::Outputs;
            if let Some(first) = state.config.data().relays.first().cloned() {
                state.relay_form = RelayEditorForm::from_relay(0, &first);
            }
        }
        6 => {
            state.current_page = NavPage::Actuator;
            state.actuator_tab = ActuatorSubTab::TriggerRules;
            if let Some(first) = state.config.data().trigger_rules.first().cloned() {
                state.rule_form = RuleEditorForm::from_rule(0, &first);
            }
        }
        7 => {
            state.current_page = NavPage::Actuator;
            state.actuator_tab = ActuatorSubTab::Outputs;
            state.profile_dialog_open = true;
        }
        8 => {
            state.current_page = NavPage::Actuator;
            state.actuator_tab = ActuatorSubTab::TriggerRules;
            state.simulator.open = true;
            state.simulator.event = iot_core::EventType::Gift;
            state.simulator.value = 200;
        }
        9 => {
            state.current_page = NavPage::Actuator;
            state.wiring_dialog_open = true;
        }
        10 => {
            state.current_page = NavPage::Settings;
        }
        _ => {
            state.current_page = NavPage::Settings;
            state.signature_dialog_open = true;
        }
    }
}
