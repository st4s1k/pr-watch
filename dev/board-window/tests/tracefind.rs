use prw_core::trace::Line;
use prw_dev::cmds::refactorfind::{Kind, Measure};
use prw_dev::cmds::tracefind::{
    existing_ids_in, measures, open_trace_keys_in, pass, read_seen, tools_item, trace_key,
    trace_topic, write_seen, SeenEntry, ToolsPassWorld,
};
use prw_dev::queue::pairs::Pairs;
use prw_dev::reader::items::{Item, Kind as ItemKind, Size};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const DAY: &str = "2026-12-08";
const NOW: i64 = 1_796_700_000;
const DAY_SECS: i64 = 86_400;

#[derive(Default)]
struct Fake {
    existing: Vec<String>,
    open_keys: Vec<String>,
    seen: BTreeMap<String, SeenEntry>,
    saved_seen: Option<BTreeMap<String, SeenEntry>>,
    now: i64,
    paused: bool,
    added: Vec<String>,
    digs: Vec<(String, String, String)>,
    said: Vec<String>,
}

impl Fake {
    fn at_now() -> Self {
        Self {
            now: NOW,
            ..Self::default()
        }
    }
}

impl ToolsPassWorld for Fake {
    fn existing_ids(&mut self) -> Vec<String> {
        self.existing.clone()
    }
    fn open_trace_keys(&mut self) -> Vec<String> {
        self.open_keys.clone()
    }
    fn seen(&mut self) -> BTreeMap<String, SeenEntry> {
        self.seen.clone()
    }
    fn save_seen(&mut self, seen: &BTreeMap<String, SeenEntry>) {
        self.saved_seen = Some(seen.clone());
    }
    fn now(&mut self) -> i64 {
        self.now
    }
    fn paused(&mut self) -> bool {
        self.paused
    }
    fn add(&mut self, text: &str) -> (bool, String) {
        self.added.push(text.to_string());
        (true, "added".into())
    }
    fn open_dig(&mut self, topic: &str, text: &str, brief: &str) -> (bool, String) {
        self.digs
            .push((topic.to_string(), text.to_string(), brief.to_string()));
        (true, format!("opened topic {topic} and queued dig"))
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
}

fn run_fixture(mut w: Fake) -> Fake {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/trace-day.jsonl");
    pass(&mut w, &fs::read_to_string(path).unwrap(), DAY);
    w
}

fn titles(w: &Fake) -> Vec<&str> {
    w.added
        .iter()
        .filter_map(|text| text.split("**").nth(1))
        .collect()
}

fn breach_trace() -> String {
    [
        r#"2026-12-08T08:00:00Z {"name":"ship","ms":6000000,"id":"1.1","lane":"bugs","result":"shipped"}"#,
        r#"2026-12-08T08:00:01Z {"name":"cargo","ms":4800000,"id":"1.2","parent":"1.1","lane":"bugs","result":"pass"}"#,
        r#"2026-12-08T08:00:02Z {"name":"wait","ms":3000000,"id":"1.3","parent":"1.2","for":"lock","lane":"bugs"}"#,
        r#"2026-12-08T09:00:00Z {"name":"wait","ms":7200000,"id":"1.4","for":"gate","result":"gate open"}"#,
        r#"2026-12-08T10:00:00Z {"name":"reply","ms":40,"id":"1.5","tokens":2500000,"usd":1.20}"#,
        r#"2026-12-08T10:10:00Z {"name":"cargo","ms":60000,"id":"1.6","lane":"tools","item":"Dev tabs","result":"fail"}"#,
        r#"2026-12-08T10:15:00Z {"name":"cargo","ms":60000,"id":"1.7","lane":"tools","item":"Dev tabs","result":"fail"}"#,
        r#"2026-12-08T10:20:00Z {"name":"hook","ms":10,"id":"1.8","hook":"guard","verdict":"deny","rule":"stash"}"#,
        r#"2026-12-08T10:21:00Z {"name":"hook","ms":10,"id":"1.9","hook":"guard","verdict":"deny","rule":"stash"}"#,
        r#"2026-12-08T10:22:00Z {"name":"hook","ms":10,"id":"1.10","hook":"guard","verdict":"deny","rule":"stash"}"#,
        r#"2026-12-08T10:23:00Z {"name":"hook","ms":10,"id":"1.11","hook":"guard","verdict":"deny","rule":"stash"}"#,
        r#"2026-12-08T10:24:00Z {"name":"hook","ms":10,"id":"1.12","hook":"guard","verdict":"deny","rule":"stash"}"#,
    ]
    .join("\n")
}

#[test]
fn nested_spans_measure_self_time_against_budgets() {
    let lines: Vec<Line> = breach_trace().lines().filter_map(Line::parse).collect();
    let found = measures(&lines);
    assert!(found.contains(&Measure {
        kind: Kind::Step,
        what: "wait:lock".into(),
        number: 50,
    }));
    assert!(!found
        .iter()
        .any(|m| m.kind == Kind::Step && m.what == "ship"));
    assert!(!found
        .iter()
        .any(|m| m.kind == Kind::Step && m.what == "cargo"));
    assert!(!found.iter().any(|m| m.what == "wait:gate"));
    assert!(found.contains(&Measure {
        kind: Kind::Tokens,
        what: "reply".into(),
        number: 2500,
    }));
}

#[test]
fn step_and_tokens_open_waiting_topics_while_fails_and_refusals_queue_items() {
    let mut w = Fake::at_now();
    pass(&mut w, &breach_trace(), DAY);
    assert_eq!(w.digs.len(), 2);
    assert_eq!(w.digs[0].0, "trace-step-wait-lock");
    assert!(w.digs[0].1.contains("State: waiting. Opened: 2026-12-08"));
    assert!(w.digs[0].1.contains("Trace: step:wait:lock"));
    assert_eq!(w.digs[1].0, "trace-tokens-reply");
    assert!(w.digs[1].1.contains("State: waiting. Opened: 2026-12-08"));
    assert!(w.digs[1].1.contains("Trace: tokens:reply"));
    assert_eq!(
        titles(&w),
        ["Find why cargo of Dev tabs fails again and again"]
    );
    assert!(w.added[0].contains("*(S · bug)*"));
    assert_eq!(w.said.len(), 3);
}

#[test]
fn day_fixture_within_budgets_queues_only_fails_and_refusals() {
    let w = run_fixture(Fake::at_now());
    assert_eq!(w.digs.len(), 0);
    assert_eq!(
        titles(&w),
        [
            "Find why cargo of Dev tabs show counts fails again and again",
            "Check why guard stash refuses so often",
        ]
    );
    for text in &w.added {
        assert!(text.contains("*(S · bug)*"), "{text}");
        assert!(text.contains("\nFollows: DECISIONS \""), "{text}");
    }
}

#[test]
fn a_find_with_no_number_gives_no_item() {
    let nothing = Measure {
        kind: Kind::Fails,
        what: "cargo".into(),
        number: 0,
    };
    assert_eq!(tools_item(&nothing, DAY), None);
    let step = Measure {
        kind: Kind::Step,
        what: "wait:lock".into(),
        number: 50,
    };
    assert_eq!(tools_item(&step, DAY), None);
    assert!(trace_topic(&step, DAY).is_some());
    let mut w = Fake::at_now();
    pass(&mut w, "", DAY);
    assert_eq!(w.added, Vec::<String>::new());
    assert_eq!(w.digs.len(), 0);
    assert_eq!(
        w.said,
        ["finder: the trace of 2026-12-08 shows nothing new to queue"]
    );
}

#[test]
fn dedup_skips_existing_ids_open_topics_and_cooldown_until_worse_by_25_percent() {
    let fail = Measure {
        kind: Kind::Fails,
        what: "cargo of Dev tabs".into(),
        number: 2,
    };
    let (fail_id, ..) = tools_item(&fail, DAY).unwrap();
    let tokens_key = trace_key(&Measure {
        kind: Kind::Tokens,
        what: "reply".into(),
        number: 2500,
    });
    let mut seen = BTreeMap::new();
    seen.insert(
        tokens_key.clone(),
        SeenEntry {
            at: NOW - 2 * DAY_SECS,
            number: 2000,
        },
    );
    let mut w = Fake {
        existing: vec![fail_id],
        open_keys: vec!["step:wait:lock".into()],
        seen,
        now: NOW,
        ..Fake::default()
    };
    pass(&mut w, &breach_trace(), DAY);
    assert_eq!(w.digs.len(), 0);
    assert_eq!(titles(&w), ["Check why guard stash refuses so often"]);

    let mut worse_seen = BTreeMap::new();
    worse_seen.insert(
        tokens_key,
        SeenEntry {
            at: NOW - 2 * DAY_SECS,
            number: 1999,
        },
    );
    let mut w2 = Fake {
        open_keys: vec!["step:wait:lock".into()],
        seen: worse_seen,
        now: NOW,
        ..Fake::default()
    };
    pass(&mut w2, &breach_trace(), DAY);
    assert_eq!(w2.digs.len(), 1);
    assert_eq!(w2.digs[0].0, "trace-tokens-reply");
    assert_eq!(
        w2.saved_seen
            .as_ref()
            .and_then(|s| s.get("tokens:reply"))
            .map(|e| e.number),
        Some(2500)
    );
}

#[test]
fn a_paused_finder_adds_nothing() {
    let w = run_fixture(Fake {
        paused: true,
        ..Fake::at_now()
    });
    assert_eq!(w.added, Vec::<String>::new());
    assert_eq!(w.digs.len(), 0);
    assert_eq!(w.said, ["finder: paused, no tools items from the trace"]);
}

fn sample_item(id: &str) -> Item {
    Item {
        id: id.into(),
        title: format!("Title for {id}"),
        size: Size::S,
        kind: ItemKind::Bug,
        lane: "tools".into(),
        queued: Some("2026-12-08 00:00".into()),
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
        legacy_content: vec![],
    }
}

#[test]
fn real_dedup_reads_all_folders_open_topics_and_seen_file() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("tracefind-dedup-{}", std::process::id()));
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
        .write_pair("done", &sample_item("done-recent"), "body\n")
        .unwrap();

    let ids = existing_ids_in(&pairs, "tools");
    assert!(ids.contains(&"queued-one".to_string()));
    assert!(ids.contains(&"parked-one".to_string()));
    assert!(ids.contains(&"later-one".to_string()));
    assert!(ids.contains(&"done-recent".to_string()));

    let tools = base.join("dev");
    let topics_dir = tools.join("topics");
    fs::create_dir_all(&topics_dir).unwrap();
    fs::write(
        topics_dir.join("ship-lock-waits.md"),
        "# ship-lock-waits\n\nSummary.\nState: waiting. Opened: 2026-12-10\nTrace: step:wait:lock\n",
    )
    .unwrap();
    fs::write(
        topics_dir.join("closed-one.md"),
        "# closed-one\n\nSummary.\nState: closed. Opened: 2026-12-01\nTrace: step:cargo\n",
    )
    .unwrap();
    let keys = open_trace_keys_in(&tools);
    assert_eq!(keys, vec!["step:wait:lock".to_string()]);

    let seen_path = base.join("state/trace-seen.json");
    fs::create_dir_all(seen_path.parent().unwrap()).unwrap();
    let mut map = BTreeMap::new();
    map.insert(
        "tokens:reply".into(),
        SeenEntry {
            at: NOW,
            number: 2500,
        },
    );
    write_seen(&seen_path, &map);
    assert_eq!(read_seen(&seen_path), map);
    let _ = fs::remove_dir_all(&base);
}
