use crate::common;
use common::{at, built, Tools};
use jiff::Timestamp;
use prw_dev::reader::buildcosts::{self, Built};
use prw_dev::reader::estimate::Estimate;
use prw_dev::reader::Kept;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn now() -> Timestamp {
    at("2026-10-30 12:00")
}

fn reply(id: &str, out: u64) -> Value {
    json!({"type": "assistant", "timestamp": "2026-10-30T10:10:00.000Z", "requestId": format!("req-{id}"),
        "message": {"id": id, "model": "claude-opus-5-5", "usage": {"input_tokens": 0, "output_tokens": out}}})
}

struct Answers<'a> {
    t: &'a Tools,
    claude: PathBuf,
}

impl Answers<'_> {
    fn log(&self, sid: &str, out: u64) {
        let dir = self.claude.join("projects/-x");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(format!("{sid}.jsonl")),
            format!("{}\n", reply(sid, out)),
        )
        .unwrap();
    }

    fn build(&self, name: &str, sid: &str, how: &str, done: &str) {
        self.t
            .file(&format!("sessions/{name}"), "READY abc1234 Title of a\n");
        self.t
            .file(&format!("sessions/{name}.sid"), &format!("{sid}\n"));
        self.t.file(&format!("sessions/{name}.how"), how);
        let file = fs::File::options()
            .write(true)
            .open(self.t.path().join("sessions").join(name))
            .unwrap();
        file.set_modified(at(done).into()).unwrap();
    }
}

#[test]
fn a_finished_build_is_read_once_and_kept() {
    let t = Tools::new("builds");
    let claude = t.path().parent().unwrap().join("claude");
    let w = Answers {
        t: &t,
        claude: claude.clone(),
    };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.item("done/bugs", "a", json!({"kind": "bug"}));
    w.log("sid-b", 1_000_000);
    w.log("sid-p", 200_000);
    t.file("sessions/20261030-095000-plan.txt.sid", "sid-p\n");
    w.build(
        "20261030-100000-build.txt",
        "sid-b",
        "claude\nbugs\n3\n20261030-095000-plan.txt\n",
        "2026-10-30 10:26",
    );
    let one = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    let ready = |b: Built| Built {
        lane: "bugs".into(),
        ready: "abc1234 Title of a".into(),
        sid: "sid-b".into(),
        ..b
    };
    assert_eq!(one, [ready(built(6.0, "S", "bug", Some(26.0)))], "own and plan sessions, the item's size and kind, the minutes to its READY, its lane and result");
    let kept = fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap();
    assert!(kept.contains("20261030-100000-build.txt"), "{kept}");
    fs::remove_dir_all(claude.join("projects")).unwrap();
    assert_eq!(
        buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()),
        one
    );
    for (i, name) in ["20261030-110000", "20261030-111000", "20261030-112000"]
        .iter()
        .enumerate()
    {
        w.log(&format!("sid-{i}"), 200_000);
        w.build(
            &format!("{name}-build.txt"),
            &format!("sid-{i}"),
            "claude\nbugs\n",
            "2026-10-30 11:40",
        );
    }
    assert_eq!(
        buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()).len(),
        3,
        "two new ones with the old one"
    );
    assert_eq!(
        buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()).len(),
        4,
        "the last one the next pass"
    );
    t.file("sessions/20261030-120000-build.txt", "FAILED nothing\n");
    t.file("sessions/20261030-120000-build.txt.sid", "sid-f\n");
    t.file("sessions/20261030-120100-build.txt", "working\n");
    t.file("sessions/20261030-120100-build.txt.sid", "sid-w\n");
    let all = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    assert!(all.iter().all(|b| b.units > 0.0));
    let kept = fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap();
    assert!(
        kept.contains("20261030-120000-build.txt") && !kept.contains("20261030-120100-build.txt"),
        "{kept}"
    );
}

