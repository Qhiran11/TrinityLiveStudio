//! Engine pencocokan aturan pemicu (Exact, Min, Range, Multiple, GiftName, Kombo)
//! sekaligus rate limiter anti-spam per channel (`IGNORE`, `EXTEND`, `QUEUE`) dan dry-run simulator.

use std::collections::HashMap;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::relay::{
    validate_relays_list, validate_trigger_rules_list, EventType, MatchMode, RelayConfig, SpamMode,
    TargetMode, TriggerRule, MIN_DURATION_MS,
};

pub const DEFAULT_MIN_WIRE_INTERVAL_MS: u32 = 120;
pub const DEFAULT_FALLBACK_INTERVAL_MS: u32 = 250;

/// Satu aksi dispatch ke ESP32 yang dihasilkan oleh sebuah aturan pemicu atau legacy relay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DispatchAction {
    /// ID yang dikirim melalui wire (`["ALL"]` jika `target_mode == All` dan seluruh channel aktif terpicu).
    pub ids: Vec<String>,
    /// Daftar ID channel riil yang terpicu.
    pub resolved_ids: Vec<String>,
    /// Nama tampilan channel untuk logging/UI.
    pub relay_names: Vec<String>,
    /// Durasi override (`0` berarti gunakan durasi bawaan masing-masing channel di ESP32).
    pub duration_ms: u32,
    /// Nama aturan pemicu (atau nama event pada mode legacy).
    pub rule_name: String,
}

/// Hasil evaluasi sebuah event TikTok LIVE oleh [`RelayEventRateLimiter`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluationResult {
    pub should_forward: bool,
    pub triggered: Vec<String>,
    pub dispatches: Vec<DispatchAction>,
    pub matched_rules: Vec<String>,
    pub reason: String,
}

/// Statistik ringkas rate limiter untuk ditampilkan di dashboard & diagnostik.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimiterStats {
    pub forwarded: u64,
    pub suppressed: u64,
    pub active_rules: usize,
    pub active_triggers: usize,
}

/// Hasil pratinjau dry-run dari [`RelayEventRateLimiter::simulate_match`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulationMatch {
    pub rule_name: String,
    pub ids: Vec<String>,
    pub resolved_ids: Vec<String>,
    pub relay_names: Vec<String>,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, Default)]
struct ChannelState {
    is_active: bool,
    activated_at: f64,
    active_until: f64,
    cooldown_until: f64,
    counter: u32,
    queued: u32,
}

#[derive(Debug, Clone, Default)]
struct RuleState {
    counter: u32,
    cooldown_until: f64,
}

/// Engine evaluasi aturan pemicu & kombo + rate limiter anti-spam sebelum mengirim ke ESP32.
#[derive(Debug, Clone)]
pub struct RelayEventRateLimiter {
    min_wire_interval_s: f64,
    fallback_interval_s: f64,
    epoch: Instant,
    relays: Vec<RelayConfig>,
    relays_by_id: HashMap<String, usize>,
    trigger_rules: Vec<TriggerRule>,
    channel_states: HashMap<String, ChannelState>,
    rule_states: HashMap<String, RuleState>,
    last_sent_by_event: HashMap<EventType, f64>,
    forwarded_count: u64,
    suppressed_count: u64,
}

impl Default for RelayEventRateLimiter {
    fn default() -> Self {
        Self::with_defaults(&[], None)
    }
}

impl RelayEventRateLimiter {
    /// Membuat instance dengan interval wire & fallback kustom.
    pub fn new(
        relays: &[RelayConfig],
        trigger_rules: Option<&[TriggerRule]>,
        min_wire_interval_ms: u32,
        fallback_interval_ms: u32,
    ) -> Self {
        let mut instance = Self {
            min_wire_interval_s: f64::from(min_wire_interval_ms) / 1000.0,
            fallback_interval_s: f64::from(fallback_interval_ms) / 1000.0,
            epoch: Instant::now(),
            relays: Vec::new(),
            relays_by_id: HashMap::new(),
            trigger_rules: Vec::new(),
            channel_states: HashMap::new(),
            rule_states: HashMap::new(),
            last_sent_by_event: HashMap::new(),
            forwarded_count: 0,
            suppressed_count: 0,
        };
        instance.sync_rules(relays, trigger_rules);
        instance
    }

