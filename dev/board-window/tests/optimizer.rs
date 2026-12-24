use crate::queueworld;
use prw_core::trace::Line;
use prw_dev::cmds::optimizer::analyze::{Analyzer, FindingKind};
use prw_dev::cmds::optimizer::engine::{
    AddResult, OptimizerEngine, OptimizerWorld, Places, ProposedItem, DECISION,
};
use prw_dev::cmds::optimizer::scorecard::{
    BudgetRule, Budgets, DayMetrics, Percentile, Scorecard, TrackedFix,
};
use prw_dev::cmds::optimizer::{
    add_item, existing_ids_in, open_topic, open_trace_keys_in, read_test_log_for_day_in,
    run_rotation, shipped_ids_in, start,
};
use prw_dev::control::SessionHost;
use prw_dev::queue::devbug::DevBug;
use prw_dev::queue::pairs::Pairs;
use prw_dev::reader::items::{Item, Kind as ItemKind, Size};
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Default)]
struct FakeWorld {
    paused: bool,
    today: String,
    card: Scorecard,
    saved: Option<Scorecard>,
    existing: Vec<String>,
    shipped: BTreeMap<String, String>,
    version_holds: BTreeMap<(String, String), Option<bool>>,
    open_keys: Vec<String>,
    decisions: String,
    dig_reply: Option<String>,
    prompts: Vec<String>,
    added: Vec<(String, bool)>,
    topics: Vec<(String, String, String)>,
    closed: Vec<(String, String)>,
    said: Vec<String>,
}

impl FakeWorld {
    fn base() -> Self {
        Self {
            decisions: format!("- **{DECISION}**\n"),
            today: "2027-01-01".into(),
            ..Self::default()
        }
    }
}

impl OptimizerWorld for FakeWorld {
    fn today(&mut self) -> String {
        self.today.clone()
    }
    fn paused(&mut self) -> bool {
        self.paused
    }
    fn read_scorecard(&mut self) -> Result<Scorecard, prw_dev::Error> {
        Ok(self.card.clone())
    }
    fn save_scorecard(&mut self, card: &Scorecard) {
        self.saved = Some(card.clone());
        self.card = card.clone();
    }
    fn existing_ids(&mut self) -> Vec<String> {
        self.existing.clone()
    }
    fn shipped_ids(&mut self) -> BTreeMap<String, String> {
        self.shipped.clone()
    }
    fn version_holds_fix(&mut self, item_id: &str, version: &str) -> Option<bool> {
        self.version_holds
            .get(&(item_id.to_string(), version.to_string()))
            .copied()
            .flatten()
    }
    fn open_trace_keys(&mut self) -> Vec<String> {
        self.open_keys.clone()
    }
    fn decisions(&mut self) -> String {
        self.decisions.clone()
    }
    fn places(&mut self) -> Places {
        Places {
            tools: "/t/dev".into(),
            repo: "/t".into(),
        }
    }
    fn dig_bottleneck(&mut self, prompt: &str) -> Option<String> {
        self.prompts.push(prompt.to_string());
        self.dig_reply.clone()
    }
    fn add_tools_item(&mut self, text: &str, high_priority: bool) -> AddResult {
        let title = text.split("**").nth(1).unwrap_or("item");
        let id = title
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        self.added.push((text.to_string(), high_priority));
        AddResult {
            ok: true,
            id,
            said: "tools place 1 of 1".into(),
        }
    }
    fn open_waiting_topic(&mut self, topic: &str, text: &str, brief: &str) -> AddResult {
        self.topics
            .push((topic.to_string(), text.to_string(), brief.to_string()));
        AddResult {
            ok: true,
            id: topic.to_string(),
            said: format!("opened topic {topic} and queued dig"),
        }
    }
    fn close_topic(&mut self, topic: &str, note: &str) {
        self.closed.push((topic.to_string(), note.to_string()));
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
}

#[test]
fn scorecard_tracks_30_days_and_prunes_older() {
    let mut card = Scorecard::default();
    for i in 1..=35u64 {
        let day = if i <= 30 {
            format!("2026-11-{i:02}")
        } else {
            format!("2026-12-{:02}", i - 30)
        };
        card.record_day(DayMetrics {
            day,
            pushes: i,
            active: true,
            ..DayMetrics::default()
        });
    }
    assert_eq!(card.days.len(), 30);
    assert_eq!(card.days[0].day, "2026-11-06");
    assert_eq!(card.days[29].day, "2026-12-05");
}

#[test]
fn budgets_tighten_by_20_percent_after_3_active_days_down_to_floor() {
    let mut rule = BudgetRule::new(25, 18);
    assert!(!rule.record_day(10, false));
    assert_eq!(rule.streak, 0);
    assert!(!rule.record_day(20, true));
    assert!(!rule.record_day(21, true));
    assert!(rule.record_day(25, true));
    assert_eq!(rule.limit, 20);
    assert_eq!(rule.streak, 0);

    assert!(!rule.record_day(19, true));
    assert!(!rule.record_day(21, true));
    assert_eq!(rule.streak, 0);

    assert!(!rule.record_day(15, true));
    assert!(!rule.record_day(16, true));
    assert!(rule.record_day(17, true));
    assert_eq!(rule.limit, 18);

    assert!(!rule.record_day(10, true));
    assert!(!rule.record_day(10, true));
    assert!(!rule.record_day(10, true));
    assert_eq!(rule.limit, 18);
}

#[test]
fn wait_train_uses_per_wait_p95_not_concurrent_sum() {
    let budgets = Budgets::default();
    let normal_busy = [
        r#"2026-12-14T08:00:00Z {"name":"wait","ms":900000,"id":"1.1","for":"train","lane":"app"}"#,
        r#"2026-12-14T08:01:00Z {"name":"wait","ms":900000,"id":"1.2","for":"train","lane":"bugs"}"#,
        r#"2026-12-14T08:02:00Z {"name":"wait","ms":900000,"id":"1.3","for":"train","lane":"tests"}"#,
        r#"2026-12-14T08:03:00Z {"name":"wait","ms":900000,"id":"1.4","for":"train","lane":"refactor"}"#,
    ]
    .join("\n");
    let lines: Vec<Line> = normal_busy.lines().filter_map(Line::parse).collect();
    let analysis = Analyzer::analyze(&lines, "2026-12-14", &budgets, None, "", "");
    assert_eq!(
        analysis.metrics.wait_train_min,
        Percentile { p50: 15, p95: 15 }
    );
    assert!(!analysis.findings.iter().any(|f| f.key == "step:wait:train"));

    let stalled = [
        r#"2026-12-14T08:00:00Z {"name":"wait","ms":900000,"id":"1.1","for":"train","lane":"app"}"#,
        r#"2026-12-14T09:00:00Z {"name":"wait","ms":2520000,"id":"1.2","for":"train","lane":"bugs"}"#,
    ]
    .join("\n");
    let lines: Vec<Line> = stalled.lines().filter_map(Line::parse).collect();
    let analysis = Analyzer::analyze(&lines, "2026-12-14", &budgets, None, "", "");
    assert_eq!(analysis.metrics.wait_train_min.p95, 42);
    let finding = analysis
        .findings
        .iter()
        .find(|f| f.key == "step:wait:train")
        .unwrap();
    assert_eq!((finding.number, finding.budget), (42, 25));
}

#[test]
fn split_lock_spans_tracked_separately_and_gate_or_paused_skipped() {
    let trace = [
        r#"2026-12-14T08:00:00Z {"name":"ship","ms":3600000,"id":"1.1","lane":"bugs","result":"shipped"}"#,
        r#"2026-12-14T08:00:01Z {"name":"cargo","ms":2400000,"id":"1.2","parent":"1.1","lane":"bugs","result":"pass"}"#,
        r#"2026-12-14T08:00:02Z {"name":"wait","ms":1500000,"id":"1.3","parent":"1.2","for":"cargo-lock","lane":"bugs"}"#,
        r#"2026-12-14T08:30:00Z {"name":"wait","ms":1320000,"id":"1.4","for":"ship-lock","lane":"app"}"#,
        r#"2026-12-14T09:15:00Z {"name":"wait","ms":300000,"id":"1.6","for":"lock","lane":"refactor"}"#,
        r#"2026-12-14T09:30:00Z {"name":"wait","ms":7200000,"id":"1.7","for":"gate"}"#,
        r#"2026-12-14T09:31:00Z {"name":"wait","ms":7200000,"id":"1.8","for":"paused"}"#,
    ]
    .join("\n");
    let lines: Vec<Line> = trace.lines().filter_map(Line::parse).collect();
    let analysis = Analyzer::analyze(&lines, "2026-12-14", &Budgets::default(), None, "", "");
    assert_eq!(analysis.metrics.pushes, 1);
    assert_eq!(analysis.metrics.locks.cargo_lock_min, 25);
    assert_eq!(analysis.metrics.locks.ship_lock_min, 22);
    assert_eq!(analysis.metrics.locks.legacy_lock_min, 5);
    assert_eq!(analysis.metrics.ship_min.p95, 20);
    assert_eq!(analysis.metrics.cargo_min.p95, 15);
    let keys: Vec<&str> = analysis.findings.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, ["step:wait:cargo-lock", "step:wait:ship-lock"]);
}

