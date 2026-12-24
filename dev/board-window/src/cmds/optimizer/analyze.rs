use super::scorecard::{AppDay, Budgets, DayMetrics, LockSums, Percentile};
use crate::cmds::tracetally::{Tally, TraceDay};
use crate::whole::Whole;
use prw_core::trace::Line;
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::BTreeMap;

const TOP: usize = 3;
const FAILS: u64 = 2;
const REFUSALS: u64 = 5;
const SLOW_TEST_BUDGET_S: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingKind {
    Step,
    Tokens,
    Overhead,
    Retries,
    Fails,
    Refusals,
    AppSpan,
    AppHunt,
    SlowTest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub kind: FindingKind,
    pub key: String,
    pub what: String,
    pub number: u64,
    pub budget: u64,
    pub unit: String,
}

impl Finding {
    pub fn is_direct_bug(&self) -> bool {
        matches!(self.kind, FindingKind::Fails | FindingKind::Refusals)
    }

    pub fn allowed(&self) -> u64 {
        self.budget - u64::from(self.is_direct_bug())
    }

    pub fn severity(&self) -> u64 {
        self.number.saturating_mul(100) / self.budget.max(1)
    }

    pub fn kind_word(&self) -> &'static str {
        match self.kind {
            FindingKind::Step => "step",
            FindingKind::Tokens => "tokens",
            FindingKind::Overhead => "overhead",
            FindingKind::Retries => "retries",
            FindingKind::Fails => "fails",
            FindingKind::Refusals => "refusals",
            FindingKind::AppSpan => "span",
            FindingKind::AppHunt => "app",
            FindingKind::SlowTest => "slow",
        }
    }

    pub fn title(&self) -> String {
        match self.kind {
            FindingKind::Step => format!("Make the {} step faster", self.what),
            FindingKind::Tokens => format!("Cut the tokens of {}", self.what),
            FindingKind::Overhead => "Cut overhead sessions share".to_string(),
            FindingKind::Retries => "Cut retry and park rate".to_string(),
            FindingKind::Fails => format!("Find why {} fails again and again", self.what),
            FindingKind::Refusals => format!("Check why {} refuses so often", self.what),
            FindingKind::AppSpan => format!("Make the span {} faster", self.what),
            FindingKind::AppHunt => match self.key.as_str() {
                "app:rest-cpu" => "Cut app rest CPU".to_string(),
                "app:round-cpu" => "Cut check round CPU".to_string(),
                "app:round" => "Make check rounds faster".to_string(),
                "app:frames" => "Cut slow window frames".to_string(),
                "app:memory" => "Cut app memory use".to_string(),
                _ => format!("Bring {} under budget", self.what),
            },
            FindingKind::SlowTest => format!("Make the test {} faster", self.what),
        }
    }

    pub fn gain(&self) -> String {
        format!("{} {}", self.number, self.unit)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Analysis {
    pub metrics: DayMetrics,
    pub observed: BTreeMap<String, u64>,
    pub app: Option<AppDay>,
    pub app_observed: BTreeMap<String, u64>,
    pub findings: Vec<Finding>,
    pub spans_day: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpansResult {
    pub spans_day: Option<String>,
    pub p95_map: BTreeMap<String, u64>,
    pub app: Option<AppDay>,
    pub app_observed: BTreeMap<String, u64>,
    pub findings: Vec<Finding>,
}

pub struct Analyzer;

impl Analyzer {
    pub fn p50(values: &mut [u64]) -> u64 {
        if values.is_empty() {
            return 0;
        }
        values.sort_unstable();
        let rank = (values.len() * 50).div_ceil(100).max(1);
        values[rank - 1]
    }

    pub fn p95(values: &mut [u64]) -> u64 {
        TraceDay::p95(values)
    }

    pub fn ms_to_min(ms: u64) -> u64 {
        (ms + 30_000) / 60_000
    }

    pub fn tokens_to_k(tokens: u64) -> u64 {
        (tokens + 500) / 1_000
    }

    fn strip_gh_timestamp(line: &str) -> &str {
        let b = line.as_bytes();
        if b.len() >= 20
            && b[0..4].iter().all(u8::is_ascii_digit)
            && b[4] == b'-'
            && b[5..7].iter().all(u8::is_ascii_digit)
            && b[7] == b'-'
            && b[8..10].iter().all(u8::is_ascii_digit)
            && b[10] == b'T'
        {
            if let Some((ts, rest)) = line.split_once(' ') {
                if ts.ends_with('Z') {
                    return rest.trim_start();
                }
            }
        }
        line
    }

    pub fn all_tests_of(log: &str) -> BTreeMap<String, u64> {
        let mut all = BTreeMap::new();
        for raw in log.lines() {
            let clean = raw.strip_prefix('\u{feff}').unwrap_or(raw).trim_start();
            let line = Self::strip_gh_timestamp(clean);
            let Some(timed) = line.strip_prefix("PASS [") else {
                continue;
            };
            let Some((secs, rest)) = timed.split_once("s]") else {
                continue;
            };
            let Some((_, what)) = rest.split_once(')') else {
                continue;
            };
            let name = what.trim();
            if name.is_empty() {
                continue;
            }
            let Ok(parsed) = secs.trim().parse::<f64>() else {
                continue;
            };
            let secs = Self::round_u64(parsed);
            all.entry(name.to_string())
                .and_modify(|cur: &mut u64| *cur = (*cur).max(secs))
                .or_insert(secs);
        }
        all
    }

    fn top_slow_tests(all: BTreeMap<String, u64>) -> Vec<(String, u64)> {
        let mut slow: Vec<(String, u64)> = all.into_iter().filter(|(_, secs)| *secs > 0).collect();
        slow.sort_by(|a, b| Reverse(a.1).cmp(&Reverse(b.1)).then_with(|| a.0.cmp(&b.0)));
        slow.truncate(TOP);
        slow
    }

    pub fn slow_tests_of(log: &str) -> Vec<(String, u64)> {
        Self::top_slow_tests(Self::all_tests_of(log))
    }

    fn record_slow_tests(
        cargo_log: &str,
        observed: &mut BTreeMap<String, u64>,
        findings: &mut Vec<Finding>,
    ) -> BTreeMap<String, u64> {
        let all_tests = Self::all_tests_of(cargo_log);
        for (name, secs) in &all_tests {
            observed.insert(format!("slow:{name}"), *secs);
        }
        let mut slow_tests_s = BTreeMap::new();
        for (name, secs) in Self::top_slow_tests(all_tests) {
            slow_tests_s.insert(name.clone(), secs);
            if secs > SLOW_TEST_BUDGET_S {
                findings.push(Finding {
                    kind: FindingKind::SlowTest,
                    key: format!("slow:{name}"),
                    what: name,
                    number: secs,
                    budget: SLOW_TEST_BUDGET_S,
                    unit: "s per test".to_string(),
                });
            }
        }
        slow_tests_s
    }

    fn round_u64(v: f64) -> u64 {
        Whole::unsigned(v.round().max(0.0))
    }

    fn tenths_u64(v: f64) -> u64 {
        Whole::unsigned((v * 10.0).round().max(0.0))
    }

    fn find_span<'a>(spans: &'a [Value], name: &str) -> Option<&'a Value> {
        spans.iter().find(|row| row["span"].as_str() == Some(name))
    }

    fn app_day_of(
        day: &Value,
        budgets: &Budgets,
    ) -> (Option<AppDay>, BTreeMap<String, u64>, Vec<Finding>) {
        let (version, spans, weight) =
            if let Some(versions) = day["versions"].as_array().filter(|v| !v.is_empty()) {
                let Some(chosen) = versions.iter().rev().find(|entry| {
                    entry["spans"]
                        .as_array()
                        .is_some_and(|rows| Self::find_span(rows, "check.round").is_some())
                }) else {
                    return (None, BTreeMap::new(), Vec::new());
                };
                (
                    chosen["v"].as_str().map(String::from),
                    chosen["spans"].as_array(),
                    chosen.get("weight").filter(|w| w.is_object()),
                )
            } else {
                (
                    None,
                    day["spans"].as_array(),
                    day.get("weight").filter(|w| w.is_object()),
                )
            };

        let Some(rows) = spans else {
            return (None, BTreeMap::new(), Vec::new());
        };
        let Some(round_row) = Self::find_span(rows, "check.round") else {
            return (None, BTreeMap::new(), Vec::new());
        };

        let round_p50_ms = round_row["p50_ms"].as_f64().map(Self::round_u64);
        let round_p95_ms = round_row["p95_ms"].as_f64().map(Self::round_u64);
        let frames_over = Self::find_span(rows, "window.frame")
            .and_then(|row| row["over"].as_u64())
            .or(Some(0));
        let rest_cpu_tenths = weight
            .and_then(|w| w["rest_cpu_pct"].as_f64())
            .map(Self::tenths_u64);
        let round_cpu_p95_ms = weight
            .and_then(|w| w["round_cpu_p95_ms"].as_f64())
            .map(Self::round_u64);
        let mem_p95_mb = weight
            .and_then(|w| w["mem_p95_mb"].as_f64())
            .map(Self::round_u64);
        let round_within_20s_tenths = weight
            .and_then(|w| w["round_within_20s_pct"].as_f64())
            .map(Self::tenths_u64);

        let mut app_observed = BTreeMap::new();
        let mut findings = Vec::new();
        for (key, what, unit, val) in [
            (
                "app:rest-cpu",
                "rest-cpu",
                "tenths of % CPU at rest",
                rest_cpu_tenths,
            ),
            (
                "app:round-cpu",
                "round-cpu",
                "ms CPU per round at p95",
                round_cpu_p95_ms,
            ),
            ("app:round", "round", "ms per round at p95", round_p95_ms),
            ("app:frames", "frames", "slow frames a day", frames_over),
            ("app:memory", "memory", "MB at p95", mem_p95_mb),
        ] {
            if let Some(number) = val {
                app_observed.insert(key.to_string(), number);
                if let Some(limit) = budgets.limit_for(key) {
                    if number > limit {
                        findings.push(Finding {
                            kind: FindingKind::AppHunt,
                            key: key.to_string(),
                            what: what.to_string(),
                            number,
                            budget: limit,
                            unit: unit.to_string(),
                        });
                    }
                }
            }
        }

        let app = AppDay {
            version,
            rest_cpu_tenths,
            round_cpu_p95_ms,
            round_p50_ms,
            round_p95_ms,
            round_within_20s_tenths,
            frames_over,
            mem_p95_mb,
        };
        (Some(app), app_observed, findings)
    }

    pub fn spans_of(day: &Value, read_day: &str, budgets: &Budgets) -> SpansResult {
        let Some(kept_day) = day["day"].as_str().filter(|kept| *kept != read_day) else {
            return SpansResult::default();
        };
        let mut p95_map = BTreeMap::new();
        let mut span_findings = Vec::new();
        for row in day["spans"].as_array().into_iter().flatten() {
            let Some(name) = row["span"].as_str() else {
                continue;
            };
            let Some(p95_ms) = row["p95_ms"].as_f64() else {
                continue;
            };
            let p95 = Self::round_u64(p95_ms);
            p95_map.insert(name.to_string(), p95);
            if matches!(name, "check.round" | "window.frame") {
                continue;
            }
            if let Some(budget_ms) = row["budget_ms"].as_f64() {
                let budget = Whole::unsigned(budget_ms.round().max(1.0));
                if p95 > budget {
                    span_findings.push(Finding {
                        kind: FindingKind::AppSpan,
                        key: format!("span:{name}"),
                        what: name.to_string(),
                        number: p95,
                        budget,
                        unit: "ms at p95".to_string(),
                    });
                }
            }
        }
        span_findings.sort_by(|a, b| {
            Reverse(a.number - a.budget)
                .cmp(&Reverse(b.number - b.budget))
                .then_with(|| a.key.cmp(&b.key))
        });
        span_findings.truncate(TOP);

        let (app, app_observed, app_findings) = Self::app_day_of(day, budgets);
        span_findings.extend(app_findings);

        SpansResult {
            spans_day: Some(kept_day.to_string()),
            p95_map,
            app,
            app_observed,
            findings: span_findings,
        }
    }

    pub fn analyze(
        lines: &[Line],
        day: &str,
        budgets: &Budgets,
        app_spans: Option<&Value>,
        last_spans_day: &str,
        cargo_log: &str,
    ) -> Analysis {
        let trace = TraceDay(lines);
        let mut observed = BTreeMap::new();
        let mut findings = Vec::new();
        let mut ship_min = Percentile::default();
        let mut cargo_min = Percentile::default();
        let mut wait_train_min = Percentile::default();
        let mut session_build_min = Percentile::default();
        let mut locks = LockSums::default();

        for (step, mut vals) in trace.samples(|line, self_ms| {
            (line.name != "stream").then(|| (TraceDay::step_of(line), self_ms))
        }) {
            if matches!(
                step.as_str(),
                "wait:gate" | "wait:paused" | "wait:room" | "wait:fix"
            ) {
                continue;
            }
            let key = format!("step:{step}");
            if step == "wait:train" {
                let mut mins: Vec<u64> = vals.iter().copied().map(Self::ms_to_min).collect();
                wait_train_min = Percentile {
                    p50: Self::p50(&mut mins),
                    p95: Self::p95(&mut mins),
                };
                observed.insert(key.clone(), wait_train_min.p95);
                if let Some(limit) = budgets.limit_for(&key) {
                    if wait_train_min.p95 > limit {
                        findings.push(Finding {
                            kind: FindingKind::Step,
                            key,
                            what: step,
                            number: wait_train_min.p95,
                            budget: limit,
                            unit: "min at p95".to_string(),
                        });
                    }
                }
            } else if step.starts_with("wait:") {
                let total_ms: u64 = vals.iter().copied().sum();
                let total_min = Self::ms_to_min(total_ms);
                match step.as_str() {
                    "wait:cargo-lock" => locks.cargo_lock_min = total_min,
                    "wait:ship-lock" => locks.ship_lock_min = total_min,
                    "wait:lock" => locks.legacy_lock_min = total_min,
                    _ => {}
                }
                observed.insert(key.clone(), total_min);
                if let Some(limit) = budgets.limit_for(&key) {
                    if total_min > limit {
                        findings.push(Finding {
                            kind: FindingKind::Step,
                            key,
                            what: step,
                            number: total_min,
                            budget: limit,
                            unit: "min a day".to_string(),
                        });
                    }
                }
            } else {
                let mut mins: Vec<u64> = vals.drain(..).map(Self::ms_to_min).collect();
                let pct = Percentile {
                    p50: Self::p50(&mut mins),
                    p95: Self::p95(&mut mins),
                };
                match step.as_str() {
                    "ship" => ship_min = pct,
                    "cargo" => cargo_min = pct,
                    "session:build" => session_build_min = pct,
                    _ => {}
                }
                observed.insert(key.clone(), pct.p95);
                if let Some(limit) = budgets.limit_for(&key) {
                    if pct.p95 > limit {
                        findings.push(Finding {
                            kind: FindingKind::Step,
                            key,
                            what: step,
                            number: pct.p95,
                            budget: limit,
                            unit: "min at p95".to_string(),
                        });
                    }
                }
            }
        }

        let mut session_build_k = Percentile::default();
        for (kind, mut vals) in trace.token_samples() {
            let mut ks: Vec<u64> = vals.drain(..).map(Self::tokens_to_k).collect();
            let pct = Percentile {
                p50: Self::p50(&mut ks),
                p95: Self::p95(&mut ks),
            };
            if kind == "session:build" {
                session_build_k = pct;
            }
            let key = format!("tokens:{kind}");
            observed.insert(key.clone(), pct.p95);
            if let Some(limit) = budgets.limit_for(&key) {
                if pct.p95 > limit {
                    findings.push(Finding {
                        kind: FindingKind::Tokens,
                        key,
                        what: kind,
                        number: pct.p95,
                        budget: limit,
                        unit: "k tokens at p95".to_string(),
                    });
                }
            }
        }

        let pushes = lines
            .iter()
            .filter(|line| line.name == "ship" && TraceDay::text_of(line, "result") == "shipped")
            .count() as u64;

        let by_kind = trace.by_kind();
        let total_tokens: u64 = by_kind.iter().map(|(_, t)| t.tokens).sum();
        let overhead_tokens: u64 = by_kind
            .iter()
            .filter(|(k, _)| {
                matches!(
                    k.as_str(),
                    "session:groom" | "session:triage" | "session:dig"
                )
            })
            .map(|(_, t)| t.tokens)
            .sum();
        let overhead_pct = if total_tokens > 0 {
            overhead_tokens
                .saturating_mul(100)
                .checked_div(total_tokens)
                .unwrap_or(0)
        } else {
            let total_ms: u64 = lines
                .iter()
                .filter(|line| line.name == "session")
                .map(|line| line.ms)
                .sum();
            let over_ms: u64 = lines
                .iter()
                .filter(|line| {
                    line.name == "session"
                        && matches!(TraceDay::text_of(line, "stage"), "groom" | "triage" | "dig")
                })
                .map(|line| line.ms)
                .sum();
            over_ms
                .saturating_mul(100)
                .checked_div(total_ms)
                .unwrap_or(0)
        };
        observed.insert("overhead:pct".to_string(), overhead_pct);
        if let Some(limit) = budgets.limit_for("overhead:pct") {
            if overhead_pct > limit {
                findings.push(Finding {
                    kind: FindingKind::Overhead,
                    key: "overhead:pct".to_string(),
                    what: "overhead".to_string(),
                    number: overhead_pct,
                    budget: limit,
                    unit: "% of tokens".to_string(),
                });
            }
        }

        let tokens_per_shipped_k = total_tokens
            .checked_div(pushes)
            .map_or(0, Self::tokens_to_k);

        let mut work_total = 0u64;
        let mut work_bad = 0u64;
        for line in lines {
            let is_work = (line.name == "session"
                && matches!(TraceDay::text_of(line, "stage"), "build" | "retry"))
                || line.name == "ship";
            if is_work {
                work_total += 1;
                let bad = match line.name.as_str() {
                    "session" => {
                        TraceDay::text_of(line, "stage") == "retry"
                            || TraceDay::text_of(line, "result").starts_with("PARKED")
                            || TraceDay::failed(line)
                    }
                    "ship" => {
                        TraceDay::text_of(line, "result") == "parked" || TraceDay::failed(line)
                    }
                    _ => false,
                };
                if bad {
                    work_bad += 1;
                }
            }
        }
        let retry_park_pct = work_bad
            .saturating_mul(100)
            .checked_div(work_total)
            .unwrap_or(0);
        observed.insert("retries:pct".to_string(), retry_park_pct);
        if let Some(limit) = budgets.limit_for("retries:pct") {
            if retry_park_pct > limit {
                findings.push(Finding {
                    kind: FindingKind::Retries,
                    key: "retries:pct".to_string(),
                    what: "retries".to_string(),
                    number: retry_park_pct,
                    budget: limit,
                    unit: "% retried or parked".to_string(),
                });
            }
        }

        let fails = trace.tally(|line| TraceDay::failed(line).then(|| Self::fail_key(line)));
        Self::push_tallies(
            &mut findings,
            &mut observed,
            FindingKind::Fails,
            "fails",
            fails,
            FAILS,
            "fails a day",
        );

        let refusals = trace.tally(|line| {
            (line.name == "hook" && TraceDay::text_of(line, "verdict") == "deny").then(|| {
                format!(
                    "{} {}",
                    TraceDay::text_of(line, "hook"),
                    TraceDay::text_of(line, "rule")
                )
                .trim_end()
                .to_string()
            })
        });
        Self::push_tallies(
            &mut findings,
            &mut observed,
            FindingKind::Refusals,
            "refusals",
            refusals,
            REFUSALS,
            "refusals a day",
        );

        let spans_res = app_spans
            .map(|val| Self::spans_of(val, last_spans_day, budgets))
            .unwrap_or_default();
        for (k, v) in &spans_res.p95_map {
            observed.insert(format!("span:{k}"), *v);
        }
        for (k, v) in &spans_res.app_observed {
            observed.insert(k.clone(), *v);
        }
        findings.extend(spans_res.findings);

        let slow_tests_s = Self::record_slow_tests(cargo_log, &mut observed, &mut findings);

        findings.sort_by(|a, b| {
            Reverse(a.severity())
                .cmp(&Reverse(b.severity()))
                .then_with(|| Reverse(a.number).cmp(&Reverse(b.number)))
                .then_with(|| a.key.cmp(&b.key))
        });

        let active = pushes > 0
            || session_build_min.p95 > 0
            || cargo_min.p95 > 0
            || ship_min.p95 > 0
            || wait_train_min.p95 > 0
            || locks.cargo_lock_min > 0
            || locks.ship_lock_min > 0
            || locks.legacy_lock_min > 0
            || overhead_pct > 0
            || retry_park_pct > 0;

        Analysis {
            metrics: DayMetrics {
                day: day.to_string(),
                pushes,
                ship_min,
                cargo_min,
                wait_train_min,
                session_build_min,
                session_build_k,
                locks,
                tokens_per_shipped_k,
                retry_park_pct,
                overhead_pct,
                app_spans_p95_ms: spans_res.p95_map,
                slow_tests_s,
                active,
                app: spans_res.app.clone(),
            },
            observed,
            app: spans_res.app,
            app_observed: spans_res.app_observed,
            findings,
            spans_day: spans_res.spans_day,
        }
    }

    fn push_tallies(
        findings: &mut Vec<Finding>,
        observed: &mut BTreeMap<String, u64>,
        kind: FindingKind,
        prefix: &str,
        tallies: Vec<(String, Tally)>,
        least: u64,
        unit: &str,
    ) {
        for (what, tally) in &tallies {
            observed.insert(format!("{prefix}:{what}"), tally.count);
        }
        let mut matching: Vec<(String, u64)> = tallies
            .into_iter()
            .filter(|(_, tally)| tally.count >= least)
            .map(|(what, tally)| (what, tally.count))
            .collect();
        matching.sort_by(|a, b| Reverse(a.1).cmp(&Reverse(b.1)).then_with(|| a.0.cmp(&b.0)));
        matching.truncate(TOP);
        for (what, number) in matching {
            findings.push(Finding {
                kind,
                key: format!("{prefix}:{what}"),
                what,
                number,
                budget: least,
                unit: unit.to_string(),
            });
        }
    }

    fn fail_key(line: &Line) -> String {
        let log = TraceDay::text_of(line, "log").trim_end_matches(".log");
        let item = TraceDay::text_of(line, "item").trim_end_matches('.');
        let target = if line.name == "cargo" && !log.is_empty() {
            log
        } else if !item.is_empty() {
            item
        } else {
            log
        };
        match target {
            "" => TraceDay::step_of(line),
            name => format!("{} of {name}", TraceDay::step_of(line)),
        }
    }
}