#[test]
fn a_log_not_read_whole_is_no_build_to_go_by() {
    let t = Tools::new("unfinished");
    let claude = t.path().parent().unwrap().join("claude");
    let w = Answers {
        t: &t,
        claude: claude.clone(),
    };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.item("done/bugs", "a", json!({"kind": "bug"}));
    let dir = claude.join("projects/-x");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("sid-u.jsonl"),
        reply("sid-u", 1_000_000).to_string(),
    )
    .unwrap();
    w.build(
        "20261030-100000-build.txt",
        "sid-u",
        "claude\nbugs\n",
        "2026-10-30 10:26",
    );
    assert!(
        buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()).is_empty(),
        "a low figure is not its cost"
    );
    let kept = fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap();
    assert!(
        kept.contains("20261030-100000-build.txt") && kept.contains("\"units\":null"),
        "{kept}"
    );
}

#[test]
fn an_old_entry_reads_without_model_and_a_new_one_keeps_it() {
    let t = Tools::new("buildmodel");
    let claude = t.path().parent().unwrap().join("claude");
    let w = Answers {
        t: &t,
        claude: claude.clone(),
    };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.file("sessions/20261030-090000-build.txt.sid", "sid-old\n");
    t.file(
        "state/.board-build-costs.json",
        r#"{"20261030-090000-build.txt": {"units": 1.0, "minutes": 3.0, "ready": "r", "sid": "sid-old"}}"#,
    );
    w.log("sid-new", 1_000_000);
    w.build(
        "20261030-100000-build.txt",
        "sid-new",
        "build · opus · high · workflows off\nbugs\n",
        "2026-10-30 10:26",
    );
    let all = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    let said: Vec<(&str, &str)> = all
        .iter()
        .map(|b| (b.model.as_str(), b.effort.as_str()))
        .collect();
    assert_eq!(said, [("", ""), ("opus", "high")]);
    let kept: Value = serde_json::from_str(
        &fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap(),
    )
    .unwrap();
    let new = &kept["20261030-100000-build.txt"];
    assert_eq!(
        (&new["model"], &new["effort"]),
        (&json!("opus"), &json!("high"))
    );
}