#[test]
fn old_scorecard_with_tools_land_lock_min_still_parses() {
    let old = r#"{"cargo_lock_min": 1, "ship_lock_min": 2, "tools_land_lock_min": 7, "legacy_lock_min": 3}"#;
    let parsed: prw_dev::cmds::optimizer::scorecard::LockSums = serde_json::from_str(old).unwrap();
    assert_eq!(parsed.cargo_lock_min, 1);
    assert_eq!(parsed.ship_lock_min, 2);
    assert_eq!(parsed.legacy_lock_min, 3);
}

#[test]
fn wait_room_spans_are_skipped_and_omitted_from_observed() {
    let trace = [
        r#"2026-12-15T08:00:00Z {"name":"wait","ms":29640000,"id":"1.1","for":"room","lane":"app"}"#,
        r#"2026-12-15T09:00:00Z {"name":"wait","ms":7200000,"id":"1.2","for":"gate"}"#,
        r#"2026-12-15T10:00:00Z {"name":"wait","ms":7200000,"id":"1.3","for":"paused"}"#,
    ]
    .join("\n");
    let lines: Vec<Line> = trace.lines().filter_map(Line::parse).collect();
    let analysis = Analyzer::analyze(&lines, "2026-12-15", &Budgets::default(), None, "", "");
    assert_eq!(analysis.findings, []);
    assert!(!analysis.observed.contains_key("step:wait:room"));
}

#[test]
fn wait_fix_spans_are_skipped_omitted_from_observed_and_subtract_from_ship() {
    let trace = [
        r#"2026-12-16T08:00:00Z {"name":"ship","ms":3600000,"id":"1.1","lane":"app","result":"shipped"}"#,
        r#"2026-12-16T08:00:01Z {"name":"wait","ms":2400000,"id":"1.2","parent":"1.1","for":"fix","lane":"app"}"#,
    ]
    .join("\n");
    let lines: Vec<Line> = trace.lines().filter_map(Line::parse).collect();
    let analysis = Analyzer::analyze(&lines, "2026-12-16", &Budgets::default(), None, "", "");
    assert_eq!(analysis.findings, []);
    assert!(!analysis.observed.contains_key("step:wait:fix"));
    assert_eq!(analysis.metrics.ship_min.p95, 20);
}

#[test]
fn overhead_and_retry_rate_and_app_spans_and_slow_tests_analyzed() {
    let trace = [
        r#"2026-12-14T08:00:00Z {"name":"session","ms":600000,"id":"1.1","stage":"build","lane":"app","session":"20261214-080000-build","result":"FAILED"}"#,
        r#"2026-12-14T08:00:01Z {"name":"stream","ms":600000,"id":"1.2","session":"20261214-080000-build","tokens":1000000}"#,
        r#"2026-12-14T08:10:00Z {"name":"session","ms":600000,"id":"1.3","stage":"groom","lane":"app","session":"20261214-081000-groom","result":"READY"}"#,
        r#"2026-12-14T08:10:01Z {"name":"stream","ms":600000,"id":"1.4","session":"20261214-081000-groom","tokens":1000000}"#,
        r#"2026-12-14T08:20:00Z {"name":"ship","ms":300000,"id":"1.5","lane":"app","result":"shipped"}"#,
    ]
    .join("\n");
    let app_spans = json!({
        "version": 1,
        "day": "2026-12-14",
        "spans": [
            {"span": "check.round", "p95_ms": 180000.0, "budget_ms": 120000.0},
            {"span": "github.call", "p95_ms": 500.0, "budget_ms": 10000.0}
        ]
    });
    let cargo_log = "        PASS [  14.200s] (   1/100) prw::suite slow_one\n        PASS [   2.100s] (   2/100) prw::suite fast_one\n";
    let lines: Vec<Line> = trace.lines().filter_map(Line::parse).collect();
    let analysis = Analyzer::analyze(
        &lines,
        "2026-12-14",
        &Budgets::default(),
        Some(&app_spans),
        "2026-12-13",
        cargo_log,
    );
    assert_eq!(analysis.metrics.overhead_pct, 50);
    assert_eq!(analysis.metrics.retry_park_pct, 50);
    assert_eq!(analysis.metrics.tokens_per_shipped_k, 2000);
    assert_eq!(analysis.spans_day.as_deref(), Some("2026-12-14"));
    assert_eq!(
        analysis.metrics.app_spans_p95_ms.get("check.round"),
        Some(&180000)
    );
    assert_eq!(
        analysis.metrics.slow_tests_s.get("prw::suite slow_one"),
        Some(&14)
    );
    assert!(analysis
        .findings
        .iter()
        .any(|f| f.kind == FindingKind::Overhead && f.number == 50));
    assert!(analysis
        .findings
        .iter()
        .any(|f| f.kind == FindingKind::Retries && f.number == 50));
    assert!(analysis
        .findings
        .iter()
        .any(|f| f.kind == FindingKind::AppHunt && f.key == "app:round" && f.number == 180000));
    assert!(!analysis
        .findings
        .iter()
        .any(|f| f.key == "span:check.round"));
    assert!(analysis
        .findings
        .iter()
        .any(|f| f.kind == FindingKind::SlowTest
            && f.what == "prw::suite slow_one"
            && f.number == 14));
}

#[test]
fn fails_and_refusals_queue_direct_bug_items() {
    let trace = [
        r#"2026-12-14T10:10:00Z {"name":"cargo","ms":60000,"id":"1.1","lane":"tools","item":"Dev tabs","result":"fail"}"#,
        r#"2026-12-14T10:15:00Z {"name":"cargo","ms":60000,"id":"1.2","lane":"tools","item":"Dev tabs","result":"fail"}"#,
        r#"2026-12-14T10:20:00Z {"name":"hook","ms":10,"id":"1.3","hook":"guard","verdict":"deny","rule":"stash"}"#,
        r#"2026-12-14T10:21:00Z {"name":"hook","ms":10,"id":"1.4","hook":"guard","verdict":"deny","rule":"stash"}"#,
        r#"2026-12-14T10:22:00Z {"name":"hook","ms":10,"id":"1.5","hook":"guard","verdict":"deny","rule":"stash"}"#,
        r#"2026-12-14T10:23:00Z {"name":"hook","ms":10,"id":"1.6","hook":"guard","verdict":"deny","rule":"stash"}"#,
        r#"2026-12-14T10:24:00Z {"name":"hook","ms":10,"id":"1.7","hook":"guard","verdict":"deny","rule":"stash"}"#,
    ]
    .join("\n");
    let mut w = FakeWorld::base();
    OptimizerEngine::pass(&mut w, &trace, "2026-12-14", None, "");
    assert_eq!(w.added.len(), 2);
    assert!(w
        .added
        .iter()
        .all(|(text, high)| !high && text.contains("*(S · bug)*")));
    assert_eq!(w.card.tracked.len(), 2);
}

