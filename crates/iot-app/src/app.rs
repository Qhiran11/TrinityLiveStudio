//! `TrinityStudioApp` — Root Shell aplikasi desktop minimalis `egui`/`eframe`:
//! Left Navigation Sidebar (220 px), Header Ringkas, Splash Screen animasi,
//! 4 Halaman Utama, 5 Dialog Modal, dan Graceful Shutdown bersih.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Margin, RichText, Stroke, TextureHandle};
use iot_core::{format_time, AppConfig, RateLimiterStats, StreamerDatabase};
use iot_esp32::{ActiveTransport, LineEnding};

use crate::bridge::{ActivityLogEntry, BackendBridge, LogLevel, UiCommand, UiEvent};
use crate::splash::{load_logo_texture, SplashPlayer};
use crate::state::{
    ActuatorSubTab, AppState, NavPage, RelayEditorForm, RuleEditorForm, SerialLogLine,
    SimulatorState,
};
use crate::theme::{
    apply_obsidian_theme, create_studio_grain_texture, danger_button, gold_divider,
    paint_studio_backdrop, paint_top_metallic_lip, status_pill, BG_CANVAS, BG_SIDEBAR,
    BG_SURFACE_HI, BORDER_GOLD_SOFT, BORDER_SUBTLE, BRAND_GOLD, BRAND_GOLD_LIGHT, BRAND_ROSE,
    CLIENT_BRAND_NAME, CLIENT_BRAND_SUB, CREATOR_CREDIT, STATUS_ERR, STATUS_OK, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::views;

const TOAST_LIFETIME: Duration = Duration::from_millis(5_500);

pub struct TrinityStudioApp {
    state: AppState,
    splash: SplashPlayer,
    logo_texture: Option<TextureHandle>,
    grain_texture: TextureHandle,
}

impl TrinityStudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, String> {
        apply_obsidian_theme(&cc.egui_ctx);

        let config = AppConfig::load_or_default(None);
        let streamer_db = Arc::new(
            StreamerDatabase::open(None)
                .or_else(|_| StreamerDatabase::open_in_memory())
                .map_err(|e| format!("Gagal membuka database streamer: {e}"))?,
        );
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

        let state = AppState {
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

        if auto_detect_startup && !auto_detect_targets.is_empty() {
            state.bridge.send(UiCommand::DetectLiveFromDb {
                usernames: auto_detect_targets,
            });
        }

        let external_splash = external_asset_override("splash.gif");
        let splash = SplashPlayer::load(external_splash.as_deref());
        let logo_texture = load_logo_texture(&cc.egui_ctx);
        let grain_texture = create_studio_grain_texture(&cc.egui_ctx);

        Ok(Self {
            state,
            splash,
            logo_texture,
            grain_texture,
        })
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

    fn show_left_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("trinity_left_sidebar")
            .resizable(false)
            .exact_width(220.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(14, 16)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect().expand2(egui::vec2(14.0_f32, 16.0_f32));
                paint_studio_backdrop(
                    ui,
                    Some(&self.grain_texture),
                    panel_rect,
                    Some(egui::pos2(
                        panel_rect.left() + 42.0_f32,
                        panel_rect.top() + 36.0_f32,
                    )),
                );

                // Brand Header Klien: Trinity Rise Agency (Emblem + Native Crisp Typography)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if let Some(logo) = &self.logo_texture {
                        let resp = ui.image((logo.id(), egui::vec2(40.0, 40.0)));
                        // Bingkai pendaran emas halus di sekeliling ikon brand
                        ui.painter().rect_stroke(
                            resp.rect.expand(1.0_f32),
                            egui::CornerRadius::same(9),
                            Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(0xDF, 0xC3, 0x88, 70),
                            ),
                            egui::StrokeKind::Outside,
                        );
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.5;
                        ui.label(
                            RichText::new(CLIENT_BRAND_NAME)
                                .size(14.5)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new(CLIENT_BRAND_SUB)
                                .size(9.5)
                                .strong()
                                .color(BRAND_GOLD),
                        );
                    });
                });

                ui.add_space(12.0);
                gold_divider(ui);
                ui.add_space(10.0);

                // 4 Item Navigasi Utama dengan Indikator Pil Emas Sampanye
                for page in NavPage::ALL {
                    let is_active = self.state.current_page == page;
                    let bg = if is_active {
                        Color32::from_rgba_unmultiplied(0xDF, 0xC3, 0x88, 22)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let txt_col = if is_active {
                        BRAND_GOLD_LIGHT
                    } else {
                        TEXT_SECONDARY
                    };

                    let btn = egui::Button::new(
                        RichText::new(format!("   {}", page.title()))
                            .size(13.0)
                            .strong()
                            .color(txt_col),
                    )
                    .fill(bg)
                    .stroke(if is_active {
                        Stroke::new(1.0_f32, BORDER_GOLD_SOFT)
                    } else {
                        Stroke::NONE
                    })
                    .corner_radius(egui::CornerRadius::same(7));

                    let resp = ui.add_sized([ui.available_width(), 34.0], btn);
                    if is_active {
                        let r = resp.rect;
                        let pill = egui::Rect::from_min_size(
                            egui::pos2(r.left() + 4.0_f32, r.top() + 7.0_f32),
                            egui::vec2(3.0_f32, r.height() - 14.0_f32),
                        );
                        ui.painter()
                            .rect_filled(pill, egui::CornerRadius::same(2), BRAND_GOLD);
                    }
                    if resp.clicked() {
                        self.state.current_page = page;
                    }
                    ui.add_space(3.0);
                }

                // Footer Sidebar: Status Transport ESP32 + Kredit Halus QHIRAN
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    // Kredit halus pencipta (dapat diklik ke dialog About & Signature)
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(CREATOR_CREDIT).size(10.0).color(TEXT_MUTED),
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
                    gold_divider(ui);
                    ui.add_space(8.0);

                    // Kartu Ringkas Transport ESP32 bertekstur karbon hangat
                    let active = self.state.active_transport();
                    let usb_ok = self.state.is_usb_connected();
                    let wifi_ok = self.state.is_wifi_connected();

                    let usb_dot = if usb_ok { STATUS_OK } else { TEXT_MUTED };
                    let wifi_dot = if wifi_ok { STATUS_OK } else { TEXT_MUTED };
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
                        .fill(BG_SURFACE_HI)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new("TRANSPORT ESP32")
                                    .size(9.5)
                                    .strong()
                                    .color(BRAND_GOLD),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("●").color(usb_dot).size(10.0));
                                ui.label(
                                    RichText::new(format!("USB: {usb_port}"))
                                        .size(11.0)
                                        .color(TEXT_PRIMARY),
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("●").color(wifi_dot).size(10.0));
                                ui.label(
                                    RichText::new(format!("Wi-Fi: {wifi_ip}"))
                                        .size(11.0)
                                        .color(TEXT_SECONDARY),
                                );
                            });
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format!("Aktif: {}", active.label()))
                                    .size(10.5)
                                    .color(if active == ActiveTransport::None {
                                        TEXT_MUTED
                                    } else {
                                        BRAND_GOLD_LIGHT
                                    }),
                            );
                        });
                    paint_top_metallic_lip(ui, card_resp.response.rect, 8.0_f32);
                });
            });
    }

    fn show_top_header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("trinity_top_header")
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                let hdr_rect = ui.max_rect().expand2(egui::vec2(16.0_f32, 10.0_f32));
                paint_studio_backdrop(ui, Some(&self.grain_texture), hdr_rect, None);

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new(self.state.current_page.title())
                                .size(17.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new(self.state.current_page.subtitle())
                                .size(11.5)
                                .color(TEXT_SECONDARY),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(danger_button("■ Stop Darurat")).clicked() {
                            self.state.bridge.send(UiCommand::StopAllRelays);
                        }

                        ui.add_space(6.0);
                        let active = self.state.active_transport();
                        let (pill_text, pill_col) = match active {
                            ActiveTransport::UsbDirect => ("USB Direct Aktif", STATUS_OK),
                            ActiveTransport::WifiTcp => ("Wi-Fi TCP Aktif", STATUS_OK),
                            ActiveTransport::None => ("ESP32 Offline", TEXT_MUTED),
                        };
                        status_pill(ui, pill_text, pill_col);

                        if self.state.live_running {
                            ui.add_space(4.0);
                            status_pill(ui, "LIVE AKTIF", BRAND_ROSE);
                        }
                    });
                });
            });
    }

    fn show_toast_banner(&mut self, ui: &mut egui::Ui) {
        let Some(toast) = &self.state.toast else {
            return;
        };
        if toast.created_at.elapsed() > TOAST_LIFETIME {
            self.state.toast = None;
            return;
        }
        let color = if toast.is_error {
            STATUS_ERR
        } else {
            STATUS_OK
        };
        let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28);
        let msg = toast.message.clone();
        let mut dismiss = false;

        egui::Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.0_f32, color))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(Margin::symmetric(12, 7))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&msg).color(TEXT_PRIMARY).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✕").clicked() {
                            dismiss = true;
                        }
                    });
                });
            });
        ui.add_space(6.0);

        if dismiss {
            self.state.toast = None;
        }
    }
}