    /// Membuat instance dengan interval standar (`120 ms` wire throttle, `250 ms` fallback).
    pub fn with_defaults(relays: &[RelayConfig], trigger_rules: Option<&[TriggerRule]>) -> Self {
        Self::new(
            relays,
            trigger_rules,
            DEFAULT_MIN_WIRE_INTERVAL_MS,
            DEFAULT_FALLBACK_INTERVAL_MS,
        )
    }

    /// Interval fallback (detik) yang dikonfigurasi.
    pub fn fallback_interval_secs(&self) -> f64 {
        self.fallback_interval_s
    }

    /// Memperbarui daftar output relay & aturan pemicu/kombo aktif secara atomik.
    pub fn sync_rules(&mut self, relays: &[RelayConfig], trigger_rules: Option<&[TriggerRule]>) {
        self.relays = validate_relays_list(relays).unwrap_or_default();
        self.relays_by_id = self
            .relays
            .iter()
            .enumerate()
            .map(|(idx, r)| (r.id.clone(), idx))
            .collect();
        self.channel_states = self
            .relays
            .iter()
            .map(|r| (r.id.clone(), ChannelState::default()))
            .collect();

        self.trigger_rules = match trigger_rules {
            Some(rules) => validate_trigger_rules_list(rules, None).unwrap_or_default(),
            None => Vec::new(),
        };
        self.rule_states = self
            .trigger_rules
            .iter()
            .map(|tr| (tr.id.clone(), RuleState::default()))
            .collect();
    }

    /// Mengambil statistik evaluasi saat ini.
    pub fn get_stats(&self) -> RateLimiterStats {
        RateLimiterStats {
            forwarded: self.forwarded_count,
            suppressed: self.suppressed_count,
            active_rules: self.relays.iter().filter(|r| r.enabled).count(),
            active_triggers: self.trigger_rules.iter().filter(|tr| tr.enabled).count(),
        }
    }

    /// Mengevaluasi event TikTok LIVE menggunakan jam monotonic saat ini.
    pub fn should_forward_now(
        &mut self,
        event_type: EventType,
        value: u32,
        gift_name: &str,
    ) -> EvaluationResult {
        let now_secs = self.epoch.elapsed().as_secs_f64();
        self.should_forward(event_type, value, gift_name, now_secs)
    }

    /// Mengevaluasi event TikTok LIVE pada waktu deterministik `now_secs`.
    pub fn should_forward(
        &mut self,
        event_type: EventType,
        value: u32,
        gift_name: &str,
        now_secs: f64,
    ) -> EvaluationResult {
        let val = value.max(1);
        if !self.trigger_rules.is_empty() {
            self.evaluate_trigger_rules(event_type, val, gift_name, now_secs)
        } else {
            self.evaluate_legacy_relays(event_type, val, now_secs)
        }
    }

    /// Pratinjau dry-run tanpa mengubah state aktif untuk simulator aturan di UI.
    pub fn simulate_match(
        &self,
        event_type: EventType,
        value: u32,
        gift_name: &str,
    ) -> Vec<SimulationMatch> {
        let val = value.max(1);
        let mut matches = Vec::new();

        if self.trigger_rules.is_empty() {
            for relay in &self.relays {
                if !relay.enabled || relay.event != event_type {
                    continue;
                }
                if val >= relay.min_threshold {
                    matches.push(SimulationMatch {
                        rule_name: format!("Legacy: {}", relay.name),
                        ids: vec![relay.id.clone()],
                        resolved_ids: vec![relay.id.clone()],
                        relay_names: vec![relay.name.clone()],
                        duration_ms: relay.duration_ms,
                    });
                }
            }
            return matches;
        }

        for tr in &self.trigger_rules {
            if !tr.enabled || tr.event != event_type {
                continue;
            }
            let mut temp_state = RuleState::default();
            if !Self::rule_matches(tr, &mut temp_state, val, gift_name) {
                continue;
            }
            let target_indices = self.resolve_rule_target_indices(tr);
            if target_indices.is_empty() {
                continue;
            }
            let resolved_ids: Vec<String> = target_indices
                .iter()
                .filter_map(|&idx| self.relays.get(idx).map(|r| r.id.clone()))
                .collect();
            let relay_names: Vec<String> = target_indices
                .iter()
                .filter_map(|&idx| self.relays.get(idx).map(|r| r.name.clone()))
                .collect();
            let ids = if tr.target_mode == TargetMode::All {
                vec!["ALL".to_string()]
            } else {
                resolved_ids.clone()
            };
            matches.push(SimulationMatch {
                rule_name: tr.name.clone(),
                ids,
                resolved_ids,
                relay_names,
                duration_ms: tr.duration_override_ms,
            });
        }

        matches
    }