#[test]
fn dev_only_dig_auto_queues_high_priority_up_to_2_per_day_and_closes_topic() {
    let trace = [
        r#"2026-12-14T08:00:00Z {"name":"wait","ms":2400000,"id":"1.1","for":"ship-lock","lane":"tools"}"#,
    ]
    .join("\n");
    let mut w = FakeWorld::base();
    w.dig_reply = Some(format!(
        "SCOPE: dev-only\n\
         ITEM tools fix-one\n**First speed fix** *(S · behaviour)* Cuts ship lock.\nFiles: dev/board-window/src/ship/mod.rs\nGain: 15 min saved\nFollows: DECISIONS \"{DECISION}\"\nEND ITEM\n\
         ITEM tools fix-two\n**Second speed fix** *(S · behaviour)* Cuts lock again.\nFiles: dev/board-window/src/cmds/ship.rs\nGain: 10 min saved\nFollows: DECISIONS \"{DECISION}\"\nEND ITEM\n\
         ITEM tools fix-three\n**Third speed fix** *(S · behaviour)* Exceeds cap.\nFiles: dev/board-window/src/cmds/other.rs\nGain: 5 min saved\nFollows: DECISIONS \"{DECISION}\"\nEND ITEM\n\
         READY optimizer\n"
    ));
    OptimizerEngine::pass(&mut w, &trace, "2026-12-14", None, "");
    assert_eq!(w.prompts.len(), 1);
    assert_eq!(w.added.len(), 2);
    assert!(w.added.iter().all(|(_, high)| *high));
    assert_eq!(w.topics.len(), 0);
    assert_eq!(w.closed.len(), 1);
    assert_eq!(w.closed[0].0, "trace-step-wait-ship-lock");
    assert_eq!(w.card.auto_queued_count, 2);
}

#[test]
fn app_or_decisions_or_needs_maintainer_dig_opens_waiting_topic_instead_of_auto_queue() {
    let trace = [
        r#"2026-12-14T08:00:00Z {"name":"wait","ms":2400000,"id":"1.1","for":"ship-lock","lane":"app"}"#,
    ]
    .join("\n");
    let mut w = FakeWorld::base();
    w.dig_reply = Some(format!(
        "SCOPE: dev-only\n\
         ITEM tools sneaky-app\n**Change app** *(M · behaviour)* Touches app and decisions.\nFiles: crates/prw/src/lib.rs, DECISIONS.md\nGain: 10 min saved\nFollows: DECISIONS \"{DECISION}\"\nEND ITEM\n"
    ));
    OptimizerEngine::pass(&mut w, &trace, "2026-12-14", None, "");
    assert_eq!(w.added.len(), 0);
    assert_eq!(w.topics.len(), 1);
    assert_eq!(w.topics[0].0, "trace-step-wait-ship-lock");
    assert!(w.topics[0].1.contains("State: open. Opened: 2026-12-14"));

    let mut w2 = FakeWorld::base();
    w2.dig_reply = Some("SCOPE: needs-maintainer\nNeed UI decision.\nREADY optimizer\n".into());
    OptimizerEngine::pass(&mut w2, &trace, "2026-12-14", None, "");
    assert_eq!(w2.added.len(), 0);
    assert_eq!(w2.topics.len(), 1);
    assert!(w2.topics[0].1.contains("Dig scope: needs maintainer"));
}

fn ship_lock_wait(day: &str, minutes: u64) -> String {
    format!(
        r#"{day}T08:00:00Z {{"name":"wait","ms":{},"id":"1.1","for":"ship-lock","lane":"tools"}}"#,
        minutes * 60_000
    )
}

fn dev_only_reply(title: &str) -> String {
    format!(
        "SCOPE: dev-only\n\
         ITEM tools fix\n**{title}** *(S · behaviour)* Cuts ship lock.\nFiles: dev/board-window/src/ship/mod.rs\nGain: 20 min saved\nFollows: DECISIONS \"{DECISION}\"\nEND ITEM\n"
    )
}

fn pass_on(w: &mut FakeWorld, trace: &str, day: &str, today: &str) {
    w.today = today.into();
    OptimizerEngine::pass(w, trace, day, None, "");
}

fn with_one_queued_fix() -> FakeWorld {
    let mut w = FakeWorld::base();
    w.dig_reply = Some(dev_only_reply("Cut ship lock"));
    pass_on(
        &mut w,
        &ship_lock_wait("2026-12-14", 40),
        "2026-12-14",
        "2026-12-15",
    );
    assert_eq!(w.card.tracked.len(), 1);
    assert_eq!(w.card.tracked[0].item_id, "cut-ship-lock");
    w
}

#[test]
fn shipped_fix_verifies_on_a_later_day_and_reopens_if_still_over_budget() {
    let mut w = with_one_queued_fix();
    w.shipped = BTreeMap::from([("cut-ship-lock".into(), "2026-12-15".into())]);
    w.dig_reply = Some("SCOPE: needs-maintainer\n".into());
    pass_on(
        &mut w,
        &ship_lock_wait("2026-12-15", 35),
        "2026-12-15",
        "2026-12-16",
    );
    assert_eq!(w.card.tracked[0].shipped_day.as_deref(), Some("2026-12-15"));
    assert_eq!(
        w.card.tracked[0].after, None,
        "that day ran without the fix"
    );
    assert_eq!(w.topics.len(), 0, "unverified -> not asked again");

    pass_on(
        &mut w,
        &ship_lock_wait("2026-12-16", 35),
        "2026-12-16",
        "2026-12-16",
    );
    assert_eq!(w.card.tracked[0].after, None, "a day still running");

    pass_on(
        &mut w,
        &ship_lock_wait("2026-12-16", 35),
        "2026-12-16",
        "2026-12-17",
    );
    assert_eq!(w.card.tracked[0].baseline, 40);
    assert_eq!(w.card.tracked[0].after, Some(35));
    assert!(w.card.tracked[0].reopened);
    assert_eq!(
        w.topics.len(),
        1,
        "still over budget -> immediately reopened"
    );
}