#[test]
fn cost_entries_record_their_source_from_ready_line_and_source_file() {
    let t = Tools::new("costsource");
    let claude = t.path().parent().unwrap().join("claude");
    let brain = t.path().parent().unwrap().join("brain");
    std::env::set_var("PRW_AGY_BRAIN", &brain);
    let w = Answers {
        t: &t,
        claude: claude.clone(),
    };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.item("done/bugs", "a", json!({"kind": "bug"}));
    let agy_log = brain.join("conv-agy/.system_generated/logs");
    fs::create_dir_all(&agy_log).unwrap();
    fs::write(
        agy_log.join("transcript_full.jsonl"),
        format!(
            "{}\n{}\n",
            json!({
                "step_index": 1,
                "type": "PLANNER_RESPONSE",
                "created_at": "2026-12-05T10:00:00Z",
                "model": "gemini-4-neon",
                "input_tokens": 400_000,
                "cache_read_tokens": 500_000,
                "output_tokens": 100_000
            }),
            json!({
                "step_index": 2,
                "type": "PLANNER_RESPONSE",
                "created_at": "2026-12-05T10:01:00Z",
                "model": "gemini-4-neon",
                "input_tokens": 200_000,
                "cache_read_tokens": 0,
                "output_tokens": 50_000
            })
        ),
    )
    .unwrap();
    w.build(
        "20261205-100000-build.txt",
        "conv-agy",
        "build · gemini-4-neon · high · workflows off\nbugs\n",
        "2026-12-05 10:15",
    );
    t.file(
        "sessions/20261205-100000-build.txt.source",
        r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"high","out_till":0}"#,
    );
    w.log("sid-api", 100_000);
    w.build(
        "20261205-110000-build.txt",
        "sid-api",
        "build · opus · high · workflows off\nbugs\n",
        "2026-12-05 11:10",
    );
    t.file(
        "sessions/20261205-110000-build.txt.source",
        r#"{"source":"claude","step":"api","model":"opus","effort":"high","out_till":0}"#,
    );
    t.file("sessions/20261205-110000-build.txt.usd", "0.42\n");
    w.log("sid-sub", 100_000);
    w.build(
        "20261205-120000-build.txt",
        "sid-sub",
        "build · sonnet · high · workflows off\nbugs\n",
        "2026-12-05 12:10",
    );
    t.file(
        "sessions/20261205-120000-build.txt.source",
        r#"{"source":"claude","step":"subscription","model":"sonnet","effort":"high","out_till":0}"#,
    );
    t.file(
        "sessions/20261205-130000-build.txt",
        "READY abc1234 Title · Antigravity 200.0k tokens\n",
    );
    t.file("sessions/20261205-130000-build.txt.sid", "conv-ready\n");
    t.file("sessions/20261205-130000-build.txt.how", "build\nbugs\n");
    t.file("sessions/20261205-130000-build.txt.tokens", "200000\n");

    let at_now = at("2026-12-05 14:00");
    let _ = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, at_now);
    let all = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, at_now);
    assert_eq!(all.len(), 4);
    let by_sid = |s: &str| all.iter().find(|b| b.sid == s).unwrap();
    let agy = by_sid("conv-agy");
    assert_eq!(
        agy.source,
        prw_dev::reader::sources::Step::Agy(
            prw_dev::reader::sources::Pool::Gemini,
            prw_dev::reader::sources::Way::Subscription
        )
    );
    assert!((agy.units - 0.75).abs() < 1e-9, "units={}", agy.units);
    assert_eq!(agy.model, "gemini-4-neon");
    let api = by_sid("sid-api");
    assert_eq!(api.source, prw_dev::reader::sources::Step::Api);
    assert_eq!(api.usd, Some(0.42));
    let sub = by_sid("sid-sub");
    assert_eq!(sub.source, prw_dev::reader::sources::Step::Subscription);
    let from_ready = by_sid("conv-ready");
    assert_eq!(
        from_ready.source,
        prw_dev::reader::sources::Step::Agy(
            prw_dev::reader::sources::Pool::Gemini,
            prw_dev::reader::sources::Way::Subscription
        )
    );
    assert!((from_ready.units - 0.2).abs() < 1e-9);
    let kept: Value = serde_json::from_str(
        &fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        kept["20261205-100000-build.txt"]["source"],
        json!("antigravity-gemini-subscription")
    );
    assert_eq!(kept["20261205-110000-build.txt"]["source"], json!("api"));
    assert_eq!(
        kept["20261205-120000-build.txt"]["source"],
        json!("subscription")
    );
    assert_eq!(
        kept["20261205-130000-build.txt"]["source"],
        json!("antigravity-gemini-subscription")
    );
}

#[test]
fn old_entries_before_cutoff_infer_claude_subscription_or_api_without_rewriting() {
    let t = Tools::new("oldcutoff");
    let claude = t.path().parent().unwrap().join("claude");
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.file("sessions/20261204-100000-build.txt.sid", "sid-sub\n");
    t.file("sessions/20261204-120000-build.txt.sid", "sid-api\n");
    t.file(
        "sessions/20261204-120000-build.txt.source",
        r#"{"source":"claude","step":"api","model":"opus","effort":"high","out_till":0}"#,
    );
    let raw = r#"{"20261204-100000-build.txt":{"units":1.5,"minutes":5.0,"ready":"abc one","sid":"sid-sub","model":"sonnet","effort":"high"},"20261204-120000-build.txt":{"units":2.5,"minutes":6.0,"ready":"def two","sid":"sid-api","model":"opus","effort":"high"}}"#;
    let costs_path = t.path().join("state/.board-build-costs.json");
    fs::write(&costs_path, raw).unwrap();
    let all = buildcosts::read_at(
        &mut Kept::default(),
        t.path(),
        &claude,
        at("2026-12-05 12:00"),
    );
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].source, prw_dev::reader::sources::Step::Subscription);
    assert_eq!(all[1].source, prw_dev::reader::sources::Step::Api);
    assert_eq!(fs::read_to_string(&costs_path).unwrap(), raw);
}