    fn evaluate_trigger_rules(
        &mut self,
        ev: EventType,
        val: u32,
        gift_name: &str,
        now: f64,
    ) -> EvaluationResult {
        if self.relays.is_empty() {
            self.suppressed_count += 1;
            return EvaluationResult {
                should_forward: false,
                triggered: Vec::new(),
                dispatches: Vec::new(),
                matched_rules: Vec::new(),
                reason: "no_actuator_configured".to_string(),
            };
        }

        let mut dispatches = Vec::new();
        let mut triggered_names = Vec::new();
        let mut matched_rule_names = Vec::new();
        let mut reasons: Vec<&'static str> = Vec::new();

        let rule_count = self.trigger_rules.len();
        for idx in 0..rule_count {
            let Some(tr) = self.trigger_rules.get(idx).cloned() else {
                continue;
            };
            if !tr.enabled || tr.event != ev {
                continue;
            }

            match self.try_eval_single_rule(&tr, val, gift_name, now) {
                Ok(dispatch) => {
                    matched_rule_names.push(tr.name);
                    triggered_names.extend(dispatch.relay_names.iter().cloned());
                    dispatches.push(dispatch);
                }
                Err(reason) => {
                    reasons.push(reason);
                }
            }
        }

        if dispatches.is_empty() {
            self.suppressed_count += 1;
            let reason = reasons.first().copied().unwrap_or("no_matching_rule");
            return EvaluationResult {
                should_forward: false,
                triggered: Vec::new(),
                dispatches: Vec::new(),
                matched_rules: Vec::new(),
                reason: reason.to_string(),
            };
        }

        if self.is_wire_throttled(ev, now) {
            self.suppressed_count += 1;
            return EvaluationResult {
                should_forward: false,
                triggered: triggered_names,
                dispatches,
                matched_rules: matched_rule_names,
                reason: "wire_burst_throttle".to_string(),
            };
        }

        self.last_sent_by_event.insert(ev, now);
        self.forwarded_count += 1;
        EvaluationResult {
            should_forward: true,
            triggered: triggered_names,
            dispatches,
            matched_rules: matched_rule_names,
            reason: "ok".to_string(),
        }
    }

    fn try_eval_single_rule(
        &mut self,
        tr: &TriggerRule,
        val: u32,
        gift_name: &str,
        now: f64,
    ) -> Result<DispatchAction, &'static str> {
        {
            let r_state = self.rule_states.entry(tr.id.clone()).or_default();
            if !Self::rule_matches(tr, r_state, val, gift_name) {
                return Err("below_threshold");
            }
            if r_state.cooldown_until > now {
                return Err("rule_cooldown");
            }
        }

        let target_indices = self.resolve_rule_target_indices(tr);
        if target_indices.is_empty() {
            return Err("no_enabled_target");
        }

        let mut fired_ids = Vec::new();
        let mut fired_names = Vec::new();
        let mut chan_reasons: Vec<&'static str> = Vec::new();

        for &relay_idx in &target_indices {
            let Some(relay) = self.relays.get(relay_idx).cloned() else {
                continue;
            };
            let (fired, reason) =
                self.evaluate_channel_timing(&relay, tr.duration_override_ms, now);
            if fired {
                fired_ids.push(relay.id);
                fired_names.push(relay.name);
            } else {
                chan_reasons.push(reason);
            }
        }

        if fired_ids.is_empty() {
            return Err(chan_reasons.first().copied().unwrap_or("cooldown"));
        }