#[test]
fn open_item_with_older_shipped_same_id_waits_for_its_own_ship() {
    let refusals = |day: &str, count: usize| -> String {
        (0..count)
            .map(|i| {
                format!(
                    r#"{day}T10:{i:02}:00Z {{"name":"hook","ms":10,"id":"1.{i}","hook":"guard","verdict":"deny","rule":"stash"}}"#
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut w = FakeWorld::base();
    let id = "check-why-guard-stash-refuses-so-often";
    w.existing = vec![id.into()];
    w.shipped.insert(id.into(), "2026-12-16".into());
    w.card.tracked.push(TrackedFix {
        key: "refusals:guard stash".into(),
        item_id: id.into(),
        queued_day: "2026-12-17".into(),
        baseline: 10,
        allowed: 4,
        shipped_day: None,
        after: None,
        reopened: false,
    });

    pass_on(
        &mut w,
        &refusals("2026-12-18", 8),
        "2026-12-18",
        "2026-12-19",
    );
    assert_eq!(w.card.tracked[0].shipped_day, None);
    assert_eq!(w.card.tracked[0].after, None);
    assert!(!w.said.iter().any(|line| line.contains("reopening")));

    w.existing.clear();
    w.shipped.insert(id.into(), "2026-12-20".into());
    pass_on(
        &mut w,
        &refusals("2026-12-21", 2),
        "2026-12-21",
        "2026-12-22",
    );
    assert_eq!(w.card.tracked[0].shipped_day.as_deref(), Some("2026-12-20"));
    assert_eq!(w.card.tracked[0].after, Some(2));
    assert!(!w.card.tracked[0].reopened);

    let mut w_app = FakeWorld::base();
    let app_id = "cut-app-round-time";
    w_app.existing = vec![app_id.into()];
    w_app.shipped.insert(app_id.into(), "2026-12-16".into());
    w_app.card.tracked.push(TrackedFix {
        key: "app:round".into(),
        item_id: app_id.into(),
        queued_day: "2026-12-17".into(),
        baseline: 50_000,
        allowed: 20_000,
        shipped_day: None,
        after: None,
        reopened: false,
    });
    w_app.today = "2026-12-19".into();
    let spans18 = app_spans_day("2026-12-18", None, 40_000.0, None, 1.0, 2_000.0, 200.0);
    OptimizerEngine::pass(&mut w_app, "", "2026-12-18", Some(&spans18), "");
    assert_eq!(w_app.card.tracked[0].shipped_day, None);
    assert_eq!(w_app.card.tracked[0].after, None);
    assert!(!w_app.said.iter().any(|line| line.contains("reopening")));

    w_app.existing.clear();
    w_app.shipped.insert(app_id.into(), "2026-12-20".into());
    w_app.today = "2026-12-22".into();
    let spans21 = app_spans_day("2026-12-21", None, 15_000.0, None, 1.0, 2_000.0, 200.0);
    OptimizerEngine::pass(&mut w_app, "", "2026-12-21", Some(&spans21), "");
    assert_eq!(
        w_app.card.tracked[0].shipped_day.as_deref(),
        Some("2026-12-20")
    );
    assert_eq!(w_app.card.tracked[0].after, Some(15_000));
    assert!(!w_app.card.tracked[0].reopened);
}

#[test]
fn a_key_the_day_never_measured_is_not_verified_as_zero() {
    let mut card = Scorecard::default();
    card.budgets.ensure_defaults();
    let fix = |key: &str, allowed: u64| TrackedFix {
        key: key.into(),
        item_id: key.into(),
        queued_day: "2026-12-10".into(),
        baseline: 50,
        allowed,
        shipped_day: Some("2026-12-11".into()),
        after: None,
        reopened: false,
    };
    card.tracked = vec![
        fix("step:cargo", 15),
        fix("span:check.round", 120_000),
        fix("slow:prw::suite slow_one", 10),
        fix("fails:cargo", 1),
        fix("refusals:guard stash", 4),
        fix("step:wait:ship-lock", 20),
    ];
    let shipped: BTreeMap<String, String> = card
        .tracked
        .iter()
        .map(|f| (f.item_id.clone(), "2026-12-11".into()))
        .collect();
    let day = DayMetrics {
        day: "2026-12-14".into(),
        active: true,
        ..DayMetrics::default()
    };
    let observed = BTreeMap::from([
        ("span:check.round".to_string(), 180_000),
        ("fails:cargo".to_string(), 3),
    ]);
    let got: Vec<(String, u64, bool)> = card
        .verify_shipped("2026-12-15", &day, &observed, &shipped)
        .into_iter()
        .map(|v| (v.key, v.after, v.still_over))
        .collect();
    let want = |key: &str, after: u64, over: bool| (key.to_string(), after, over);
    assert_eq!(
        got,
        [
            want("span:check.round", 180_000, true),
            want("fails:cargo", 3, true),
            want("refusals:guard stash", 0, false),
            want("step:wait:ship-lock", 0, false),
        ]
    );
}

#[test]
fn every_fail_and_refusal_count_is_observed() {
    let trace = r#"2026-12-14T10:10:00Z {"name":"cargo","ms":60000,"id":"1.1","lane":"tools","result":"fail"}"#;
    let lines: Vec<Line> = trace.lines().filter_map(Line::parse).collect();
    let analysis = Analyzer::analyze(&lines, "2026-12-14", &Budgets::default(), None, "", "");
    assert_eq!(analysis.observed.get("fails:cargo"), Some(&1));
    assert_eq!(analysis.findings, []);
}

#[test]
fn cargo_fails_on_different_logs_do_not_lump_together() {
    let trace = [
        r#"2026-12-22T03:03:41Z {"name":"cargo","ms":37088,"id":"16002.1","failed":1,"log":"quick-6fb2de0.log","result":"fail"}"#,
        r#"2026-12-22T03:14:46Z {"name":"cargo","ms":441309,"id":"47428.1","failed":1,"log":"quick-396d368.log","result":"fail"}"#,
    ]
    .join("\n");
    let lines: Vec<Line> = trace.lines().filter_map(Line::parse).collect();
    let analysis = Analyzer::analyze(&lines, "2026-12-22", &Budgets::default(), None, "", "");
    assert_eq!(analysis.observed.get("fails:cargo"), None);
    assert_eq!(
        analysis.observed.get("fails:cargo of quick-6fb2de0"),
        Some(&1)
    );
    assert_eq!(
        analysis.observed.get("fails:cargo of quick-396d368"),
        Some(&1)
    );
    assert_eq!(analysis.findings, []);
}

#[test]
fn cargo_fails_on_different_logs_for_one_item_do_not_lump_together() {
    let trace = [
        r#"2026-12-24T21:36:00Z {"name":"cargo","ms":56912,"id":"72525.6","failed":1,"item":"The menu-bar panel opens over full-screen apps on Mac","log":"quick-045a4e9.log","result":"fail"}"#,
        r#"2026-12-24T21:40:36Z {"name":"cargo","ms":207813,"id":"72525.9","failed":1,"item":"The menu-bar panel opens over full-screen apps on Mac","log":"quick-162e0c9.log","result":"fail"}"#,
    ]
    .join("\n");
    let lines: Vec<Line> = trace.lines().filter_map(Line::parse).collect();
    let analysis = Analyzer::analyze(&lines, "2026-12-24", &Budgets::default(), None, "", "");
    assert_eq!(
        analysis
            .observed
            .get("fails:cargo of The menu-bar panel opens over full-screen apps on Mac"),
        None
    );
    assert_eq!(
        analysis.observed.get("fails:cargo of quick-045a4e9"),
        Some(&1)
    );
    assert_eq!(
        analysis.observed.get("fails:cargo of quick-162e0c9"),
        Some(&1)
    );
    assert_eq!(analysis.findings, []);
}

#[test]
fn a_second_pass_over_a_day_counts_it_once_and_a_day_still_running_not_at_all() {
    let trace = ship_lock_wait("2026-12-14", 1);
    let mut w = FakeWorld::base();
    let streak = |w: &FakeWorld| w.card.budgets.rules["step:wait:ship-lock"].streak;
    pass_on(&mut w, &trace, "2026-12-14", "2026-12-14");
    assert_eq!(streak(&w), 0);
    for _ in 0..3 {
        pass_on(&mut w, &trace, "2026-12-14", "2026-12-15");
    }
    assert_eq!(streak(&w), 1);
    assert_eq!(w.card.budgets.limit_for("step:wait:ship-lock"), Some(20));
}

#[test]
fn an_active_day_without_a_step_leaves_its_budget_alone() {
    let mut w = FakeWorld::base();
    let trace = ship_lock_wait("2026-12-14", 1);
    pass_on(&mut w, &trace, "2026-12-14", "2026-12-15");
    for key in [
        "step:cargo",
        "step:ship",
        "step:session:build",
        "tokens:session:build",
    ] {
        assert_eq!(w.card.budgets.rules[key].streak, 0, "{key}");
    }
    assert_eq!(w.card.budgets.rules["step:wait:train"].streak, 1);
}

#[test]
fn a_fix_that_left_the_queue_unshipped_frees_its_key() {
    let mut w = with_one_queued_fix();
    w.prompts.clear();
    w.existing = vec!["cut-ship-lock".into()];
    pass_on(
        &mut w,
        &ship_lock_wait("2026-12-15", 40),
        "2026-12-15",
        "2026-12-16",
    );
    assert_eq!(w.prompts.len(), 0, "still queued");

    w.existing.clear();
    pass_on(
        &mut w,
        &ship_lock_wait("2026-12-16", 40),
        "2026-12-16",
        "2026-12-17",
    );
    assert_eq!(w.prompts.len(), 1, "deleted unshipped -> dug again");
}

#[test]
fn slashes_in_gain_and_follows_lines_are_not_files() {
    let text = "**Cut waits** *(S · behaviour)* Faster.\nFiles:\n- dev/board-window/src/ship/mod.rs\nGain: 20 min/day, 3 tokens/item\nFollows: DECISIONS \"Waits of 2 s/run\"\n";
    let item = ProposedItem {
        lane: "tools".into(),
        slug: "cut-waits".into(),
        text: text.into(),
    };
    assert!(OptimizerEngine::is_dev_only_item(
        &item,
        "- **Waits of 2 s/run**\n"
    ));
    assert!(DevBug::is(
        "**Waits** *(S · bug)* Slow.\nFiles: dev/a.rs\nGain: 5 min/day\n"
    ));
}

#[test]
fn an_unconfirmed_dev_only_item_is_queued_high() {
    let w = queueworld::ready("optimizer-add");
    let text =
        "**Cut ship lock** *(S · behaviour)* Cuts it.\nFiles: dev/work.md\nGain: 20 min saved\n";
    let added = add_item(&w.q, text, true);
    assert!(added.ok, "{}", added.said);
    let json = queueworld::json_of(&w.q, &format!("tools/{}.json", added.id));
    assert_eq!(json["priority"], "high");
}

#[test]
fn open_topic_writes_new_topic_and_keeps_existing_open_topic() {
    let tools = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("optimizer-open-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tools);
    let file = tools.join("topics/trace-step-cargo.md");
    let first = "# trace-step-cargo\n\nFirst.\nState: open. Opened: 2026-12-14\nTrace: step:cargo\n\n## Facts\n\n- the first time\n";
    let second = "# trace-step-cargo\n\nSecond.\nState: open. Opened: 2026-12-20\nTrace: step:cargo\n\n## Facts\n\n- the second time\n";
    open_topic(&tools, "trace-step-cargo", first).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), first);

    open_topic(&tools, "trace-step-cargo", second).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), first);
    assert_eq!(open_trace_keys_in(&tools), ["step:cargo"]);
    let _ = fs::remove_dir_all(&tools);
}

#[test]
fn paused_optimizer_records_scorecard_but_queues_and_digs_nothing() {
    let trace = [
        r#"2026-12-14T08:00:00Z {"name":"wait","ms":2400000,"id":"1.1","for":"ship-lock","lane":"tools"}"#,
        r#"2026-12-14T10:10:00Z {"name":"cargo","ms":60000,"id":"1.2","lane":"tools","item":"X","result":"fail"}"#,
        r#"2026-12-14T10:15:00Z {"name":"cargo","ms":60000,"id":"1.3","lane":"tools","item":"X","result":"fail"}"#,
    ]
    .join("\n");
    let mut w = FakeWorld::base();
    w.paused = true;
    OptimizerEngine::pass(&mut w, &trace, "2026-12-14", None, "");
    assert_eq!(w.card.days.len(), 1);
    assert_eq!(w.added.len(), 0);
    assert_eq!(w.topics.len(), 0);
    assert_eq!(w.prompts.len(), 0);
    assert_eq!(
        w.said,
        ["optimizer: paused, no items queued or digs started"]
    );
}

#[derive(Default)]
struct Panes(RefCell<Vec<(String, String)>>);

impl SessionHost for Panes {
    fn has(&self, name: &str) -> bool {
        self.0.borrow().iter().any(|(pane, _)| pane == name)
    }
    fn start(&self, name: &str, command: &str) {
        self.0.borrow_mut().push((name.into(), command.into()));
    }
    fn kill(&self, _: &str) {}
    fn list(&self) -> Vec<String> {
        self.0
            .borrow()
            .iter()
            .map(|(pane, _)| pane.clone())
            .collect()
    }
}

const RUN: &str =
    "LANE=tools /usr/sbin/taskpolicy -c utility caffeinate -i /t/dev/board-window/target/release/prw-dev run optimizer";

#[test]
fn start_spawns_once_and_skips_when_running() {
    let panes = Panes::default();
    let tools = Path::new("/t/dev");
    let said = start(tools, None, &panes).unwrap();
    assert_eq!(
        said,
        "optimizer started: prw-dev run attach pr-watch-optimizer"
    );
    assert_eq!(
        start(tools, None, &panes).unwrap(),
        "an optimizer pass already runs"
    );
    assert_eq!(
        *panes.0.borrow(),
        [("pr-watch-optimizer".to_string(), RUN.to_string())]
    );
}

#[test]
fn rotation_only_spawns_the_pass_so_the_health_loop_goes_on() {
    let tools = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("optimizer-rotation-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tools);
    fs::create_dir_all(tools.join("state")).unwrap();
    let panes = Panes::default();
    run_rotation(&tools, "2026-12-13", &panes);
    let started = panes.0.borrow();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].0, "pr-watch-optimizer");
    assert!(
        started[0].1.ends_with("run optimizer --day 2026-12-13"),
        "{}",
        started[0].1
    );
    assert!(!tools.join("state/perf-scorecard.json").exists());
    assert!(!tools.join("state/.watchdog-optimizer").exists());
    let _ = fs::remove_dir_all(&tools);
}