#[test]
fn expected_ignores_builds_from_other_sources() {
    use prw_dev::reader::sources::{Pool, Step, Way};
    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let all = [Built {
        source: Step::Subscription,
        model: "gemini-4-neon".into(),
        effort: "high".into(),
        ..built(4.0, "S", "bug", None)
    }];
    assert_eq!(
        Estimate::expected(&all, agy_gemini, "S", "bug", ("gemini-4-neon", "high")),
        None
    );
    assert_eq!(
        Estimate::expected(&all, Step::Api, "S", "bug", ("gemini-4-neon", "high")),
        None
    );
    assert_eq!(
        Estimate::expected(
            &all,
            Step::Subscription,
            "S",
            "bug",
            ("gemini-4-neon", "high")
        ),
        Some(4.0)
    );
}

#[test]
fn expected_scales_by_list_price_within_one_source() {
    use prw_dev::reader::sources::{Pool, Step, Way};
    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let all = [
        Built {
            source: agy_gemini,
            model: "gemini-4-neon".into(),
            effort: "high".into(),
            ..built(2.0, "S", "bug", None)
        },
        Built {
            source: Step::Subscription,
            model: "sonnet".into(),
            effort: "high".into(),
            ..built(3.0, "S", "bug", None)
        },
    ];
    assert_eq!(
        Estimate::expected(&all, agy_gemini, "S", "bug", ("gemini-4-argon", "high")),
        Some(4.0)
    );
    assert_eq!(
        Estimate::expected(&all, Step::Subscription, "S", "bug", ("opus", "high")),
        Some(6.0)
    );
}

#[test]
fn source_with_no_builds_returns_none_and_row_says_no_estimate_yet() {
    use prw_dev::reader::itemcosts::{self, Costs, ItemCost};
    use prw_dev::reader::sources::{Pool, Step, Way};
    let agy_claude = Step::Agy(Pool::Claude, Way::Subscription);
    let built_sub = [built(2.0, "S", "bug", None)];
    let mut rec = Costs::new();
    rec.insert(
        "done-sub".into(),
        ItemCost {
            source: Step::Subscription.word().into(),
            size: "S".into(),
            kind: "bug".into(),
            shipped: "2026-12-05T10:00:00Z".into(),
            real_units: Some(3.0),
            ..ItemCost::default()
        },
    );
    assert_eq!(
        Estimate::expected(&built_sub, agy_claude, "S", "bug", ("", "")),
        None
    );
    assert_eq!(
        itemcosts::estimate(&rec, &built_sub, agy_claude, "S", "bug", ("", "")),
        None
    );
}

#[test]
fn build_costs_cache_keeps_unknown_fields() {
    let t = Tools::new("keepunknown");
    let claude = t.path().parent().unwrap().join("claude");
    let w = Answers {
        t: &t,
        claude: claude.clone(),
    };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.file("sessions/20261030-090000-build.txt.sid", "sid-old\n");
    t.file(
        "state/.board-build-costs.json",
        r#"{"20261030-090000-build.txt": {"units": 1.0, "minutes": 3.0, "ready": "r", "sid": "sid-old", "future_field": "kept"}}"#,
    );
    w.log("sid-new", 1_000_000);
    w.build(
        "20261030-100000-build.txt",
        "sid-new",
        "build · opus · high · workflows off\nbugs\n",
        "2026-10-30 10:26",
    );
    let _ = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    let kept: Value = serde_json::from_str(
        &fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        kept["20261030-090000-build.txt"]["future_field"],
        json!("kept")
    );
}