impl eframe::App for TrinityStudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_backend_events();

        if !self.splash.is_finished() {
            self.splash.show(ctx, self.logo_texture.as_ref());
            return;
        }

        self.show_left_sidebar(ctx);
        self.show_top_header(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_CANVAS)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                let bg_rect = ui.max_rect().expand(14.0_f32);
                paint_studio_backdrop(
                    ui,
                    Some(&self.grain_texture),
                    bg_rect,
                    Some(egui::pos2(
                        bg_rect.left() + 180.0_f32,
                        bg_rect.top() + 10.0_f32,
                    )),
                );
                self.show_toast_banner(ui);

                match self.state.current_page {
                    NavPage::LiveMonitor => views::home_view::show(ui, &mut self.state),
                    NavPage::Actuator => views::actuator_view::show(ui, &mut self.state),
                    NavPage::Esp32Device => views::device_view::show(ui, &mut self.state),
                    NavPage::Settings => views::settings_view::show(ui, &mut self.state),
                }
            });

        // 5 Modal Dialogs
        views::actuator_dialogs::show_all(ctx, &mut self.state);
        views::board_scanner::show(ctx, &mut self.state);
        views::signature_dialog::show(ctx, &mut self.state);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.state.config.save();
        self.state.bridge.send(UiCommand::Shutdown);
    }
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
