use crate::cmds::files::put_beside;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const SCORECARD_FILE: &str = "perf-scorecard.json";
pub const WINDOW_DAYS: usize = 30;
pub const RATCHET_STREAK: u32 = 3;
pub const MAX_AUTO_QUEUE_PER_DAY: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Percentile {
    pub p50: u64,
    pub p95: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockSums {
    pub cargo_lock_min: u64,
    pub ship_lock_min: u64,
    pub tools_land_lock_min: u64,
    pub legacy_lock_min: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppDay {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_cpu_tenths: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_cpu_p95_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_p50_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_p95_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_within_20s_tenths: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames_over: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_p95_mb: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayMetrics {
    pub day: String,
    pub pushes: u64,
    pub ship_min: Percentile,
    pub cargo_min: Percentile,
    pub wait_train_min: Percentile,
    pub session_build_min: Percentile,
    pub session_build_k: Percentile,
    pub locks: LockSums,
    pub tokens_per_shipped_k: u64,
    pub retry_park_pct: u64,
    pub overhead_pct: u64,
    pub app_spans_p95_ms: BTreeMap<String, u64>,
    pub slow_tests_s: BTreeMap<String, u64>,
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<AppDay>,
}

fn zero_when_absent(key: &str) -> bool {
    ["step:wait:", "fails:", "refusals:"]
        .iter()
        .any(|prefix| key.starts_with(prefix))
        || key == "overhead:pct"
        || key == "retries:pct"
}

fn measured(key: &str, observed: &BTreeMap<String, u64>, active: bool) -> Option<u64> {
    observed
        .get(key)
        .copied()
        .or_else(|| (active && zero_when_absent(key)).then_some(0))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetRule {
    pub limit: u64,
    pub floor: u64,
    pub streak: u32,
}

impl BudgetRule {
    pub fn new(limit: u64, floor: u64) -> Self {
        Self {
            limit,
            floor,
            streak: 0,
        }
    }

    pub fn record_day(&mut self, value: u64, active: bool) -> bool {
        if !active {
            return false;
        }
        if value <= self.limit {
            self.streak += 1;
            if self.streak >= RATCHET_STREAK {
                self.streak = 0;
                let next = (self.limit * 4 / 5).max(self.floor);
                let tightened = next < self.limit;
                self.limit = next;
                return tightened;
            }
        } else {
            self.streak = 0;
        }
        false
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budgets {
    pub rules: BTreeMap<String, BudgetRule>,
}

impl Default for Budgets {
    fn default() -> Self {
        let mut rules = BTreeMap::new();
        for (key, limit, floor) in [
            ("step:session:build", 30, 10),
            ("step:session:plan", 20, 5),
            ("step:session:*", 30, 10),
            ("step:cargo", 15, 3),
            ("step:ship", 20, 5),
            ("step:wait:train", 25, 5),
            ("step:wait:cargo-lock", 20, 5),
            ("step:wait:ship-lock", 20, 5),
            ("step:wait:tools-land-lock", 20, 5),
            ("step:wait:lock", 20, 5),
            ("tokens:session:build", 3_000, 1_000),
            ("tokens:session:plan", 5_000, 1_500),
            ("tokens:session:*", 8_000, 2_000),
            ("tokens:reply", 2_000, 500),
            ("tokens:agent:*", 3_000, 800),
            ("overhead:pct", 20, 5),
            ("retries:pct", 10, 2),
            ("app:rest-cpu", 20, 5),
            ("app:round-cpu", 4_000, 1_000),
            ("app:round", 20_000, 8_000),
            ("app:frames", 0, 0),
            ("app:memory", 300, 150),
        ] {
            rules.insert(key.to_string(), BudgetRule::new(limit, floor));
        }
        Self { rules }
    }
}

impl Budgets {
    pub fn ensure_defaults(&mut self) {
        for (key, rule) in Self::default().rules {
            self.rules.entry(key).or_insert(rule);
        }
    }

    pub fn limit_for(&self, key: &str) -> Option<u64> {
        if let Some(rule) = self.rules.get(key) {
            return Some(rule.limit);
        }
        let fallback = if key.starts_with("step:session:") {
            "step:session:*"
        } else if key.starts_with("tokens:session:") {
            "tokens:session:*"
        } else if key.starts_with("tokens:agent:") {
            "tokens:agent:*"
        } else if key.starts_with("step:wait:") {
            "step:wait:lock"
        } else {
            return None;
        };
        self.rules.get(fallback).map(|rule| rule.limit)
    }

    pub fn apply_day(&mut self, day: &DayMetrics, observed: &BTreeMap<String, u64>) -> Vec<String> {
        if !day.active {
            return Vec::new();
        }
        let mut tightened = Vec::new();
        for (key, rule) in &mut self.rules {
            if key.ends_with(":*") || key.starts_with("app:") {
                continue;
            }
            if let Some(val) = measured(key, observed, true) {
                if rule.record_day(val, true) {
                    tightened.push(format!("{key} -> {}", rule.limit));
                }
            }
        }
        tightened
    }

    pub fn apply_app_day(&mut self, observed: &BTreeMap<String, u64>) -> Vec<String> {
        let mut tightened = Vec::new();
        for (key, rule) in &mut self.rules {
            if !key.starts_with("app:") {
                continue;
            }
            if let Some(&val) = observed.get(key) {
                if rule.record_day(val, true) {
                    tightened.push(format!("{key} -> {}", rule.limit));
                }
            }
        }
        tightened
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackedFix {
    pub key: String,
    pub item_id: String,
    pub queued_day: String,
    pub baseline: u64,
    pub allowed: u64,
    pub shipped_day: Option<String>,
    pub after: Option<u64>,
    pub reopened: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedFix {
    pub key: String,
    pub item_id: String,
    pub baseline: u64,
    pub after: u64,
    pub still_over: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scorecard {
    #[serde(default)]
    pub days: Vec<DayMetrics>,
    #[serde(default)]
    pub budgets: Budgets,
    #[serde(default)]
    pub tracked: Vec<TrackedFix>,
    #[serde(default)]
    pub last_spans_day: String,
    #[serde(default)]
    pub auto_queued_day: String,
    #[serde(default)]
    pub auto_queued_count: usize,
    #[serde(default)]
    pub judged_day: String,
}

impl Scorecard {
    pub fn read(path: &Path) -> Self {
        let mut card: Self = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        card.ensure_defaults();
        card
    }

    pub fn ensure_defaults(&mut self) {
        let adding_app_rules = !self.budgets.rules.contains_key("app:round");
        self.budgets.ensure_defaults();
        if adding_app_rules {
            self.seed_hunt_tracked();
        }
    }

    fn seed_hunt_tracked(&mut self) {
        for (key, item_id) in [
            ("app:round", "measure-check-rounds-ask-github-and-jira"),
            ("app:round", "a-check-ends-while-a-rebase-a-push-or-a"),
            ("app:round", "a-slow-repo-keeps-its-last-cards-shows-t"),
            ("app:rest-cpu", "the-board-reads-only-when-something-it-s"),
            ("app:round-cpu", "the-board-reads-only-when-something-it-s"),
            ("app:frames", "the-window-draws-a-ready-snapshot-and-re"),
        ] {
            if self
                .tracked
                .iter()
                .any(|fix| fix.key == key && fix.item_id == item_id)
            {
                continue;
            }
            self.tracked.push(TrackedFix {
                key: key.to_string(),
                item_id: item_id.to_string(),
                queued_day: "2026-12-17".to_string(),
                baseline: 0,
                allowed: self.budgets.limit_for(key).unwrap_or(0),
                shipped_day: None,
                after: None,
                reopened: false,
            });
        }
    }

    pub fn fill_seed_baselines(&mut self, app_observed: &BTreeMap<String, u64>) {
        for fix in &mut self.tracked {
            if fix.key.starts_with("app:") && fix.baseline == 0 && fix.after.is_none() {
                if let Some(&val) = app_observed.get(&fix.key) {
                    fix.baseline = val;
                }
            }
        }
    }

    pub fn write(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = put_beside(path, &format!("{json}\n"));
        }
    }

    pub fn judge_day(&mut self, day: &DayMetrics, observed: &BTreeMap<String, u64>) -> Vec<String> {
        if day.day <= self.judged_day {
            return Vec::new();
        }
        self.judged_day.clone_from(&day.day);
        self.budgets.apply_day(day, observed)
    }

    pub fn record_day(&mut self, mut day: DayMetrics) {
        if let Some(pos) = self.days.iter().position(|d| d.day == day.day) {
            if day.app.is_none() {
                day.app.clone_from(&self.days[pos].app);
            }
            if day.app_spans_p95_ms.is_empty() {
                day.app_spans_p95_ms
                    .clone_from(&self.days[pos].app_spans_p95_ms);
            }
            self.days[pos] = day;
        } else {
            self.days.push(day);
        }
        self.prune_days();
    }

    pub fn record_app_day(
        &mut self,
        day: &str,
        app: Option<AppDay>,
        spans_p95: BTreeMap<String, u64>,
    ) {
        if let Some(pos) = self.days.iter().position(|d| d.day == day) {
            if app.is_some() {
                self.days[pos].app = app;
            }
            if !spans_p95.is_empty() {
                self.days[pos].app_spans_p95_ms = spans_p95;
            }
        } else {
            self.days.push(DayMetrics {
                day: day.to_string(),
                app_spans_p95_ms: spans_p95,
                app,
                ..DayMetrics::default()
            });
        }
        self.prune_days();
    }

    fn prune_days(&mut self) {
        self.days.sort_by(|a, b| a.day.cmp(&b.day));
        if let Some(newest) = self.days.last().and_then(|d| d.day.parse::<Date>().ok()) {
            let window = i64::try_from(WINDOW_DAYS).unwrap_or(30);
            self.days.retain(|d| {
                d.day.parse::<Date>().is_ok_and(|date| {
                    newest
                        .since(date)
                        .is_ok_and(|span| i64::from(span.get_days()) < window)
                })
            });
        }
        if self.days.len() > WINDOW_DAYS {
            let drop_count = self.days.len() - WINDOW_DAYS;
            self.days.drain(..drop_count);
        }
    }

    pub fn drop_closed(&mut self, existing_ids: &[String], shipped_ids: &BTreeMap<String, String>) {
        self.tracked.retain(|fix| {
            fix.after.is_some()
                || existing_ids.contains(&fix.item_id)
                || shipped_ids.contains_key(&fix.item_id)
        });
    }

    fn finish_fix(budgets: &Budgets, fix: &mut TrackedFix, after: u64) -> VerifiedFix {
        let limit = budgets.limit_for(&fix.key).unwrap_or(fix.allowed);
        fix.after = Some(after);
        fix.reopened = after > limit;
        VerifiedFix {
            key: fix.key.clone(),
            item_id: fix.item_id.clone(),
            baseline: fix.baseline,
            after,
            still_over: fix.reopened,
        }
    }

    pub fn verify_shipped(
        &mut self,
        today: &str,
        metrics: &DayMetrics,
        observed: &BTreeMap<String, u64>,
        shipped_ids: &BTreeMap<String, String>,
    ) -> Vec<VerifiedFix> {
        let day = metrics.day.as_str();
        let mut verified = Vec::new();
        for fix in &mut self.tracked {
            if fix.after.is_some() || fix.key.starts_with("app:") {
                continue;
            }
            if fix.shipped_day.is_none() {
                fix.shipped_day = shipped_ids.get(&fix.item_id).cloned();
            }
            let ready = day < today && fix.shipped_day.as_deref().is_some_and(|s| day > s);
            if !ready {
                continue;
            }
            if let Some(after) = measured(&fix.key, observed, metrics.active) {
                verified.push(Self::finish_fix(&self.budgets, fix, after));
            }
        }
        verified
    }

    pub fn verify_app_shipped<F>(
        &mut self,
        today: &str,
        spans_day: &str,
        version: Option<&str>,
        app_observed: &BTreeMap<String, u64>,
        shipped_ids: &BTreeMap<String, String>,
        mut version_holds: F,
    ) -> Vec<VerifiedFix>
    where
        F: FnMut(&str, &str) -> Option<bool>,
    {
        let mut verified = Vec::new();
        for fix in &mut self.tracked {
            if fix.after.is_some() || !fix.key.starts_with("app:") {
                continue;
            }
            if fix.shipped_day.is_none() {
                fix.shipped_day = shipped_ids.get(&fix.item_id).cloned();
            }
            let Some(shipped_day) = fix.shipped_day.as_deref() else {
                continue;
            };
            let counts = match version.and_then(|v| version_holds(&fix.item_id, v)) {
                Some(holds) => holds,
                None => spans_day > shipped_day && spans_day < today,
            };
            if counts {
                if let Some(&after) = app_observed.get(&fix.key) {
                    verified.push(Self::finish_fix(&self.budgets, fix, after));
                }
            }
        }
        verified
    }

    pub fn is_tracked_open(&self, key: &str) -> bool {
        self.tracked
            .iter()
            .any(|fix| fix.key == key && fix.after.is_none())
    }

    pub fn can_auto_queue(&self, day: &str) -> bool {
        self.auto_queued_day != day || self.auto_queued_count < MAX_AUTO_QUEUE_PER_DAY
    }

    pub fn note_auto_queued(&mut self, day: &str) {
        if self.auto_queued_day == day {
            self.auto_queued_count += 1;
        } else {
            self.auto_queued_day = day.to_string();
            self.auto_queued_count = 1;
        }
    }

    pub fn summary_tip(&self) -> String {
        let Some(last) = self.days.last() else {
            return "Scorecard: no days recorded yet.".to_string();
        };
        let open = self.tracked.iter().filter(|t| t.after.is_none()).count();
        format!(
            "Scorecard ({}d): {} · {} pushes · build p95 {}m/{}k · {} open fixes.",
            self.days.len(),
            last.day,
            last.pushes,
            last.session_build_min.p95,
            last.session_build_k.p95,
            open
        )
    }
}