        if tr.cooldown_ms > 0 {
            let r_state = self.rule_states.entry(tr.id.clone()).or_default();
            r_state.cooldown_until = now + (f64::from(tr.cooldown_ms) / 1000.0);
        }

        let wire_ids =
            if tr.target_mode == TargetMode::All && fired_ids.len() == target_indices.len() {
                vec!["ALL".to_string()]
            } else {
                fired_ids.clone()
            };

        Ok(DispatchAction {
            ids: wire_ids,
            resolved_ids: fired_ids,
            relay_names: fired_names,
            duration_ms: tr.duration_override_ms,
            rule_name: tr.name.clone(),
        })
    }

    fn resolve_rule_target_indices(&self, tr: &TriggerRule) -> Vec<usize> {
        if tr.target_mode == TargetMode::All {
            return self
                .relays
                .iter()
                .enumerate()
                .filter_map(|(idx, r)| r.enabled.then_some(idx))
                .collect();
        }

        let mut targets = Vec::new();
        for rid in &tr.target_ids {
            if let Some(&idx) = self.relays_by_id.get(rid) {
                if self.relays.get(idx).is_some_and(|r| r.enabled) {
                    targets.push(idx);
                }
            }
        }
        targets
    }

    fn rule_matches(tr: &TriggerRule, state: &mut RuleState, val: u32, gift_name: &str) -> bool {
        match tr.match_mode {
            MatchMode::Exact => val == tr.min_value,
            MatchMode::Min => val >= tr.min_value,
            MatchMode::Range => (tr.min_value..=tr.max_value).contains(&val),
            MatchMode::GiftName => {
                let needle = tr.gift_name.trim().to_lowercase();
                !needle.is_empty() && gift_name.trim().to_lowercase().contains(&needle)
            }
            MatchMode::Multiple => {
                state.counter = state.counter.saturating_add(val);
                if state.counter < tr.min_value {
                    return false;
                }
                state.counter %= tr.min_value.max(1);
                true
            }
        }
    }

    fn evaluate_legacy_relays(&mut self, ev: EventType, val: u32, now: f64) -> EvaluationResult {
        let matching_indices: Vec<usize> = self
            .relays
            .iter()
            .enumerate()
            .filter_map(|(idx, r)| (r.enabled && r.event == ev).then_some(idx))
            .collect();

        if matching_indices.is_empty() {
            self.suppressed_count += 1;
            return EvaluationResult {
                should_forward: false,
                triggered: Vec::new(),
                dispatches: Vec::new(),
                matched_rules: Vec::new(),
                reason: "no_actuator_configured".to_string(),
            };
        }

        let mut triggered = Vec::new();
        let mut triggered_ids = Vec::new();
        let mut reasons: Vec<&'static str> = Vec::new();

        for idx in matching_indices {
            let Some(relay) = self.relays.get(idx).cloned() else {
                continue;
            };
            let (fired, reason) = self.evaluate_legacy_single_relay(&relay, ev, val, now);
            if fired {
                triggered.push(relay.name);
                triggered_ids.push(relay.id);
            } else {
                reasons.push(reason);
            }
        }

        if triggered.is_empty() {
            self.suppressed_count += 1;
            let reason = reasons.first().copied().unwrap_or("cooldown");
            return EvaluationResult {
                should_forward: false,
                triggered: Vec::new(),
                dispatches: Vec::new(),
                matched_rules: Vec::new(),
                reason: reason.to_string(),
            };
        }

        if self.is_wire_throttled(ev, now) {
            self.suppressed_count += 1;
            return EvaluationResult {
                should_forward: false,
                triggered,
                dispatches: Vec::new(),
                matched_rules: Vec::new(),
                reason: "wire_burst_throttle".to_string(),
            };
        }

        self.last_sent_by_event.insert(ev, now);
        self.forwarded_count += 1;
        let dispatch = DispatchAction {
            ids: triggered_ids.clone(),
            resolved_ids: triggered_ids,
            relay_names: triggered.clone(),
            duration_ms: 0,
            rule_name: ev.as_str().to_string(),
        };
        EvaluationResult {
            should_forward: true,
            triggered,
            dispatches: vec![dispatch],
            matched_rules: Vec::new(),
            reason: "ok".to_string(),
        }
    }

    fn evaluate_legacy_single_relay(
        &mut self,
        relay: &RelayConfig,
        ev: EventType,
        val: u32,
        now: f64,
    ) -> (bool, &'static str) {
        let state = self.channel_states.entry(relay.id.clone()).or_default();
        Self::advance_state(relay, state, now);

        if !Self::passes_legacy_threshold(relay, state, ev, val) {
            return (false, "below_threshold");
        }

        let duration_s = f64::from(relay.duration_ms) / 1000.0;
        Self::apply_channel_timing(relay, state, duration_s, now)
    }

    fn evaluate_channel_timing(
        &mut self,
        relay: &RelayConfig,
        duration_override_ms: u32,
        now: f64,
    ) -> (bool, &'static str) {
        let state = self.channel_states.entry(relay.id.clone()).or_default();
        Self::advance_state(relay, state, now);

        let effective_ms = if duration_override_ms >= MIN_DURATION_MS {
            duration_override_ms
        } else {
            relay.duration_ms
        };
        let duration_s = f64::from(effective_ms) / 1000.0;
        Self::apply_channel_timing(relay, state, duration_s, now)
    }

    fn apply_channel_timing(
        relay: &RelayConfig,
        state: &mut ChannelState,
        duration_s: f64,
        now: f64,
    ) -> (bool, &'static str) {
        let max_dur_s = duration_s.max(f64::from(relay.max_duration_ms) / 1000.0);

        if state.is_active {
            return Self::handle_active_spam(relay, state, duration_s, max_dur_s);
        }

        if state.cooldown_until > now {
            if relay.spam_mode == SpamMode::Queue && state.queued < relay.max_queue {
                state.queued += 1;
                return (true, "queued_during_cooldown");
            }
            return (false, "cooldown");
        }

        state.is_active = true;
        state.activated_at = now;
        state.active_until = now + duration_s;
        (true, "activated")
    }

    fn advance_state(relay: &RelayConfig, state: &mut ChannelState, now: f64) {
        let cooldown_s = f64::from(relay.cooldown_ms) / 1000.0;
        let duration_s = f64::from(relay.duration_ms) / 1000.0;

        if state.is_active && now >= state.active_until {
            state.is_active = false;
            state.cooldown_until = if cooldown_s > 0.0 {
                state.active_until + cooldown_s
            } else {
                0.0
            };
        }

        if !state.is_active && state.queued > 0 && now >= state.cooldown_until {
            state.queued -= 1;
            state.is_active = true;
            state.activated_at = now;
            state.active_until = now + duration_s;
        }
    }

    fn passes_legacy_threshold(
        relay: &RelayConfig,
        state: &mut ChannelState,
        ev: EventType,
        val: u32,
    ) -> bool {
        let threshold = relay.min_threshold;
        if ev == EventType::Gift {
            return val >= threshold;
        }
        state.counter = state.counter.saturating_add(val);
        if state.counter < threshold {
            return false;
        }
        state.counter = 0;
        true
    }

    fn handle_active_spam(
        relay: &RelayConfig,
        state: &mut ChannelState,
        duration_s: f64,
        max_dur_s: f64,
    ) -> (bool, &'static str) {
        match relay.spam_mode {
            SpamMode::Extend => {
                let hard_cap = state.activated_at + max_dur_s;
                if state.active_until >= hard_cap {
                    return (false, "max_duration_reached");
                }
                state.active_until = (state.active_until + duration_s).min(hard_cap);
                (true, "extended")
            }
            SpamMode::Queue => {
                if state.queued < relay.max_queue {
                    state.queued += 1;
                    (true, "queued")
                } else {
                    (false, "queue_full")
                }
            }
            SpamMode::Ignore => (false, "active_ignore"),
        }
    }

    fn is_wire_throttled(&self, ev: EventType, now: f64) -> bool {
        if self.min_wire_interval_s <= 0.0 {
            return false;
        }
        self.last_sent_by_event
            .get(&ev)
            .is_some_and(|&last_sent| (now - last_sent) < self.min_wire_interval_s)
    }
}
