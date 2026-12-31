//! Halaman 2 — `Aktuator & Kombo`: Manajemen 2-Lapisan No-Code
//! (Sub-tab 1: 16 Channel Output & Pin Aman; Sub-tab 2: 32 Aturan Pemicu & Kombo).

use eframe::egui::{self, RichText, ScrollArea};
use iot_core::{
    validate_relay_entry, validate_relays_list, validate_trigger_rule, validate_trigger_rules_list,
    EventType, MatchMode, SpamMode, TargetMode, MAX_RELAYS, MAX_TRIGGER_RULES, SAFE_ESP32_PINS,
};

use crate::bridge::UiCommand;
use crate::state::{ActuatorSubTab, AppState, RelayEditorForm, RuleEditorForm};
use crate::theme::{
    danger_button, paint_top_metallic_lip, primary_button, subtle_button, surface_card,
    ThemePalette,
};

pub fn show(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    // 1. Toolbar Atas: Sub-tab + Dialogs + Sinkronisasi 2 Arah
    let tb_resp = surface_card(pal).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().button_padding = egui::vec2(9.0, 5.0);
        ui.horizontal_wrapped(|ui| {
            let relay_count = state.config.data().relays.len();
            let rule_count = state.config.data().trigger_rules.len();

            if ui
                .selectable_label(
                    state.actuator_tab == ActuatorSubTab::Outputs,
                    RichText::new(format!("1. Output & Pin ({relay_count}/{MAX_RELAYS})")).strong(),
                )
                .clicked()
            {
                state.actuator_tab = ActuatorSubTab::Outputs;
            }
            if ui
                .selectable_label(
                    state.actuator_tab == ActuatorSubTab::TriggerRules,
                    RichText::new(format!(
                        "2. Aturan & Kombo ({rule_count}/{MAX_TRIGGER_RULES})"
                    ))
                    .strong(),
                )
                .clicked()
            {
                state.actuator_tab = ActuatorSubTab::TriggerRules;
            }

            ui.separator();

            if ui.add(subtle_button(pal, "Simulasi")).clicked() {
                state.simulator.open = true;
            }
            if ui.add(subtle_button(pal, "Profil & Preset")).clicked() {
                state.profile_dialog_open = true;
            }
            if ui.add(subtle_button(pal, "Panduan Pin")).clicked() {
                state.wiring_dialog_open = true;
            }
            if ui.add(subtle_button(pal, "Baca ESP32")).clicked() {
                state.bridge.send(UiCommand::PullRelaysFromEsp32);
            }
            if ui.add(danger_button("Stop Semua")).clicked() {
                state.bridge.send(UiCommand::StopAllRelays);
            }

            if ui.add(primary_button(pal, "Simpan & Kirim")).clicked() {
                let relays = state.config.data().relays.clone();
                match validate_relays_list(&relays) {
                    Ok(valid) => {
                        state.config.data_mut().relays = valid.clone();
                        state.save_and_sync_config();
                        state.bridge.send(UiCommand::PushRelaysToEsp32(valid));
                    }
                    Err(err) => state.push_toast(true, err.to_string()),
                }
            }
        });
    });
    paint_top_metallic_lip(ui, pal, tb_resp.response.rect, 10.0_f32);

    ui.add_space(6.0);

    match state.actuator_tab {
        ActuatorSubTab::Outputs => show_outputs_split(ui, state, pal),
        ActuatorSubTab::TriggerRules => show_rules_split(ui, state, pal),
    }
}