#[test]
fn agy_estimate_ignores_cache_read_inflation() {
    use prw_dev::reader::itemcosts::{self, Costs};
    use prw_dev::reader::sources::{Pool, Step, Way};

    let t = Tools::new("agy-cache-read");
    let claude = t.path().parent().unwrap().join("claude");
    let brain = t.path().parent().unwrap().join("brain");
    std::env::set_var("PRW_AGY_BRAIN", &brain);
    let w = Answers {
        t: &t,
        claude: claude.clone(),
    };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.item("done/bugs", "a", json!({"kind": "bug", "size": "M"}));
    let agy_log = brain.join("conv-cached/.system_generated/logs");
    fs::create_dir_all(&agy_log).unwrap();
    fs::write(
        agy_log.join("transcript_full.jsonl"),
        format!(
            "{}\n",
            json!({
                "step_index": 1,
                "type": "PLANNER_RESPONSE",
                "created_at": "2026-12-06T10:00:00Z",
                "model": "gemini-4-neon",
                "input_tokens": 500_000,
                "cache_read_tokens": 10_000_000,
                "output_tokens": 100_000
            })
        ),
    )
    .unwrap();
    w.build(
        "20261206-100000-build.txt",
        "conv-cached",
        "build · gemini-4-neon · high · workflows off\nbugs\n",
        "2026-12-06 10:15",
    );
    t.file(
        "sessions/20261206-100000-build.txt.source",
        r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"high","out_till":0}"#,
    );

    let all = buildcosts::read_at(
        &mut Kept::default(),
        t.path(),
        &claude,
        at("2026-12-06 12:00"),
    );
    assert_eq!(all.len(), 1);
    assert!((all[0].units - 0.6).abs() < 1e-9, "units={}", all[0].units);

    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let est = itemcosts::estimate(
        &Costs::new(),
        &all,
        agy_gemini,
        "M",
        "bug",
        ("gemini-4-neon", "high"),
    );
    assert_eq!(est, Some(0.6));
}

#[test]
fn agy_upgrade_keeps_named_helper_session_units() {
    use prw_dev::reader::quota::{self, Limit, QuotaReading, Span};

    let t = Tools::new("agy-upgrade-named");
    let claude = t.path().parent().unwrap().join("claude");
    let w = Answers {
        t: &t,
        claude: claude.clone(),
    };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.item("done/bugs", "a", json!({"kind": "bug", "size": "M"}));
    w.build(
        "20261206-100000-build.txt",
        "conv-main",
        "build · gemini-4-neon · high · workflows off\nbugs\n3\n20261206-095500-plan.txt\n",
        "2026-12-06 10:15",
    );
    t.file(
        "sessions/20261206-100000-build.txt.source",
        r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"high","out_till":0}"#,
    );
    t.file("sessions/20261206-100000-build.txt.tokens", "500000\n");
    t.file("sessions/20261206-095500-plan.txt.sid", "conv-plan\n");
    t.file(
        "sessions/20261206-095500-plan.txt.source",
        r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"high","out_till":0}"#,
    );
    t.file("sessions/20261206-095500-plan.txt.tokens", "250000\n");
    t.file(
        "state/.board-build-costs.json",
        &serde_json::to_string(&json!({
            "20261206-100000-build.txt": {
                "units": 5.0,
                "size": "M",
                "kind": "bug",
                "minutes": 15.0,
                "lane": "bugs",
                "ready": "abc1234 Title of a",
                "sid": "conv-main",
                "model": "gemini-4-neon",
                "effort": "high",
                "source": "antigravity-gemini-subscription"
            }
        }))
        .unwrap(),
    );
    let reads = vec![
        QuotaReading {
            at: at("2026-12-06 09:50").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(80.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
        QuotaReading {
            at: at("2026-12-06 10:20").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(76.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
    ];
    t.file(
        &format!("state/{}", quota::HISTORY_FILE),
        &serde_json::to_string(&reads).unwrap(),
    );

    let all = buildcosts::read_at(
        &mut Kept::default(),
        t.path(),
        &claude,
        at("2026-12-06 12:00"),
    );
    assert_eq!(all.len(), 1);
    assert!(
        (all[0].units - 0.75).abs() < 1e-9,
        "expected build + plan units (0.75), got {}",
        all[0].units
    );
    let kept: Value = serde_json::from_str(
        &fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap(),
    )
    .unwrap();
    let entry = &kept["20261206-100000-build.txt"];
    assert_eq!(entry["quota_version"], json!(2));
    assert!((entry["units"].as_f64().unwrap() - 0.75).abs() < 1e-9);
}