fn sample_item(id: &str) -> Item {
    Item {
        id: id.into(),
        title: format!("Title for {id}"),
        size: Size::S,
        kind: ItemKind::Bug,
        lane: "tools".into(),
        queued: Some("2026-12-14 00:00".into()),
        retry: None,
        confirmed: vec![],
        waits: vec![],
        needs: vec![],
        group: None,
        steps: vec![],
        valuable: None,
        later_by: None,
        parked: None,
        cut: None,
        done: None,
        priority: None,
        priority_by: None,
        vip: None,
    }
}

#[test]
fn real_helpers_read_open_topics_existing_shipped_and_roundtrip_scorecard() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("optimizer-real-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let pairs = Pairs::at(base.join("queue"));
    pairs
        .write_pair("queued", &sample_item("queued-one"), "body\n")
        .unwrap();
    pairs
        .write_pair("parked", &sample_item("parked-one"), "body\n")
        .unwrap();
    pairs
        .write_pair("later", &sample_item("later-one"), "body\n")
        .unwrap();
    pairs
        .write_pair("done", &sample_item("done-one"), "body\n")
        .unwrap();

    let existing = existing_ids_in(&pairs, "tools");
    assert!(existing.contains(&"queued-one".to_string()));
    assert!(existing.contains(&"parked-one".to_string()));
    assert!(existing.contains(&"later-one".to_string()));
    assert!(!existing.contains(&"done-one".to_string()));

    let tools = base.join("dev");
    let topics_dir = tools.join("topics");
    fs::create_dir_all(&topics_dir).unwrap();
    fs::write(
        topics_dir.join("ship-lock-waits.md"),
        "# ship-lock-waits\n\nSummary.\nState: open. Opened: 2026-12-10\nTrace: step:wait:ship-lock\n",
    )
    .unwrap();
    fs::write(
        topics_dir.join("closed-one.md"),
        "# closed-one\n\nSummary.\nState: closed. Opened: 2026-12-01\nTrace: step:cargo\n",
    )
    .unwrap();
    assert_eq!(open_trace_keys_in(&tools), ["step:wait:ship-lock"]);

    let card_path = base.join("state/perf-scorecard.json");
    let mut card = Scorecard::default();
    card.budgets.ensure_defaults();
    card.record_day(DayMetrics {
        day: "2026-12-14".into(),
        pushes: 3,
        active: true,
        ..DayMetrics::default()
    });
    card.write(&card_path);
    let read = Scorecard::read(&card_path).unwrap();
    assert_eq!(read.days.len(), 1);
    assert_eq!(read.budgets.limit_for("step:wait:train"), Some(25));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_broken_scorecard_leaves_the_file_unchanged_and_queues_nothing() {
    let w = queueworld::ready("optimizer-broken-scorecard");
    let state = w.q.tools.join("state");
    fs::create_dir_all(&state).unwrap();
    let card_path = state.join("perf-scorecard.json");
    let broken = b"{not json";
    fs::write(&card_path, broken).unwrap();
    let mut real = prw_dev::cmds::optimizer::Real::at(&w.q.tools);
    OptimizerEngine::pass(&mut real, "", "2026-12-22", None, "");
    assert_eq!(fs::read(&card_path).unwrap(), broken);
    let log = fs::read_to_string(state.join("queue.log")).unwrap_or_default();
    assert!(log.contains("perf-scorecard.json"), "{log}");
}

#[test]
fn shipped_ids_in_reads_done_date_from_queue_history_after_ship_deletes_file() {
    let w = queueworld::ready("optimizer-shipped");
    let text =
        "**Cut ship lock** *(S · behaviour)* Cuts it.\nFiles: dev/work.md\nGain: 20 min saved\n";
    let added = add_item(&w.q, text, true);
    assert!(added.ok, "{}", added.said);
    w.q.done("tools", &added.id, crate::queueworld::LANDED)
        .unwrap();
    w.q.branch.save("done: Cut ship lock (0baff55)");
    w.q.shipped("tools", &added.id, "Cut ship lock");
    w.q.branch.save("shipped: Cut ship lock");
    assert!(!w
        .q
        .pairs
        .root
        .join(format!("done/tools/{}.json", added.id))
        .exists());
    let shipped = shipped_ids_in(&w.q, "tools");
    let date = shipped.get(&added.id).expect("shipped id in git history");
    assert_eq!(date.len(), 10, "{date}");
    assert_eq!(&date[4..5], "-");
    assert_eq!(&date[7..8], "-");
}

#[test]
fn pass_capped_on_run_day_skips_dig_and_topic() {
    let mut w = FakeWorld::base();
    w.card.auto_queued_day = "2026-12-15".into();
    w.card.auto_queued_count = 2;
    w.dig_reply = Some(dev_only_reply("Cut ship lock"));
    pass_on(
        &mut w,
        &ship_lock_wait("2026-12-14", 40),
        "2026-12-14",
        "2026-12-15",
    );
    assert_eq!(w.prompts.len(), 0);
    assert_eq!(w.added.len(), 0);
    assert_eq!(w.topics.len(), 0);
}

#[test]
fn pass_cap_counts_run_day_not_trace_day() {
    let mut w = FakeWorld::base();
    w.dig_reply = Some(format!(
        "SCOPE: dev-only\n\
         ITEM tools fix-one\n**First speed fix** *(S · behaviour)* Cuts ship lock.\nFiles: dev/board-window/src/ship/mod.rs\nGain: 15 min saved\nFollows: DECISIONS \"{DECISION}\"\nEND ITEM\n\
         ITEM tools fix-two\n**Second speed fix** *(S · behaviour)* Cuts lock again.\nFiles: dev/board-window/src/cmds/ship.rs\nGain: 10 min saved\nFollows: DECISIONS \"{DECISION}\"\nEND ITEM\n"
    ));
    pass_on(
        &mut w,
        &ship_lock_wait("2026-12-14", 40),
        "2026-12-14",
        "2026-12-15",
    );
    assert_eq!(w.card.auto_queued_day, "2026-12-15");
    assert_eq!(w.card.auto_queued_count, 2);

    w.prompts.clear();
    w.card.tracked.clear();
    pass_on(
        &mut w,
        &ship_lock_wait("2026-12-13", 40),
        "2026-12-13",
        "2026-12-15",
    );
    assert_eq!(w.prompts.len(), 0, "still capped on run day 2026-12-15");
    assert_eq!(w.topics.len(), 0);

    w.dig_reply = Some("SCOPE: needs-maintainer\n".into());
    pass_on(
        &mut w,
        &ship_lock_wait("2026-12-14", 40),
        "2026-12-14",
        "2026-12-16",
    );
    assert_eq!(w.prompts.len(), 1, "new run day 2026-12-16 has room");
    assert_eq!(w.topics.len(), 1, "needs-maintainer opens topic");
}

fn app_spans_day(
    day: &str,
    v: Option<&str>,
    round_p95: f64,
    frames_over: Option<u64>,
    rest_cpu: f64,
    round_cpu: f64,
    mem_mb: f64,
) -> serde_json::Value {
    let mut spans = vec![json!({
        "span": "check.round",
        "p50_ms": round_p95 / 2.0,
        "p95_ms": round_p95,
        "budget_ms": 120000.0
    })];
    if let Some(over) = frames_over {
        spans.push(json!({
            "span": "window.frame",
            "p95_ms": 150.0,
            "over": over,
            "budget_ms": 100.0
        }));
    }
    let weight = json!({
        "rest_cpu_pct": rest_cpu,
        "round_cpu_p95_ms": round_cpu,
        "mem_p95_mb": mem_mb,
        "round_within_20s_pct": 85.5
    });
    match v {
        Some(ver) => json!({
            "day": day,
            "spans": spans,
            "weight": weight,
            "versions": [{"v": ver, "spans": spans, "weight": weight}]
        }),
        None => json!({
            "day": day,
            "spans": spans,
            "weight": weight
        }),
    }
}

#[test]
fn app_hunt_under_limit_ratchets_after_3_spans_days_to_floor_and_frames_stays_0() {
    let mut w = FakeWorld::base();
    w.today = "2026-12-25".into();
    for day in ["2026-12-18", "2026-12-19", "2026-12-20"] {
        let spans = app_spans_day(day, Some("v1.1.0"), 15_000.0, None, 1.5, 3_000.0, 200.0);
        OptimizerEngine::pass(&mut w, "", day, Some(&spans), "");
    }
    assert_eq!(w.topics, []);
    assert_eq!(w.card.budgets.limit_for("app:round"), Some(16_000));
    assert_eq!(w.card.budgets.limit_for("app:rest-cpu"), Some(16));
    assert_eq!(w.card.budgets.limit_for("app:round-cpu"), Some(3_200));
    assert_eq!(w.card.budgets.limit_for("app:memory"), Some(240));
    assert_eq!(w.card.budgets.limit_for("app:frames"), Some(0));

    for i in 1..=25u32 {
        let day = format!("2027-01-{i:02}");
        let spans = app_spans_day(&day, Some("v1.1.0"), 1_000.0, Some(0), 0.1, 100.0, 50.0);
        OptimizerEngine::pass(&mut w, "", &day, Some(&spans), "");
    }
    assert_eq!(w.card.budgets.limit_for("app:round"), Some(8_000));
    assert_eq!(w.card.budgets.limit_for("app:rest-cpu"), Some(5));
    assert_eq!(w.card.budgets.limit_for("app:round-cpu"), Some(1_000));
    assert_eq!(w.card.budgets.limit_for("app:memory"), Some(150));
    assert_eq!(w.card.budgets.limit_for("app:frames"), Some(0));
}

#[test]
fn app_hunt_over_with_tracked_open_is_quiet_until_last_fix_ships_and_day_passes() {
    let mut w = FakeWorld::base();
    w.today = "2026-12-22".into();
    w.dig_reply = Some("SCOPE: needs-maintainer\n".into());
    w.existing = vec!["fix-a".into(), "fix-b".into()];
    w.card.tracked = vec![
        TrackedFix {
            key: "app:round".into(),
            item_id: "fix-a".into(),
            queued_day: "2026-12-17".into(),
            baseline: 50_000,
            allowed: 20_000,
            shipped_day: None,
            after: None,
            reopened: false,
        },
        TrackedFix {
            key: "app:round".into(),
            item_id: "fix-b".into(),
            queued_day: "2026-12-17".into(),
            baseline: 50_000,
            allowed: 20_000,
            shipped_day: None,
            after: None,
            reopened: false,
        },
    ];

    let spans18 = app_spans_day("2026-12-18", None, 45_000.0, None, 1.0, 2_000.0, 200.0);
    OptimizerEngine::pass(&mut w, "", "2026-12-19", Some(&spans18), "");
    assert_eq!(w.topics, []);

    w.existing = vec!["fix-b".into()];
    w.shipped.insert("fix-a".into(), "2026-12-18".into());
    let spans19 = app_spans_day("2026-12-19", None, 40_000.0, None, 1.0, 2_000.0, 200.0);
    OptimizerEngine::pass(&mut w, "", "2026-12-20", Some(&spans19), "");
    assert_eq!(w.topics, []);
    assert_eq!(w.card.tracked[0].after, Some(40_000));
    assert_eq!(w.card.tracked[1].after, None);

    w.existing.clear();
    w.shipped.insert("fix-b".into(), "2026-12-20".into());
    let spans20 = app_spans_day("2026-12-20", None, 38_000.0, None, 1.0, 2_000.0, 200.0);
    OptimizerEngine::pass(&mut w, "", "2026-12-21", Some(&spans20), "");
    assert_eq!(w.topics, []);
    assert_eq!(w.card.tracked[1].after, None);

    let spans21 = app_spans_day("2026-12-21", None, 35_000.0, None, 1.0, 2_000.0, 200.0);
    OptimizerEngine::pass(&mut w, "", "2026-12-21", Some(&spans21), "");
    assert_eq!(w.card.tracked[1].after, Some(35_000));
    assert!(w.card.tracked[1].reopened);
    assert_eq!(w.topics.len(), 1);
}

#[test]
fn app_hunt_version_holds_fix_gates_verification_and_unknown_tag_uses_day_rule() {
    let mut w = FakeWorld::base();
    w.today = "2026-12-25".into();
    w.dig_reply = Some("SCOPE: needs-maintainer\n".into());
    w.shipped.insert("fix-v".into(), "2026-12-18".into());
    w.card.tracked = vec![TrackedFix {
        key: "app:round".into(),
        item_id: "fix-v".into(),
        queued_day: "2026-12-17".into(),
        baseline: 50_000,
        allowed: 20_000,
        shipped_day: None,
        after: None,
        reopened: false,
    }];

    w.version_holds
        .insert(("fix-v".into(), "v1.0.0".into()), Some(false));
    let spans19 = app_spans_day(
        "2026-12-19",
        Some("v1.0.0"),
        40_000.0,
        None,
        1.0,
        2_000.0,
        200.0,
    );
    OptimizerEngine::pass(&mut w, "", "2026-12-20", Some(&spans19), "");
    assert_eq!(w.card.tracked[0].after, None);
    assert_eq!(w.topics, []);

    w.version_holds
        .insert(("fix-v".into(), "v1.1.0".into()), Some(true));
    let spans20 = app_spans_day(
        "2026-12-20",
        Some("v1.1.0"),
        35_000.0,
        None,
        1.0,
        2_000.0,
        200.0,
    );
    OptimizerEngine::pass(&mut w, "", "2026-12-21", Some(&spans20), "");
    assert_eq!(w.card.tracked[0].after, Some(35_000));
    assert_eq!(w.topics.len(), 1);

    let mut w2 = FakeWorld::base();
    w2.today = "2026-12-25".into();
    w2.shipped.insert("fix-u".into(), "2026-12-18".into());
    w2.card.tracked = vec![TrackedFix {
        key: "app:round".into(),
        item_id: "fix-u".into(),
        queued_day: "2026-12-17".into(),
        baseline: 50_000,
        allowed: 20_000,
        shipped_day: None,
        after: None,
        reopened: false,
    }];
    let spans_unknown = app_spans_day(
        "2026-12-19",
        Some("v9.9.9"),
        15_000.0,
        None,
        1.0,
        2_000.0,
        200.0,
    );
    OptimizerEngine::pass(&mut w2, "", "2026-12-20", Some(&spans_unknown), "");
    assert_eq!(w2.card.tracked[0].after, Some(15_000));
    assert!(!w2.card.tracked[0].reopened);
}

#[test]
fn app_hunt_versions_picks_newest_with_round_and_falls_back_to_day_totals() {
    let budgets = Budgets::default();
    let two_versions = json!({
        "day": "2026-12-18",
        "spans": [{"span": "check.round", "p50_ms": 40000.0, "p95_ms": 60000.0}],
        "versions": [
            {
                "v": "v1.0.0",
                "spans": [
                    {"span": "check.round", "p50_ms": 50000.0, "p95_ms": 80000.0},
                    {"span": "window.frame", "p95_ms": 200.0, "over": 5}
                ],
                "weight": {"rest_cpu_pct": 10.0, "round_cpu_p95_ms": 9000.0, "mem_p95_mb": 400.0}
            },
            {
                "v": "v1.1.0",
                "spans": [{"span": "check.round", "p50_ms": 8000.0, "p95_ms": 15000.0}],
                "weight": {"rest_cpu_pct": 1.0, "round_cpu_p95_ms": 2000.0, "mem_p95_mb": 200.0}
            },
            {
                "v": "v1.2.0",
                "spans": [{"span": "window.frame", "p95_ms": 50.0, "over": 2}]
            }
        ]
    });
    let res = Analyzer::spans_of(&two_versions, "", &budgets);
    let app = res.app.expect("v1.1.0 chosen");
    assert_eq!(app.version.as_deref(), Some("v1.1.0"));
    assert_eq!(app.round_p95_ms, Some(15_000));
    assert_eq!(app.frames_over, Some(0));
    assert_eq!(res.findings, []);

    let no_versions = app_spans_day("2026-12-18", None, 25_000.0, Some(1), 1.0, 2_000.0, 200.0);
    let res2 = Analyzer::spans_of(&no_versions, "", &budgets);
    assert_eq!(res2.app.as_ref().and_then(|a| a.version.as_deref()), None);
    assert_eq!(res2.app_observed.get("app:round"), Some(&25_000));
    assert_eq!(res2.app_observed.get("app:frames"), Some(&1));
    assert!(res2.findings.iter().any(|f| f.key == "app:round"));
    assert!(res2.findings.iter().any(|f| f.key == "app:frames"));
}

#[test]
fn app_hunt_no_app_numbers_moves_nothing_and_dev_idle_day_counts_once_without_wiping_row() {
    let mut w = FakeWorld::base();
    w.today = "2026-12-25".into();
    let no_round = json!({
        "day": "2026-12-18",
        "spans": [{"span": "github.call", "p95_ms": 500.0, "budget_ms": 10000.0}]
    });
    OptimizerEngine::pass(&mut w, "", "2026-12-18", Some(&no_round), "");
    assert_eq!(w.card.budgets.rules["app:round"].streak, 0);
    assert!(w.card.days.iter().all(|d| d.app.is_none()));

    let good = app_spans_day(
        "2026-12-19",
        Some("v1.1.0"),
        12_000.0,
        None,
        1.0,
        2_000.0,
        200.0,
    );
    OptimizerEngine::pass(&mut w, "", "2026-12-20", Some(&good), "");
    assert_eq!(w.card.budgets.rules["app:round"].streak, 1);
    let row19 = w.card.days.iter().find(|d| d.day == "2026-12-19").unwrap();
    assert_eq!(
        row19.app.as_ref().and_then(|a| a.round_p95_ms),
        Some(12_000)
    );

    OptimizerEngine::pass(&mut w, "", "2026-12-19", Some(&good), "");
    assert_eq!(w.card.budgets.rules["app:round"].streak, 1);
    let row19_again = w.card.days.iter().find(|d| d.day == "2026-12-19").unwrap();
    assert_eq!(
        row19_again.app.as_ref().and_then(|a| a.round_p95_ms),
        Some(12_000)
    );
}

#[test]
fn app_hunt_round_130s_produces_single_app_round_finding() {
    let spans = json!({
        "day": "2026-12-18",
        "spans": [{"span": "check.round", "p50_ms": 60000.0, "p95_ms": 130000.0, "budget_ms": 120000.0}]
    });
    let res = Analyzer::spans_of(&spans, "", &Budgets::default());
    assert_eq!(res.findings.len(), 1);
    assert_eq!(res.findings[0].key, "app:round");
    assert_eq!(res.findings[0].kind, FindingKind::AppHunt);
    assert_eq!(res.p95_map.get("check.round"), Some(&130_000));
}

#[test]
fn old_scorecard_keeps_history_and_gets_new_limits() {
    let base = std::env::temp_dir().join("prw-opt-old-scorecard");
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    let path = base.join("perf-scorecard.json");
    let old_json = json!({
        "days": [{
            "day": "2026-12-16",
            "pushes": 4,
            "ship_min": {"p50": 5, "p95": 10},
            "cargo_min": {"p50": 3, "p95": 6},
            "wait_train_min": {"p50": 2, "p95": 4},
            "session_build_min": {"p50": 8, "p95": 15},
            "session_build_k": {"p50": 500, "p95": 1000},
            "locks": {"cargo_lock_min": 1, "ship_lock_min": 2, "tools_land_lock_min": 0, "legacy_lock_min": 0},
            "tokens_per_shipped_k": 900,
            "retry_park_pct": 5,
            "overhead_pct": 10,
            "app_spans_p95_ms": {"check.round": 69066},
            "slow_tests_s": {},
            "active": true
        }],
        "budgets": {"rules": {"step:cargo": {"limit": 12, "floor": 3, "streak": 1}}},
        "tracked": [{
            "key": "step:cargo",
            "item_id": "old-fix",
            "queued_day": "2026-12-10",
            "baseline": 18,
            "allowed": 15,
            "shipped_day": null,
            "after": null,
            "reopened": false
        }],
        "last_spans_day": "2026-12-15",
        "judged_day": "2026-12-16"
    });
    fs::write(&path, serde_json::to_string_pretty(&old_json).unwrap()).unwrap();

    let card = Scorecard::read(&path).unwrap();
    assert_eq!(card.days.len(), 1);
    assert_eq!(card.days[0].day, "2026-12-16");
    assert_eq!(card.budgets.limit_for("step:cargo"), Some(12));
    assert_eq!(card.budgets.limit_for("app:round"), Some(20_000));
    assert_eq!(card.tracked.len(), 1);
    assert_eq!(card.tracked[0].item_id, "old-fix");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn tracked_seed_in_app_and_refactor_survives_drop_closed_and_reads_done() {
    let w = queueworld::ready("optimizer-multi-lane");
    let app_text = "**App round fix** *(S · behaviour)* Faster.\nFiles: crates/core/src/lib.rs\n";
    let ref_text =
        "**Window frame fix** *(S · behaviour)* Faster.\nFiles: crates/window/src/lib.rs\n";
    let mut app_item = sample_item("app-round-fix");
    app_item.lane = "app".into();
    let mut ref_item = sample_item("window-frame-fix");
    ref_item.lane = "refactor".into();
    w.q.pairs.write_pair("queued", &app_item, app_text).unwrap();
    w.q.pairs.write_pair("queued", &ref_item, ref_text).unwrap();
    w.q.branch.save("queued app and refactor");

    let mut existing = existing_ids_in(&w.q.pairs, "app");
    existing.extend(existing_ids_in(&w.q.pairs, "refactor"));
    existing.extend(existing_ids_in(&w.q.pairs, "tools"));

    let mut card = Scorecard {
        tracked: vec![
            TrackedFix {
                key: "app:round".into(),
                item_id: "app-round-fix".into(),
                queued_day: "2026-12-17".into(),
                baseline: 50_000,
                allowed: 20_000,
                shipped_day: None,
                after: None,
                reopened: false,
            },
            TrackedFix {
                key: "app:frames".into(),
                item_id: "window-frame-fix".into(),
                queued_day: "2026-12-17".into(),
                baseline: 10,
                allowed: 0,
                shipped_day: None,
                after: None,
                reopened: false,
            },
        ],
        ..Scorecard::default()
    };
    card.drop_closed(&existing, &BTreeMap::new());
    assert_eq!(card.tracked.len(), 2);

    w.q.done("refactor", "window-frame-fix", crate::queueworld::LANDED)
        .unwrap();
    w.q.branch.save("done: Window frame fix (0baff55)");
    let shipped = shipped_ids_in(&w.q, "refactor");
    assert!(shipped.contains_key("window-frame-fix"));
    let sha = prw_dev::cmds::optimizer::shipped_sha_in(
        &w.q,
        &["app", "refactor", "tools"],
        "window-frame-fix",
    );
    assert_eq!(sha.as_deref(), Some(crate::queueworld::LANDED));
}

fn write_log_at(dir: &Path, name: &str, body: &str, ts: &str) {
    let path = dir.join(name);
    fs::write(&path, body).unwrap();
    let epoch = ts.parse::<jiff::Timestamp>().unwrap();
    let mtime = std::time::SystemTime::from(epoch);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
}

#[test]
fn read_test_log_for_day_ignores_stale_and_prefers_suite_over_cargo() {
    let base = std::env::temp_dir().join(format!("prw-opt-logs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    let tz = jiff::tz::TimeZone::UTC;

    write_log_at(
        &base,
        "cargo-old.log",
        "PASS [ 66.000s] (1/1) prw::stale\n",
        "2026-12-21T10:00:00Z",
    );
    assert_eq!(read_test_log_for_day_in(&base, "2026-12-23", &tz), "");

    write_log_at(
        &base,
        "cargo-day.log",
        "PASS [  4.000s] (1/1) prw::cargo_test\n",
        "2026-12-23T12:00:00Z",
    );
    assert_eq!(
        read_test_log_for_day_in(&base, "2026-12-23", &tz),
        "PASS [  4.000s] (1/1) prw::cargo_test\n"
    );

    write_log_at(
        &base,
        "suite-day-empty.log",
        "no passing lines here\n",
        "2026-12-23T14:00:00Z",
    );
    write_log_at(
        &base,
        "suite-day.log",
        "PASS [  2.000s] (1/1) prw::suite_test\n",
        "2026-12-23T11:00:00Z",
    );
    assert_eq!(
        read_test_log_for_day_in(&base, "2026-12-23", &tz),
        "PASS [  2.000s] (1/1) prw::suite_test\n"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn all_tests_of_parses_gh_timestamps_crlf_skips_setup_and_dedups_by_max() {
    let log = "\u{feff}2026-12-23T08:00:01.1234567Z   SETUP PASS [ 12.000s] (1/1) setup::build\r\n\
2026-12-23T08:00:02.1234567Z         PASS [  0.200s] (1/3) crate::fast_zero\r\n\
2026-12-23T08:00:03.1234567Z         PASS [  1.800s] (2/3) crate::dup_test\r\n\
2026-12-23T08:00:04.1234567Z         PASS [  5.300s] (3/3) crate::dup_test\r\n\
        PASS [  3.100s] (1/1) crate::plain_test\r\n";

    let all = Analyzer::all_tests_of(log);
    assert!(!all.contains_key("setup::build"));
    assert_eq!(all.get("crate::fast_zero"), Some(&0));
    assert_eq!(all.get("crate::dup_test"), Some(&5));
    assert_eq!(all.get("crate::plain_test"), Some(&3));

    let slow = Analyzer::slow_tests_of(log);
    assert_eq!(
        slow,
        vec![
            ("crate::dup_test".to_string(), 5),
            ("crate::plain_test".to_string(), 3),
        ]
    );
}

#[test]
fn fixed_slow_test_below_top_3_and_zero_s_verifies_while_empty_log_stays_unverified() {
    let log = [
        "PASS [ 15.000s] (1/5) crate::slow_a",
        "PASS [ 14.000s] (2/5) crate::slow_b",
        "PASS [ 13.000s] (3/5) crate::slow_c",
        "PASS [  2.000s] (4/5) crate::fixed_below_top3",
        "PASS [  0.100s] (5/5) crate::fixed_zero",
    ]
    .join("\n");

    let analysis = Analyzer::analyze(&[], "2026-12-23", &Budgets::default(), None, "", &log);
    assert_eq!(analysis.metrics.slow_tests_s.len(), 3);
    assert_eq!(
        analysis.observed.get("slow:crate::fixed_below_top3"),
        Some(&2)
    );
    assert_eq!(analysis.observed.get("slow:crate::fixed_zero"), Some(&0));

    let mut card = Scorecard {
        tracked: vec![
            TrackedFix {
                key: "slow:crate::fixed_below_top3".into(),
                item_id: "fix-below-top3".into(),
                queued_day: "2026-12-20".into(),
                baseline: 20,
                allowed: 10,
                shipped_day: Some("2026-12-22".into()),
                after: None,
                reopened: false,
            },
            TrackedFix {
                key: "slow:crate::fixed_zero".into(),
                item_id: "fix-zero".into(),
                queued_day: "2026-12-20".into(),
                baseline: 20,
                allowed: 10,
                shipped_day: Some("2026-12-22".into()),
                after: None,
                reopened: false,
            },
        ],
        ..Scorecard::default()
    };

    let shipped = BTreeMap::new();
    let empty = Analyzer::analyze(&[], "2026-12-23", &Budgets::default(), None, "", "");
    let empty_verified =
        card.verify_shipped("2026-12-24", &empty.metrics, &empty.observed, &shipped);
    assert_eq!(empty_verified.len(), 0);
    assert!(card.tracked.iter().all(|t| t.after.is_none()));

    let verified = card.verify_shipped(
        "2026-12-24",
        &analysis.metrics,
        &analysis.observed,
        &shipped,
    );
    assert_eq!(verified.len(), 2);
    assert!(verified.iter().all(|v| !v.still_over));
    assert_eq!(card.tracked[0].after, Some(2));
    assert_eq!(card.tracked[1].after, Some(0));
}