fn show_outputs_split(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    let avail_w = ui.available_width();
    let avail_h = ui.available_height().max(260.0);
    let left_w = (avail_w * 0.56).max(320.0);
    let right_w = (avail_w - left_w - 8.0).max(260.0);

    ui.horizontal_top(|ui| {
        // Kiri: Daftar Channel Output
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                surface_card(pal).show(ui, |ui| {
                    ui.set_min_size(egui::vec2(ui.available_width(), avail_h - 24.0));
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Daftar Channel Output Aktuator")
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(subtle_button(pal, "+ Channel Baru")).clicked() {
                                state.relay_form = RelayEditorForm::default();
                            }
                        });
                    });
                    ui.add_space(6.0);

                    if state.config.data().relays.is_empty() {
                        ui.label(
                            RichText::new(
                                "Belum ada output relay. Tambahkan di panel kanan atau muat template di Profil & Preset.",
                            )
                            .color(pal.text_muted),
                        );
                    } else {
                        let mut edit_idx: Option<usize> = None;
                        let mut delete_idx: Option<usize> = None;
                        let mut toggle_idx: Option<usize> = None;
                        let mut test_req: Option<(i32, bool, u32)> = None;

                        ScrollArea::vertical().id_salt("relays_list_scroll").show(ui, |ui| {
                            for (idx, relay) in state.config.data().relays.iter().enumerate() {
                                let selected = state.relay_form.editing_index == Some(idx);
                                let stroke_col = if selected {
                                    pal.brand_gold
                                } else {
                                    pal.border_subtle
                                };
                                let item_resp = egui::Frame::new()
                                    .fill(pal.bg_surface_hi)
                                    .stroke(egui::Stroke::new(1.0_f32, stroke_col))
                                    .corner_radius(egui::CornerRadius::same(7))
                                    .inner_margin(egui::Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("GPIO {}", relay.pin))
                                                    .monospace()
                                                    .strong()
                                                    .color(pal.brand_gold_text),
                                            );
                                            ui.label(
                                                RichText::new(&relay.name)
                                                    .strong()
                                                    .color(if relay.enabled {
                                                        pal.text_primary
                                                    } else {
                                                        pal.text_muted
                                                    }),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui.small_button("Hapus").clicked() {
                                                        delete_idx = Some(idx);
                                                    }
                                                    if ui.small_button("Edit").clicked() {
                                                        edit_idx = Some(idx);
                                                    }
                                                    if ui.small_button("Test").clicked() {
                                                        test_req = Some((
                                                            relay.pin,
                                                            relay.active_low,
                                                            relay.duration_ms.min(5000),
                                                        ));
                                                    }
                                                    let tog_lbl =
                                                        if relay.enabled { "ON" } else { "OFF" };
                                                    let tog_col = if relay.enabled {
                                                        pal.status_ok
                                                    } else {
                                                        pal.text_muted
                                                    };
                                                    if ui
                                                        .small_button(
                                                            RichText::new(tog_lbl).color(tog_col),
                                                        )
                                                        .clicked()
                                                    {
                                                        toggle_idx = Some(idx);
                                                    }
                                                },
                                            );
                                        });
                                        let sub = format!(
                                            "ID: {} · {} ms · Jeda {} ms · {} · {}",
                                            relay.id,
                                            relay.duration_ms,
                                            relay.cooldown_ms,
                                            relay.spam_mode.as_str(),
                                            if relay.active_low {
                                                "Active-LOW"
                                            } else {
                                                "Active-HIGH"
                                            }
                                        );
                                        ui.label(
                                            RichText::new(sub)
                                                .size(11.0)
                                                .color(pal.text_secondary),
                                        );
                                        if !relay.note.is_empty() {
                                            ui.label(
                                                RichText::new(&relay.note)
                                                    .size(11.0)
                                                    .color(pal.text_muted),
                                            );
                                        }
                                    });
                                paint_top_metallic_lip(ui, pal, item_resp.response.rect, 8.0_f32);
                                ui.add_space(4.0);
                            }
                        });

                        if let Some(i) = edit_idx {
                            if let Some(r) = state.config.data().relays.get(i).cloned() {
                                state.relay_form = RelayEditorForm::from_relay(i, &r);
                            }
                        }
                        if let Some(i) = toggle_idx {
                            if let Some(r) = state.config.data_mut().relays.get_mut(i) {
                                r.enabled = !r.enabled;
                            }
                            state.save_and_sync_config();
                        }
                        if let Some(i) = delete_idx {
                            if i < state.config.data().relays.len() {
                                state.config.data_mut().relays.remove(i);
                                if state.relay_form.editing_index == Some(i) {
                                    state.relay_form = RelayEditorForm::default();
                                }
                                state.save_and_sync_config();
                            }
                        }
                        if let Some((pin, active_low, duration_ms)) = test_req {
                            state.bridge.send(UiCommand::TestSingleRelay {
                                pin,
                                active_low,
                                duration_ms,
                            });
                        }
                    }
                });
            },
        );

        ui.add_space(6.0);

        // Kanan: Panel Inspektor Editor Channel
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                surface_card(pal).show(ui, |ui| {
                    ui.set_min_size(egui::vec2(ui.available_width(), avail_h - 24.0));
                    let hdr = if state.relay_form.editing_index.is_some() {
                        "Edit Channel Output"
                    } else {
                        "Tambah Channel Output Baru"
                    };
                    ui.label(RichText::new(hdr).strong().color(pal.text_primary));
                    ui.add_space(6.0);

                    ScrollArea::vertical().id_salt("relay_editor_scroll").show(ui, |ui| {
                        egui::Grid::new("relay_form_grid")
                            .num_columns(2)
                            .spacing([10.0, 8.0])
                            .show(ui, |ui| {
                                ui.label("Nama Alat:");
                                ui.text_edit_singleline(&mut state.relay_form.name);
                                ui.end_row();

                                ui.label("Catatan Efek:");
                                ui.text_edit_singleline(&mut state.relay_form.note);
                                ui.end_row();

                                ui.label("Pin GPIO Aman:");
                                egui::ComboBox::from_id_salt("relay_pin_combo")
                                    .selected_text(
                                        SAFE_ESP32_PINS
                                            .iter()
                                            .find(|(p, _)| *p == state.relay_form.pin)
                                            .map_or_else(
                                                || format!("GPIO {}", state.relay_form.pin),
                                                |(_, lbl)| (*lbl).to_string(),
                                            ),
                                    )
                                    .show_ui(ui, |ui| {
                                        for &(pin, label) in SAFE_ESP32_PINS {
                                            ui.selectable_value(
                                                &mut state.relay_form.pin,
                                                pin,
                                                label,
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label("Logika Relay:");
                                ui.horizontal(|ui| {
                                    ui.radio_value(
                                        &mut state.relay_form.active_low,
                                        true,
                                        "Active-LOW",
                                    );
                                    ui.radio_value(
                                        &mut state.relay_form.active_low,
                                        false,
                                        "Active-HIGH",
                                    );
                                });
                                ui.end_row();

                                ui.label("Durasi Nyala (ms):");
                                ui.add(
                                    egui::DragValue::new(&mut state.relay_form.duration_ms)
                                        .range(50..=300_000)
                                        .speed(50),
                                );
                                ui.end_row();

                                ui.label("Jeda Cooldown (ms):");
                                ui.add(
                                    egui::DragValue::new(&mut state.relay_form.cooldown_ms)
                                        .range(0..=300_000)
                                        .speed(50),
                                );
                                ui.end_row();

                                ui.label("Mode Anti-Spam:");
                                egui::ComboBox::from_id_salt("relay_spam_combo")
                                    .selected_text(state.relay_form.spam_mode.label_id())
                                    .show_ui(ui, |ui| {
                                        for mode in SpamMode::ALL {
                                            ui.selectable_value(
                                                &mut state.relay_form.spam_mode,
                                                mode,
                                                mode.label_id(),
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label("Maks Durasi (ms):");
                                ui.add(
                                    egui::DragValue::new(&mut state.relay_form.max_duration_ms)
                                        .range(50..=300_000)
                                        .speed(100),
                                );
                                ui.end_row();

                                ui.label("Maks Antrean:");
                                ui.add(
                                    egui::DragValue::new(&mut state.relay_form.max_queue)
                                        .range(1..=20),
                                );
                                ui.end_row();

                                ui.label("Event Bawaan:");
                                egui::ComboBox::from_id_salt("relay_event_combo")
                                    .selected_text(state.relay_form.event.label_id())
                                    .show_ui(ui, |ui| {
                                        for ev in EventType::ALL {
                                            ui.selectable_value(
                                                &mut state.relay_form.event,
                                                ev,
                                                ev.label_id(),
                                            );
                                        }
                                    });
                                ui.end_row();
                            });

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let btn_lbl = if state.relay_form.editing_index.is_some() {
                                "Simpan Perubahan"
                            } else {
                                "+ Tambahkan Channel"
                            };
                            if ui.add(primary_button(pal, btn_lbl)).clicked() {
                                let fallback_idx = state.config.data().relays.len() + 1;
                                let draft = state.relay_form.to_relay();
                                match validate_relay_entry(&draft, fallback_idx) {
                                    Ok(norm) => {
                                        let mut list = state.config.data().relays.clone();
                                        if let Some(idx) = state.relay_form.editing_index {
                                            if let Some(slot) = list.get_mut(idx) {
                                                *slot = norm;
                                            }
                                        } else {
                                            list.push(norm);
                                        }
                                        match validate_relays_list(&list) {
                                            Ok(validated) => {
                                                state.config.data_mut().relays = validated;
                                                state.save_and_sync_config();
                                                state.relay_form = RelayEditorForm::default();
                                                state.push_toast(
                                                    false,
                                                    "Channel tersimpan. Tekan 'Simpan & Kirim' untuk menyinkronkan ke ESP32.",
                                                );
                                            }
                                            Err(err) => state.push_toast(true, err.to_string()),
                                        }
                                    }
                                    Err(err) => state.push_toast(true, err.to_string()),
                                }
                            }
                            if ui.add(subtle_button(pal, "Reset Form")).clicked() {
                                state.relay_form = RelayEditorForm::default();
                            }
                        });
                    });
                });
            },
        );
    });
}

fn show_rules_split(ui: &mut egui::Ui, state: &mut AppState, pal: &ThemePalette) {
    let avail_w = ui.available_width();
    let avail_h = ui.available_height().max(260.0);
    let left_w = (avail_w * 0.56).max(320.0);
    let right_w = (avail_w - left_w - 8.0).max(260.0);

    ui.horizontal_top(|ui| {
        // Kiri: Daftar Aturan Pemicu & Kombo
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                surface_card(pal).show(ui, |ui| {
                    ui.set_min_size(egui::vec2(ui.available_width(), avail_h - 24.0));
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Daftar Aturan Pemicu & Kombo")
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(subtle_button(pal, "+ Aturan Baru")).clicked() {
                                state.rule_form = RuleEditorForm::default();
                            }
                        });
                    });
                    ui.add_space(6.0);

                    if state.config.data().trigger_rules.is_empty() {
                        ui.label(
                            RichText::new(
                                "Belum ada aturan pemicu. Buat di sebelah kanan atau muat Template Interactive Chaos di Profil & Preset.",
                            )
                            .color(pal.text_muted),
                        );
                    } else {
                        let mut edit_idx: Option<usize> = None;
                        let mut del_idx: Option<usize> = None;
                        let mut tog_idx: Option<usize> = None;
                        let mut fire_req: Option<(Vec<String>, u32)> = None;

                        ScrollArea::vertical().id_salt("rules_list_scroll").show(ui, |ui| {
                            for (idx, tr) in state.config.data().trigger_rules.iter().enumerate() {
                                let selected = state.rule_form.editing_index == Some(idx);
                                let stroke_col = if selected {
                                    pal.brand_rose
                                } else {
                                    pal.border_subtle
                                };
                                let rule_resp = egui::Frame::new()
                                    .fill(pal.bg_surface_hi)
                                    .stroke(egui::Stroke::new(1.0_f32, stroke_col))
                                    .corner_radius(egui::CornerRadius::same(7))
                                    .inner_margin(egui::Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(tr.event.as_str())
                                                    .monospace()
                                                    .strong()
                                                    .color(pal.brand_rose),
                                            );
                                            ui.label(
                                                RichText::new(&tr.name)
                                                    .strong()
                                                    .color(if tr.enabled {
                                                        pal.text_primary
                                                    } else {
                                                        pal.text_muted
                                                    }),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui.small_button("Hapus").clicked() {
                                                        del_idx = Some(idx);
                                                    }
                                                    if ui.small_button("Edit").clicked() {
                                                        edit_idx = Some(idx);
                                                    }
                                                    if ui.small_button("Picu").clicked() {
                                                        let ids =
                                                            if tr.target_mode == TargetMode::All {
                                                                vec!["ALL".to_string()]
                                                            } else {
                                                                tr.target_ids.clone()
                                                            };
                                                        fire_req =
                                                            Some((ids, tr.duration_override_ms));
                                                    }
                                                    let tog_lbl =
                                                        if tr.enabled { "ON" } else { "OFF" };
                                                    let tog_col = if tr.enabled {
                                                        pal.status_ok
                                                    } else {
                                                        pal.text_muted
                                                    };
                                                    if ui
                                                        .small_button(
                                                            RichText::new(tog_lbl).color(tog_col),
                                                        )
                                                        .clicked()
                                                    {
                                                        tog_idx = Some(idx);
                                                    }
                                                },
                                            );
                                        });
                                        let target_desc = if tr.target_mode == TargetMode::All {
                                            "Target: SEMUA PERANGKAT".to_string()
                                        } else {
                                            format!("Target: {}", tr.target_ids.join(", "))
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "{} ({}) · {target_desc}",
                                                tr.match_mode.label_id(),
                                                tr.min_value
                                            ))
                                            .size(11.0)
                                            .color(pal.text_secondary),
                                        );
                                    });
                                paint_top_metallic_lip(ui, pal, rule_resp.response.rect, 8.0_f32);
                                ui.add_space(4.0);
                            }
                        });

                        if let Some(i) = edit_idx {
                            if let Some(tr) = state.config.data().trigger_rules.get(i).cloned() {
                                state.rule_form = RuleEditorForm::from_rule(i, &tr);
                            }
                        }
                        if let Some(i) = tog_idx {
                            if let Some(tr) = state.config.data_mut().trigger_rules.get_mut(i) {
                                tr.enabled = !tr.enabled;
                            }
                            state.save_and_sync_config();
                        }
                        if let Some(i) = del_idx {
                            if i < state.config.data().trigger_rules.len() {
                                state.config.data_mut().trigger_rules.remove(i);
                                if state.rule_form.editing_index == Some(i) {
                                    state.rule_form = RuleEditorForm::default();
                                }
                                state.save_and_sync_config();
                            }
                        }
                        if let Some((ids, dur)) = fire_req {
                            state.bridge.send(UiCommand::TriggerRelaysManual {
                                target_ids: ids,
                                duration_ms: dur,
                                force: true,
                            });
                        }
                    }
                });
            },
        );

        ui.add_space(6.0);

        // Kanan: Editor Aturan Pemicu & Kombo
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                surface_card(pal).show(ui, |ui| {
                    ui.set_min_size(egui::vec2(ui.available_width(), avail_h - 24.0));
                    let hdr = if state.rule_form.editing_index.is_some() {
                        "Edit Aturan Pemicu"
                    } else {
                        "Buat Aturan Pemicu / Kombo"
                    };
                    ui.label(RichText::new(hdr).strong().color(pal.text_primary));
                    ui.add_space(6.0);

                    ScrollArea::vertical().id_salt("rule_editor_scroll").show(ui, |ui| {
                        egui::Grid::new("rule_form_grid")
                            .num_columns(2)
                            .spacing([10.0, 8.0])
                            .show(ui, |ui| {
                                ui.label("Nama Aturan:");
                                ui.text_edit_singleline(&mut state.rule_form.name);
                                ui.end_row();

                                ui.label("Event TikTok:");
                                egui::ComboBox::from_id_salt("rule_event_combo")
                                    .selected_text(state.rule_form.event.label_id())
                                    .show_ui(ui, |ui| {
                                        for ev in EventType::ALL {
                                            ui.selectable_value(
                                                &mut state.rule_form.event,
                                                ev,
                                                ev.label_id(),
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label("Mode Pencocokan:");
                                egui::ComboBox::from_id_salt("rule_match_combo")
                                    .selected_text(state.rule_form.match_mode.label_id())
                                    .show_ui(ui, |ui| {
                                        for mm in MatchMode::ALL {
                                            ui.selectable_value(
                                                &mut state.rule_form.match_mode,
                                                mm,
                                                mm.label_id(),
                                            );
                                        }
                                    });
                                ui.end_row();

                                if state.rule_form.match_mode == MatchMode::GiftName {
                                    ui.label("Nama Gift:");
                                    ui.text_edit_singleline(&mut state.rule_form.gift_name);
                                    ui.end_row();
                                } else {
                                    ui.label("Nilai Target / Min:");
                                    ui.add(
                                        egui::DragValue::new(&mut state.rule_form.min_value)
                                            .range(1..=1_000_000),
                                    );
                                    ui.end_row();

                                    if state.rule_form.match_mode == MatchMode::Range {
                                        ui.label("Nilai Maksimum:");
                                        ui.add(
                                            egui::DragValue::new(&mut state.rule_form.max_value)
                                                .range(1..=1_000_000),
                                        );
                                        ui.end_row();
                                    }
                                }

                                ui.label("Mode Target:");
                                ui.horizontal(|ui| {
                                    ui.radio_value(
                                        &mut state.rule_form.target_mode,
                                        TargetMode::Selected,
                                        "Pilih Channel",
                                    );
                                    ui.radio_value(
                                        &mut state.rule_form.target_mode,
                                        TargetMode::All,
                                        "SEMUA CHANNEL",
                                    );
                                });
                                ui.end_row();

                                ui.label("Durasi Override (ms):");
                                ui.add(
                                    egui::DragValue::new(
                                        &mut state.rule_form.duration_override_ms,
                                    )
                                    .range(0..=300_000)
                                    .speed(50),
                                );
                                ui.end_row();

                                ui.label("Cooldown Aturan (ms):");
                                ui.add(
                                    egui::DragValue::new(&mut state.rule_form.cooldown_ms)
                                        .range(0..=300_000)
                                        .speed(50),
                                );
                                ui.end_row();
                            });

                        if state.rule_form.target_mode == TargetMode::Selected {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(
                                    "Pilih Channel Output (bisa lebih dari 1 untuk Kombo):",
                                )
                                .size(11.5)
                                .color(pal.text_secondary),
                            );
                            let relays_clone = state.config.data().relays.clone();
                            for relay in &relays_clone {
                                let mut checked =
                                    state.rule_form.target_ids.iter().any(|id| id == &relay.id);
                                if ui
                                    .checkbox(
                                        &mut checked,
                                        format!("{} (GPIO {})", relay.name, relay.pin),
                                    )
                                    .changed()
                                {
                                    if checked {
                                        state.rule_form.target_ids.push(relay.id.clone());
                                    } else {
                                        state.rule_form.target_ids.retain(|id| id != &relay.id);
                                    }
                                }
                            }
                        }

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let lbl = if state.rule_form.editing_index.is_some() {
                                "Simpan Perubahan"
                            } else {
                                "+ Tambahkan Aturan"
                            };
                            if ui.add(primary_button(pal, lbl)).clicked() {
                                let relays_ref = state.config.data().relays.clone();
                                let fallback_idx = state.config.data().trigger_rules.len() + 1;
                                let draft = state.rule_form.to_rule();
                                match validate_trigger_rule(&draft, fallback_idx, None) {
                                    Ok(norm) => {
                                        let mut list = state.config.data().trigger_rules.clone();
                                        if let Some(idx) = state.rule_form.editing_index {
                                            if let Some(slot) = list.get_mut(idx) {
                                                *slot = norm;
                                            }
                                        } else {
                                            list.push(norm);
                                        }
                                        match validate_trigger_rules_list(&list, Some(&relays_ref)) {
                                            Ok(valid) => {
                                                state.config.data_mut().trigger_rules = valid;
                                                state.save_and_sync_config();
                                                state.rule_form = RuleEditorForm::default();
                                                state.push_toast(
                                                    false,
                                                    "Aturan pemicu tersimpan & langsung aktif!",
                                                );
                                            }
                                            Err(err) => state.push_toast(true, err.to_string()),
                                        }
                                    }
                                    Err(err) => state.push_toast(true, err.to_string()),
                                }
                            }
                            if ui.add(subtle_button(pal, "Reset Form")).clicked() {
                                state.rule_form = RuleEditorForm::default();
                            }
                        });
                    });
                });
            },
        );
    });
}
