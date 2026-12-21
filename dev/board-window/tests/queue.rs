use crate::common;
use common::saved;
use common::{at, built, first, right_click, running, settle, tall, Tools, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use prw_dev::reader::buildcosts::{expected, minutes_of, price, ratio, Built};
use prw_dev::reader::building::{Building, Session};
use prw_dev::reader::items::{Kind, Listed, Priority, Size};
use prw_dev::reader::queue::{self, Prices, QueueRow};
use prw_dev::reader::runner::{Runner, State};
use prw_dev::reader::sessions::Cost;
use prw_dev::reader::settings::{BySizes, LaneSet};
use prw_dev::reader::{tools, Kept, Moment};
use prw_dev::session::masters::Masters;
use prw_dev::Error;
use prw_dev::{Board, Recorder};
use serde_json::json;
use std::fs;
use std::path::PathBuf;

fn now() -> Timestamp {
    at("2026-10-30 12:00")
}

fn hours_ago(hours: i64) -> String {
    (now() - SignedDuration::from_hours(hours))
        .to_zoned(TimeZone::system())
        .strftime("%Y-%m-%d %H:%M")
        .to_string()
}

static NONE: prw_dev::reader::itemcosts::Costs = std::collections::BTreeMap::new();

fn no_prices() -> Prices<'static> {
    Prices {
        built: &[],
        items: &NONE,
        usual: &[],
        unit: None,
        tools_ran: None,
        tools_spent: None,
        settings: None,
        log: &[],
    }
}

fn lane(
    t: &Tools,
    key: &str,
    runners: &[(&'static str, Result<Runner, Error>)],
    prices: &Prices,
) -> Listed<QueueRow> {
    let all = queue::read(
        &mut Kept::default(),
        t.path(),
        runners,
        &Ok(None),
        prices,
        now(),
    );
    all.into_iter().find(|(k, _)| *k == key).unwrap().1
}

fn ids(l: &Listed<QueueRow>) -> Vec<&str> {
    l.rows.iter().map(|r| r.id.as_str()).collect()
}

fn builds(item: &str, ran: u64, spent: f64) -> Runner {
    let b = Building {
        item: item.into(),
        minutes: 3,
        seconds: 190,
        ran,
        stage: Session::Build,
        label: "build".into(),
        pid: "1".into(),
        cost: Ok(Cost::Units(spent)),
        note: String::new(),
    };
    Runner {
        running: true,
        state: State::Building,
        paused: None,
        stopped: None,
        bugs_wait: 0,
        building: Some(b),
        ship: None,
        mac_held: String::new(),
        wait_for: String::new(),
        release_suite: false,
    }
}

#[test]
fn a_high_item_first_then_a_four_day_old_one() {
    let t = Tools::new("highfirst");
    t.item("app", "a", json!({"queued": hours_ago(1)}));
    t.item("app", "b", json!({"queued": hours_ago(2)}));
    t.item("app", "c", json!({"queued": hours_ago(96)}));
    t.item("app", "d", json!({"queued": hours_ago(80)}));
    t.item("app", "e", json!({"queued": hours_ago(3), "size": "M"}));
    t.priority("app", "b", "high");
    let rows = lane(&t, "queue", &[], &no_prices());
    assert!(rows.bad.is_empty(), "{:?}", rows.bad);
    assert_eq!(
        ids(&rows),
        ["b", "c", "d", "a", "e"],
        "high, then over 3 days old (the oldest first), then the turns"
    );
    assert_eq!(
        rows.rows.iter().map(|r| r.n).collect::<Vec<_>>(),
        [3, 1, 2, 4, 5],
        "the place numbers stay the ones the runner's order gives"
    );
    assert_eq!(
        rows.rows[0].title, "Title of b",
        "its closing full stop off"
    );
}

#[test]
fn an_old_pin_in_an_item_file_changes_no_order() {
    let t = Tools::new("oldpin");
    t.item("app", "a", json!({"queued": hours_ago(2)}));
    t.item("app", "b", json!({"queued": hours_ago(1), "pinned": true}));
    let rows = lane(&t, "queue", &[], &no_prices());
    assert!(rows.bad.is_empty(), "{:?}", rows.bad);
    assert_eq!(ids(&rows), ["a", "b"], "read, and not first");
}

#[test]
fn a_parity_item_sorts_after_a_bug_and_before_a_behaviour_of_the_same_size() {
    let t = Tools::new("parity");
    t.item(
        "app",
        "w",
        json!({"kind": "behaviour", "queued": hours_ago(1)}),
    );
    t.item(
        "app",
        "y",
        json!({"kind": "parity", "queued": hours_ago(1)}),
    );
    t.item("app", "x", json!({"kind": "bug", "queued": hours_ago(1)}));
    let rows = lane(&t, "queue", &[], &no_prices());
    assert_eq!(ids(&rows), ["x", "y", "w"]);
}

#[test]
fn an_s_docs_item_goes_right_after_the_high_ones() {
    let t = Tools::new("smalldocs");
    t.item("app", "a", json!({"queued": hours_ago(1)}));
    t.item(
        "app",
        "m",
        json!({"queued": hours_ago(2), "size": "M", "kind": "docs"}),
    );
    t.item("app", "p", json!({"queued": hours_ago(3)}));
    t.item("app", "d", json!({"queued": hours_ago(4), "kind": "docs"}));
    t.priority("app", "p", "high");
    let rows = lane(&t, "queue", &[], &no_prices());
    assert_eq!(
        ids(&rows),
        ["p", "d", "a", "m"],
        "high, the S docs item, then the turns; an M docs item keeps its turn"
    );
}

#[test]
fn sizes_take_turns_from_the_saved_turn() {
    let t = Tools::new("turns");
    for (id, size) in [
        ("s1", "S"),
        ("s2", "S"),
        ("s3", "S"),
        ("s4", "S"),
        ("s5", "S"),
        ("m1", "M"),
        ("m2", "M"),
        ("m3", "M"),
        ("l1", "L"),
    ] {
        t.item("app", id, json!({"size": size, "queued": hours_ago(1)}));
    }
    let order = |t: &Tools| ids(&lane(t, "queue", &[], &no_prices())).join(" ");
    assert_eq!(
        order(&t),
        "s1 s2 s3 m1 m2 l1 s4 s5 m3",
        "S S S M M L, then S S and the M that is left (an empty size passes its turn)"
    );
    t.file("state/queue-turns.json", r#"{"app": 3}"#);
    assert_eq!(order(&t), "m1 m2 l1 s1 s2 s3 m3 s4 s5", "from slot 3");
    t.file("state/queue-turns.json", r#"{"queue": 3}"#);
    assert_eq!(
        order(&t),
        "m1 m2 l1 s1 s2 s3 m3 s4 s5",
        "the state name when the id has none"
    );
    t.file("state/queue-turns.json", r#"{"app": 1e30}"#);
    assert_eq!(
        order(&t).split(' ').count(),
        9,
        "a saved turn past any count still lays every item"
    );
    t.item("app", "x1", json!({"size": "XL", "queued": hours_ago(1)}));
    t.item(
        "app",
        "k1",
        json!({"size": "S", "kind": "polish", "queued": hours_ago(1)}),
    );
    t.item(
        "app",
        "k2",
        json!({"size": "S", "kind": "bug", "queued": hours_ago(1)}),
    );
    t.item("app", "k3", json!({"size": "S", "title": "Move-out: the old way.", "kind": "bug", "queued": hours_ago(1)}));
    t.file("state/queue-turns.json", "{}");
    let all = order(&t);
    let at = |id: &str| all.split(' ').position(|x| x == id).unwrap();
    assert!(
        at("k2") < at("k1") && at("k1") < at("k3") && at("k3") > at("s5"),
        "bug, then polish, a move-out last in its size: {all}"
    );
    assert!(at("l1") < at("x1"), "an XL after the L: {all}");
}

#[test]
fn a_need_waits_and_one_in_no_queue_says_so() {
    let t = Tools::new("needs");
    t.item("app", "a", json!({"queued": hours_ago(1)}));
    t.item("app", "b", json!({"queued": hours_ago(1), "needs": ["a"]}));
    t.item(
        "app",
        "c",
        json!({"queued": hours_ago(1), "needs": ["nowhere"]}),
    );
    t.item("later/app", "l1", json!({}));
    t.item("app", "d", json!({"queued": hours_ago(1), "needs": ["l1"]}));
    t.item("done/app", "dn", json!({"done": {"sha": "abc1234"}}));
    t.item(
        "app",
        "e",
        json!({"queued": hours_ago(1), "needs": ["dn", "a"]}),
    );
    let rows = lane(&t, "queue", &[], &no_prices());
    assert!(rows.bad.is_empty(), "{:?}", rows.bad);
    let by = |id: &str| rows.rows.iter().find(|r| r.id == id).unwrap();
    assert_eq!(
        (by("b").waits.as_str(), by("b").after.clone()),
        ("waits for Title of a.", vec!["a".to_string()])
    );
    assert_eq!(by("c").waits, "waits for nowhere: not in the queue");
    assert_eq!(
        by("d").waits,
        "waits for Title of l1.: not in the queue",
        "a need in Later is in no queue"
    );
    assert_eq!(
        (by("e").waits.as_str(), by("e").after.clone()),
        ("waits for Title of a.", vec!["a".to_string()]),
        "a done need is met"
    );
    assert_eq!(by("a").waits, "", "no need, no wait");
    t.item("app", "dn", json!({"queued": hours_ago(1)}));
    let rows = lane(&t, "queue", &[], &no_prices());
    assert_eq!(rows.rows.iter().find(|r| r.id == "e").unwrap().after, ["a"]);
}

#[test]
fn a_part_need_says_its_part_and_a_bare_need_its_title() {
    let t = Tools::new("part-needs");
    t.item(
        "app",
        "x",
        json!({"title": "The dev tools move to Rust: eight steps.", "queued": hours_ago(1)}),
    );
    t.file(
        "queue/items/x.md",
        "Built in 8 parts\nPart 5 built 2026-11-01: five\n",
    );
    t.item(
        "app",
        "p6",
        json!({"queued": hours_ago(1), "needs": ["x#6"]}),
    );
    t.item(
        "app",
        "p5",
        json!({"queued": hours_ago(1), "needs": ["x#5"]}),
    );
    t.item(
        "app",
        "bare",
        json!({"queued": hours_ago(1), "needs": ["x"]}),
    );
    t.item(
        "app",
        "both",
        json!({"queued": hours_ago(1), "needs": ["x#5", "x"]}),
    );
    let rows = lane(&t, "queue", &[], &no_prices());
    assert!(rows.bad.is_empty(), "{:?}", rows.bad);
    let by = |id: &str| rows.rows.iter().find(|r| r.id == id).unwrap();
    assert_eq!(
        (by("p6").waits.as_str(), by("p6").after.clone()),
        (
            "waits for The dev tools move to Rust, part 6 of 8",
            vec!["x".to_string()]
        )
    );
    assert_eq!(by("p5").waits, "", "part 5 is built");
    assert_eq!(
        by("bare").waits,
        "waits for The dev tools move to Rust: eight steps."
    );
    assert_eq!(
        by("both").waits,
        "waits for The dev tools move to Rust: eight steps.",
        "the whole item waits, the part need is left out"
    );
}

#[test]
fn a_high_item_sits_right_after_the_building_item() {
    let t = Tools::new("high");
    for id in ["a", "b", "c", "d"] {
        t.item("app", id, json!({"queued": hours_ago(1)}));
    }
    t.priority("app", "d", "high");
    let runners = [("queue", Ok(builds("Title of b", 5, 0.4)))];
    let rows = lane(&t, "queue", &runners, &no_prices());
    assert_eq!(
        ids(&rows),
        ["b", "d", "a", "c"],
        "the building item, the high one, then the rest in order"
    );
    assert_eq!(
        (
            rows.rows[0].building,
            rows.rows[1].priority,
            rows.rows[2].priority
        ),
        (true, Priority::High, Priority::Medium)
    );
    assert_eq!(
        rows.rows[1].n, 4,
        "its place number stays the one the runner's order gives it"
    );
}

#[test]
fn the_high_item_being_built_keeps_its_level_where_it_stays() {
    let t = Tools::new("high-building");
    for id in ["a", "b", "c"] {
        t.item("app", id, json!({"queued": hours_ago(1)}));
    }
    t.priority("app", "b", "high");
    t.priority("app", "c", "high");
    let rows = lane(
        &t,
        "queue",
        &[("queue", Ok(builds("Title of b", 5, 0.4)))],
        &no_prices(),
    );
    assert_eq!(ids(&rows), ["b", "c", "a"], "the building item stays first");
    assert_eq!(
        (rows.rows[0].building, rows.rows[0].priority),
        (true, Priority::High),
        "the one being built is high"
    );
    assert_eq!(
        (rows.rows[1].priority, rows.rows[2].priority),
        (Priority::High, Priority::Medium)
    );
}

#[test]
fn a_spec_not_there_gives_no_link() {
    let t = Tools::new("spec");
    t.item("app", "there", json!({}));
    t.file("queue/items/there.md", "Why: x.\nSpec: specs/there.md\n");
    t.file("specs/there.md", "the spec");
    t.item("app", "gone", json!({}));
    t.file("queue/items/gone.md", "Why: y.\nSpec: specs/gone.md\n");
    let rows = lane(&t, "queue", &[], &no_prices());
    let by = |id: &str| rows.rows.iter().find(|r| r.id == id).unwrap().spec.clone();
    assert_eq!(PathBuf::from(by("there")), t.path().join("specs/there.md"));
    assert_eq!(
        by("gone"),
        "",
        "the file is not there: no link that opens nothing"
    );
}

#[test]
fn three_s_bug_builds_give_their_middle_cost() {
    let all = [
        built(1.0, "S", "bug", Some(10.0)),
        built(2.0, "S", "bug", Some(20.0)),
        built(3.0, "S", "bug", Some(30.0)),
        built(5.0, "M", "feature", Some(50.0)),
    ];
    assert_eq!(
        expected(
            &all,
            prw_dev::reader::sources::Step::Subscription,
            "S",
            "bug",
            ("", "")
        ),
        Some(2.0),
        "the middle of its size and kind"
    );
    assert_eq!(
        expected(
            &all,
            prw_dev::reader::sources::Step::Subscription,
            "S",
            "docs",
            ("", "")
        ),
        Some(2.0),
        "no S docs build: its size"
    );
    assert_eq!(
        expected(
            &all,
            prw_dev::reader::sources::Step::Subscription,
            "M",
            "bug",
            ("", "")
        ),
        Some(5.0),
        "no M bug build: its size"
    );
    assert_eq!(
        expected(
            &all,
            prw_dev::reader::sources::Step::Subscription,
            "L",
            "bug",
            ("", "")
        ),
        Some(2.5),
        "no L build at all: all builds"
    );
    assert_eq!(minutes_of(&all, "S", "bug"), Some(20.0));
    assert_eq!(
        minutes_of(&all, "L", "bug"),
        None,
        "never of all builds: an M is not an S"
    );
    assert_eq!(
        expected(
            &[],
            prw_dev::reader::sources::Step::Subscription,
            "S",
            "bug",
            ("", "")
        ),
        None
    );
    let t = Tools::new("nobuild");
    t.item("bugs", "a", json!({"kind": "bug"}));
    let rows = lane(&t, "bugs", &[], &no_prices());
    assert_eq!(rows.rows[0].takes(), "No build to go by yet.");
    let prices = Prices {
        built: &all,
        items: &NONE,
        usual: &[("bugs", Some(9.0))],
        unit: Some(20.0),
        tools_ran: None,
        tools_spent: None,
        settings: None,
        log: &[],
    };
    let rows = lane(&t, "bugs", &[], &prices);
    let r = &rows.rows[0];
    assert_eq!(
        (r.cost, r.window_pct, r.minutes),
        (Some(2.0), Some(0.1), Some(20.0))
    );
    assert_eq!(
        r.takes().replace('\u{a0}', " "),
        "Its build takes about 20 min and ~0.1 % Claude week."
    );
    let r = QueueRow {
        minutes: Some(26.0),
        window_pct: Some(0.0),
        ..QueueRow::default()
    };
    assert_eq!(
        r.takes().replace('\u{a0}', " "),
        "Its build takes about 26 min and under 0.1 % Claude week."
    );
    assert_eq!(
        QueueRow {
            minutes: Some(4.0),
            ..QueueRow::default()
        }
        .takes()
        .replace('\u{a0}', " "),
        "Its build takes about 4 min."
    );
    assert_eq!(
        QueueRow {
            window_pct: Some(0.9),
            ..QueueRow::default()
        }
        .takes()
        .replace('\u{a0}', " "),
        "Its build takes ~0.9 % Claude week."
    );
    let untimed = [built(1.0, "S", "bug", None)];
    let rows = lane(
        &t,
        "bugs",
        &[],
        &Prices {
            built: &untimed,
            items: &NONE,
            usual: &[("bugs", Some(9.0))],
            unit: None,
            tools_ran: None,
            tools_spent: None,
            settings: None,
            log: &[],
        },
    );
    assert_eq!(
        (rows.rows[0].minutes, rows.rows[0].window_pct),
        (Some(9.0), None)
    );
}

#[test]
fn the_building_item_has_spent_and_ran() {
    let t = Tools::new("spent");
    t.item("bugs", "a", json!({"kind": "bug"}));
    t.item("bugs", "b", json!({"kind": "bug"}));
    let all = [built(2.0, "S", "bug", Some(20.0))];
    let runners = [("bugs", Ok(builds("Title of b", 12, 0.75)))];
    let rows = lane(
        &t,
        "bugs",
        &runners,
        &Prices {
            built: &all,
            items: &NONE,
            usual: &[],
            unit: Some(10.0),
            tools_ran: None,
            tools_spent: None,
            settings: None,
            log: &[],
        },
    );
    let (first, second) = (&rows.rows[0], &rows.rows[1]);
    assert_eq!(
        (first.id.as_str(), first.building, first.spent, first.ran),
        ("b", true, Some(0.75), Some(12))
    );
    assert_eq!(
        (second.building, second.spent, second.ran),
        (false, None, None)
    );
    assert_eq!(
        (first.cost, first.window_pct, first.minutes),
        (Some(2.0), Some(0.2), Some(20.0))
    );
    fs::create_dir_all(t.path().join("queue/done/bugs")).unwrap();
    fs::rename(
        t.path().join("queue/bugs/b.json"),
        t.path().join("queue/done/bugs/b.json"),
    )
    .unwrap();
    let rows = lane(&t, "bugs", &runners, &no_prices());
    assert_eq!(
        (
            rows.rows[0].id.as_str(),
            rows.rows[0].size,
            rows.rows[0].kind.clone()
        ),
        ("b", Some(Size::S), Some(Kind::Bug))
    );
    assert!(rows.bad.is_empty(), "{:?}", rows.bad);
    let rows = lane(
        &t,
        "bugs",
        &[("bugs", Ok(builds("Nowhere to be found", 1, 0.1)))],
        &no_prices(),
    );
    assert_eq!(
        (
            rows.rows[0].title.as_str(),
            rows.rows[0].size,
            rows.rows[0].building
        ),
        ("Nowhere to be found", None, true)
    );
    assert!(
        rows.bad[0].contains("Nowhere to be found") && rows.bad[0].contains("no item file"),
        "{:?}",
        rows.bad
    );
}

#[test]
fn the_tools_rows_are_read_from_dev_queue_tools_and_priced_like_the_others() {
    let t = Tools::new("toolsrows");
    t.item(
        "tools",
        "in-flight",
        json!({"title": "In flight.", "size": "S", "kind": "behaviour"}),
    );
    t.item(
        "tools",
        "marked",
        json!({"title": "Marked.", "size": "L", "kind": "feature"}),
    );
    t.file(
        "state/standing-tools.json",
        &serde_json::json!({"version": 1, "lane": "tools", "worker": "tools", "item": "In flight.", "stage": "check", "since": now().as_second() - 600, "pid": 0, "at": now().as_second()}).to_string(),
    );
    let record = tools::record(
        &mut Kept::default(),
        &t.path().join("state"),
        "standing-tools.json",
    );
    let all = [built(2.0, "S", "behaviour", Some(20.0))];
    let prices = Prices {
        built: &all,
        items: &NONE,
        usual: &[],
        unit: Some(10.0),
        tools_ran: Some(7),
        tools_spent: Some(0.5),
        settings: None,
        log: &[],
    };
    let read = |record: &_| {
        queue::read(&mut Kept::default(), t.path(), &[], record, &prices, now())
            .into_iter()
            .find(|(k, _)| *k == "tools")
            .unwrap()
            .1
    };
    let priced = read(&record);
    let first = &priced.rows[0];
    assert_eq!(
        (
            first.title.as_str(),
            first.building,
            first.cost,
            first.window_pct,
            first.minutes
        ),
        ("In flight", true, Some(2.0), Some(0.2), Some(20.0))
    );
    assert_eq!(
        (first.ran, priced.rows[1].title.as_str(), priced.rows[1].ran),
        (Some(7), "Marked", None)
    );
    assert_eq!((first.spent, priced.rows[1].spent), (Some(0.5), None));
    let checked = Prices {
        built: &all,
        items: &NONE,
        usual: &[],
        unit: Some(10.0),
        tools_ran: None,
        tools_spent: None,
        settings: None,
        log: &[],
    };
    let rows = queue::read(
        &mut Kept::default(),
        t.path(),
        &[],
        &record,
        &checked,
        now(),
    )
    .into_iter()
    .find(|(k, _)| *k == "tools")
    .unwrap()
    .1
    .rows;
    assert_eq!(
        (rows[0].spent, rows[1].spent),
        (Some(2.0), None),
        "in its check: all of its cost"
    );
    t.file(
        "state/standing-tools.json",
        &serde_json::json!({"version": 1, "lane": "tools", "worker": "tools", "item": "In flight.", "stage": "merge", "since": now().as_second() - 600, "pid": 0, "at": now().as_second()}).to_string(),
    );
    assert_eq!(
        read(&tools::record(
            &mut Kept::default(),
            &t.path().join("state"),
            "standing-tools.json"
        ))
        .rows
        .len(),
        1
    );
    t.file("state/standing-tools.json", "{ not json");
    let rows = read(&tools::record(
        &mut Kept::default(),
        &t.path().join("state"),
        "standing-tools.json",
    ));
    assert_eq!(
        (rows.rows.len(), rows.rows.iter().any(|r| r.building)),
        (2, false)
    );
}

#[test]
fn an_xxl_file_is_a_red_row_counted_in_the_header() {
    let t = Tools::new("xxl");
    t.item("app", "ok", json!({"size": "XL", "queued": hours_ago(1)}));
    t.item("app", "x", json!({}));
    let file = t.path().join("queue/app/x.json");
    fs::write(
        &file,
        fs::read_to_string(&file)
            .unwrap()
            .replace("\"S\"", "\"XXL\""),
    )
    .unwrap();
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let rows: Listed<QueueRow> = serde_json::from_value(made["queues"]["queue"].clone()).unwrap();
    assert_eq!(
        (ids(&rows), rows.rows[0].size),
        (vec!["ok"], Some(Size::XL)),
        "an XL is a row now"
    );
    assert!(
        rows.bad[0].starts_with("app/x.json") && rows.bad[0].contains("XXL"),
        "{:?}",
        rows.bad
    );
    let unread = made["unread"].as_array().unwrap();
    assert!(
        unread.iter().any(|l| l
            .as_str()
            .unwrap()
            .starts_with("App features's Queue: app/x.json")),
        "{unread:?}"
    );
    let mut r = saved();
    r["queues"]["queue"] = made["queues"]["queue"].clone();
    r["unread"] = json!(unread
        .iter()
        .filter(|l| l.as_str().unwrap().contains("Queue"))
        .collect::<Vec<_>>());
    let mut h = common::drawn_from(Board::new(r), WIDE);
    assert!(
        h.query_all_by_label_contains("app/x.json").count() > 0,
        "the broken file's line is not drawn"
    );
    assert_eq!(
        common::read_row(&mut h),
        "1 read problem",
        "Status does not count it"
    );
}

#[test]
fn park_and_a_priority_change_the_rows_at_once() {
    let r = saved();
    let (marked, parked) = (
        first(&r["queues"]["queue"]["rows"][1]),
        first(&r["queues"]["queue"]["rows"][0]),
    );
    let rows = |h: &common::H| -> Vec<(String, String)> {
        h.state()
            .snap
            .lane("queue")
            .unwrap()
            .queue
            .rows
            .iter()
            .map(|x| {
                let priority = serde_json::to_value(x.priority)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_else(|| "medium".into());
                (
                    common::title(&serde_json::Value::String(x.title.clone())),
                    priority,
                )
            })
            .collect()
    };
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    let before = rows(&h);
    let pick = |h: &mut common::H, level: &str| {
        common::open_priority(h, &marked);
        h.query_all(By::new().label(level).role(Role::Button))
            .next()
            .expect("the level in the submenu")
            .click();
        settle(h);
    };
    pick(&mut h, "High");
    assert_eq!(rows(&h)[1].1, "high", "the row is not high at once");
    pick(&mut h, "Medium");
    assert_eq!(rows(&h)[1].1, "medium", "the row is not medium at once");
    tall(&mut h);
    right_click(&mut h, &parked);
    h.get_by_label("Park").click();
    settle(&mut h);
    let after = rows(&h);
    assert_eq!(after.len(), before.len() - 1, "the parked row stays");
    assert!(!after.iter().any(|(t, _)| t.starts_with(&parked)));
}

#[test]
fn the_second_workers_item_leaves_the_refactor_queue() {
    let t = Tools::new("refactor2-out");
    t.item("refactor", "a", json!({}));
    t.item("refactor", "b", json!({}));
    let runners = [("refactor2", Ok(builds("Title of b", 5, 0.5)))];
    let rows = lane(&t, "refactor", &runners, &no_prices());
    assert_eq!(
        ids(&rows),
        ["a"],
        "worker 2's item shows in its own part, not here"
    );
}

const GUARD: &str = "Guard tests hold the code's shape: loose functions, the crate graph, and who may run `gh`, `git` and programs.";
const TICKETS: &str = "Tickets: the ticket-work functions become methods of a ticket-work type (the open tickets, one state per ticket).";

#[test]
fn a_waiting_row_has_short_words_for_the_header_and_its_full_words_for_the_rest() {
    let t = Tools::new("short-needs");
    t.item(
        "tools",
        "code-shape-guard",
        json!({"title": GUARD, "queued": hours_ago(1)}),
    );
    t.item(
        "refactor",
        "tickets",
        json!({"title": TICKETS, "queued": hours_ago(1)}),
    );
    t.item(
        "refactor",
        "later-one",
        json!({"queued": hours_ago(1), "needs": ["code-shape-guard", "tickets"]}),
    );
    t.item(
        "refactor",
        "one",
        json!({"queued": hours_ago(1), "needs": ["code-shape-guard"]}),
    );
    t.item(
        "refactor",
        "same",
        json!({"queued": hours_ago(1), "needs": ["tickets"]}),
    );
    t.item(
        "refactor",
        "gone",
        json!({"queued": hours_ago(1), "needs": ["nowhere"]}),
    );
    let rows = lane(&t, "refactor", &[], &no_prices());
    assert!(rows.bad.is_empty(), "{:?}", rows.bad);
    let by = |id: &str| rows.rows.iter().find(|r| r.id == id).unwrap();
    let two = by("later-one");
    assert_eq!(
        two.waits,
        format!("waits for {GUARD} · {TICKETS}"),
        "the full words stay as they were"
    );
    assert_eq!(
        two.waits_short, "waits for Guard tests hold the code's shape (tools) +1 more",
        "the first need, its lane, the rest counted"
    );
    assert_eq!(
        by("one").waits_short,
        "waits for Guard tests hold the code's shape (tools)"
    );
    assert_eq!(
        by("same").waits_short,
        "waits for Tickets",
        "a need of the same lane names no lane"
    );
    assert_eq!(
        by("gone").waits_short,
        "waits for nowhere: not in the queue"
    );
}

#[test]
fn a_long_head_is_cut_to_about_40_characters_and_a_part_keeps_its_number() {
    let t = Tools::new("short-long");
    t.item("tools", "long", json!({"title": "The dev tools move to Rust and every shell script goes away for good: eight steps.", "queued": hours_ago(1)}));
    t.file(
        "queue/items/long.md",
        "Built in 8 parts\nPart 5 built 2026-11-01: five\n",
    );
    t.item(
        "tools",
        "w",
        json!({"queued": hours_ago(1), "needs": ["long"]}),
    );
    t.item(
        "tools",
        "p",
        json!({"queued": hours_ago(1), "needs": ["long#6"]}),
    );
    let rows = lane(&t, "tools", &[], &no_prices());
    let by = |id: &str| rows.rows.iter().find(|r| r.id == id).unwrap();
    assert_eq!(
        by("w").waits_short,
        "waits for The dev tools move to Rust and every…"
    );
    assert_eq!(
        by("p").waits_short,
        "waits for The dev tools move to Rust and every…, part 6 of 8"
    );
}

#[test]
fn a_chain_of_needs_names_the_item_that_blocks_and_a_parked_one_says_whose_move() {
    let t = Tools::new("blocker");
    let why =
        |w: &str| json!({"queued": hours_ago(1), "parked": {"at": "2026-11-11 03:45", "why": w}});
    t.item(
        "parked/refactor",
        "machine-shape",
        why("waits for the maintainer: pick one"),
    );
    t.item(
        "refactor",
        "action-enum",
        json!({"queued": hours_ago(1), "needs": ["machine-shape"]}),
    );
    t.item(
        "refactor",
        "app-root",
        json!({"queued": hours_ago(1), "needs": ["action-enum"]}),
    );
    t.item(
        "refactor",
        "card",
        json!({"queued": hours_ago(1), "needs": ["app-root"]}),
    );
    t.item("parked/refactor", "odd", why("waits for the next release"));
    t.item(
        "refactor",
        "after-odd",
        json!({"queued": hours_ago(1), "needs": ["odd"]}),
    );
    t.item("bugs", "far", json!({"queued": hours_ago(1)}));
    t.item(
        "refactor",
        "after-far",
        json!({"queued": hours_ago(1), "needs": ["far"]}),
    );
    t.item(
        "refactor",
        "loop-a",
        json!({"queued": hours_ago(1), "needs": ["loop-b"]}),
    );
    t.item(
        "refactor",
        "loop-b",
        json!({"queued": hours_ago(1), "needs": ["loop-a"]}),
    );
    let rows = lane(&t, "refactor", &[], &no_prices());
    assert!(rows.bad.is_empty(), "{:?}", rows.bad);
    let by = |id: &str| rows.rows.iter().find(|r| r.id == id).unwrap();
    assert_eq!(
        by("card").waits,
        "waits for your answer on Title of machine-shape.",
        "not app-root"
    );
    assert_eq!(
        by("card").waits_short,
        "waits for your answer on Title of machine-shape"
    );
    assert_eq!(by("after-odd").waits, "waits for Title of odd. (parked)");
    assert_eq!(
        by("after-far").waits_short,
        "waits for Title of far (bugs)",
        "another lane's queued item, as before"
    );
    assert_eq!(by("action-enum").after_parked, ["machine-shape"]);
    assert_eq!(by("card").after_parked, Vec::<String>::new());
    assert!(
        !by("loop-a").waits.is_empty(),
        "a loop of needs ends the walk"
    );
}

#[test]
fn a_queued_item_in_parts_carries_its_count_and_list() {
    let t = Tools::new("queued-parts");
    t.item(
        "app",
        "oak",
        json!({"title": "The oak table: legs, top, drawer and a lid", "queued": hours_ago(1)}),
    );
    t.file("queue/items/oak.md", "Built in 4 parts: (1) the legs; (2) the top; (3) the drawer; (4) the lid.\nPart 1 built 2026-10-27: the legs.\n");
    t.item("app", "plain", json!({"queued": hours_ago(2)}));
    let rows = lane(&t, "queue", &[], &no_prices()).rows;
    let oak = rows.iter().find(|r| r.id == "oak").unwrap();
    let p = oak.parts.as_ref().expect("a row in parts");
    assert_eq!(p.words(false).0, "Part 2 of 4 next");
    assert!(p.queued && p.list.len() == 4 && p.since.is_empty());
    assert_eq!(rows.iter().find(|r| r.id == "plain").unwrap().parts, None);
}

#[test]
fn an_item_in_its_check_is_not_a_queue_row_until_pushed() {
    let t = Tools::new("queued-parts-check");
    t.item(
        "app",
        "oak",
        json!({"title": "The oak table: legs, top, drawer and a lid", "queued": hours_ago(1)}),
    );
    t.file("queue/items/oak.md", "Built in 4 parts: (1) the legs; (2) the top; (3) the drawer; (4) the lid.\nPart 1 built 2026-10-27: the legs.\n");
    let mut r = builds("x", 0, 0.0);
    r.building = None;
    r.ship = serde_json::from_value(json!({"commit": "abc1234", "title": "The oak table: legs, top, drawer and a lid", "check": "Running", "push": "Waits", "release": "Waits", "version": ""})).unwrap();
    let rows = lane(&t, "queue", &[("queue", Ok(r.clone()))], &no_prices()).rows;
    assert!(
        rows.iter().all(|x| x.id != "oak"),
        "in its check, In flight shows it, not Queue"
    );
    r.ship.as_mut().unwrap().push = prw_dev::reader::shipping::StageState::Done;
    let rows = lane(&t, "queue", &[("queue", Ok(r))], &no_prices()).rows;
    assert!(rows.iter().find(|x| x.id == "oak").unwrap().parts.is_some());
}

#[test]
fn an_item_held_after_its_check_is_not_a_queue_row() {
    let t = Tools::new("held-after-check");
    let title = "The oak table: legs and top";
    t.item(
        "app",
        "oak",
        json!({"title": title, "queued": hours_ago(1)}),
    );
    t.item("app", "plain", json!({"queued": hours_ago(2)}));
    for subject in [title, "The oak table, part 2: the top"] {
        let mut r = builds("x", 0, 0.0);
        r.building = None;
        r.ship = serde_json::from_value(json!({"commit": "abc1234", "title": subject, "check": "Done", "push": "Waits", "release": "Waits", "version": ""})).unwrap();
        let rows = lane(&t, "queue", &[("queue", Ok(r))], &no_prices());
        assert_eq!(ids(&rows), ["plain"], "{subject}");
    }
}

#[test]
fn a_park_ends_the_running_session_for_that_item_only() {
    let t = Tools::new("park-ends-session");
    t.file("sessions/20261124-010000-build.txt.pid", "101\n");
    t.file(
        "sessions/20261124-010000-build.txt.item",
        "app\nParked item.\n",
    );
    t.file("sessions/20261124-010001-build.txt.pid", "102\n");
    t.file(
        "sessions/20261124-010001-build.txt.item",
        "app\nParked item\n",
    );
    t.file("sessions/20261124-010002-build.txt.pid", "103\n");
    t.file(
        "sessions/20261124-010002-build.txt.item",
        "bugs\nParked item.\n",
    );
    t.file("sessions/20261124-010003-build.txt.pid", "104\n");
    t.file(
        "sessions/20261124-010003-build.txt.item",
        "app\nOther item.\n",
    );
    t.file("sessions/20261124-010004-build.txt.pid", "105\n");
    let pids =
        prw_dev::queue::Queue::at(t.path()).parked_session_pids("app", "Parked item", |_, pid| {
            [101, 103, 104, 105].contains(&pid)
        });
    assert_eq!(pids, vec![101]);
}

#[test]
fn a_real_park_ends_its_running_session_and_leaves_another_item_s() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Child, Command};
    let t = Tools::new("park-kills-session");
    t.item(
        "app",
        "oak",
        json!({"title": "The oak table", "queued": hours_ago(1)}),
    );
    t.item(
        "app",
        "elm",
        json!({"title": "The elm chair", "queued": hours_ago(1)}),
    );
    let script = t.path().join("claude");
    fs::write(&script, "#!/bin/sh\nwhile true; do sleep 1; done\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let session = |name: &str, title: &str| -> Child {
        let child = Command::new("/bin/sh")
            .arg(&script)
            .args(["-p", name])
            .spawn()
            .unwrap();
        t.file(
            &format!("sessions/{name}.txt.pid"),
            &format!("{}\n", child.id()),
        );
        t.file(
            &format!("sessions/{name}.txt.item"),
            &format!("app\n{title}\n"),
        );
        child
    };
    let (mut oak, mut elm) = (
        session("oak", "The oak table"),
        session("elm", "The elm chair"),
    );
    std::thread::sleep(std::time::Duration::from_millis(300));
    prw_dev::queue::Queue::at(t.path())
        .park("app", "oak", "the maintainer parked it")
        .unwrap();
    let ended = (0..50).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(100));
        oak.try_wait().unwrap().is_some()
    });
    let other_runs = elm.try_wait().unwrap().is_none();
    let _ = (oak.kill(), elm.kill(), oak.wait(), elm.wait());
    assert!(ended, "the parked item's session got no end");
    assert!(other_runs, "another item's session was ended too");
}

#[test]
fn a_park_removes_the_items_part_files() {
    let t = Tools::new("park-part-files");
    t.item(
        "app",
        "oak",
        json!({"title": "The oak table", "queued": hours_ago(1)}),
    );
    for file in [
        "app-the-oak-table.part-1.item",
        "app-the-oak-table.part-2.item",
        "app-the-elm-chair.part-1.item",
        "app-the-oak-table.item",
    ] {
        t.file(&format!("state/items/{file}"), "text\n");
    }
    prw_dev::queue::Queue::at(t.path())
        .park("app", "oak", "the maintainer parked it")
        .unwrap();
    let left = |file: &str| t.path().join("state/items").join(file).exists();
    assert!(
        !left("app-the-oak-table.part-1.item") && !left("app-the-oak-table.part-2.item"),
        "the item's part files stay"
    );
    assert!(
        left("app-the-elm-chair.part-1.item") && left("app-the-oak-table.item"),
        "another item's file or the plain one went"
    );
}

fn by_model(units: f64, model: &str, effort: &str) -> Built {
    Built {
        model: model.into(),
        effort: effort.into(),
        ..built(units, "S", "bug", None)
    }
}

#[test]
fn expected_takes_the_item_s_model_and_effort_first() {
    let all = [
        by_model(2.0, "sonnet", "high"),
        by_model(4.0, "sonnet", "medium"),
        by_model(8.0, "opus", "high"),
    ];
    let of = |by| {
        expected(
            &all,
            prw_dev::reader::sources::Step::Subscription,
            "S",
            "bug",
            by,
        )
    };
    assert_eq!(of(("sonnet", "high")), Some(2.0));
    assert_eq!(of(("sonnet", "xhigh")), Some(3.0));
    assert_eq!(of(("opus", "low")), Some(8.0));
}

#[test]
fn builds_of_another_model_are_priced_by_the_ratio() {
    let of = |b: &Built| {
        expected(
            std::slice::from_ref(b),
            prw_dev::reader::sources::Step::Subscription,
            "S",
            "bug",
            ("opus", "high"),
        )
    };
    assert_eq!(of(&by_model(2.0, "sonnet", "high")), Some(4.0));
    assert_eq!(of(&by_model(2.0, "", "")), Some(2.0));
    assert_eq!(ratio("opus", "sonnet"), 2.0);
    assert_eq!(ratio("x", "sonnet"), 1.0);
}

#[test]
fn a_changed_lane_model_reprices_the_row() {
    let all = [by_model(2.0, "sonnet", "high")];
    let sizes = BySizes::default();
    let mut set = LaneSet::default();
    let mut rows = [QueueRow {
        size: Some(Size::S),
        kind: Some(Kind::Bug),
        ..QueueRow::default()
    }];
    for (model, cost) in [("sonnet", 2.0), ("opus", 4.0)] {
        set.build.model = Ok(model.into());
        price(&mut rows, &all, &NONE, None, None, None, (&set, &sizes));
        assert_eq!(rows[0].cost, Some(cost), "{model}");
    }
}

#[test]
fn queue_row_shows_first_ready_source_and_falls_back_when_resting() {
    use prw_dev::reader::estimate::CostUnit;
    use prw_dev::reader::settings::{Rest, Settings};
    use prw_dev::reader::sources::{Pool, Step, Way};

    let t = Tools::new("rowsource");
    t.item("bugs", "a", json!({"kind": "bug", "size": "S"}));
    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let mut set = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    set.orders.build = vec![agy_gemini, Step::Subscription];
    set.orders.mirror = false;
    set.orders.plan = set.orders.build.clone();
    let claude_built = [built(3.0, "S", "bug", Some(10.0))];
    let prices = Prices {
        built: &claude_built,
        items: &NONE,
        usual: &[],
        unit: Some(10.0),
        tools_ran: None,
        tools_spent: None,
        settings: Some(&set),
        log: &[],
    };
    let rows = lane(&t, "bugs", &[], &prices);
    let r = &rows.rows[0];
    assert_eq!(r.source, Some(agy_gemini));
    assert_eq!(r.cost, None);
    let est = r.estimate.as_ref().unwrap();
    assert_eq!(est.source, agy_gemini);
    assert_eq!(est.unit, CostUnit::Tokens);
    assert_eq!(est.value, None);
    assert_eq!(est.short(), "no estimate on Antigravity Gemini yet");
    assert!(est.hover().unwrap().contains("later source runs it"));

    let ahead = at("2026-10-30 13:00").as_second();
    set.rests.insert(
        agy_gemini.word().into(),
        Rest {
            until: Ok(Some(ahead)),
            why: "rate limit".into(),
        },
    );
    let prices = Prices {
        built: &claude_built,
        items: &NONE,
        usual: &[],
        unit: Some(10.0),
        tools_ran: None,
        tools_spent: None,
        settings: Some(&set),
        log: &[],
    };
    let rows = lane(&t, "bugs", &[], &prices);
    let r = &rows.rows[0];
    assert_eq!(r.source, Some(Step::Subscription));
    assert_eq!(r.cost, Some(3.0));
    let est = r.estimate.as_ref().unwrap();
    assert_eq!(est.source, Step::Subscription);
    assert_eq!(est.unit, CostUnit::ClaudeWeekPct);
    assert_eq!(est.short(), "~0.3 % Claude week");
}

#[test]
fn pre_migration_drifted_and_two_file_items_read_their_legacy_content() {
    let t = Tools::new("legacy-queue");
    t.item(
        "app",
        "drift",
        json!({
            "title": "Drifted.",
            "queued": hours_ago(3),
            "content": ["items/old-drift.md"],
        }),
    );
    fs::remove_file(t.path().join("queue/items/drift.md")).unwrap();
    t.file("queue/items/old-drift.md", "Drifted text.\n");
    t.item(
        "app",
        "two",
        json!({
            "title": "Two parts.",
            "queued": hours_ago(2),
            "content": ["items/two-a.md", "items/two-b.md"],
        }),
    );
    fs::remove_file(t.path().join("queue/items/two.md")).unwrap();
    t.file(
        "queue/items/two-a.md",
        "Part one.\nBuilt in 2 parts: (1) one; (2) two.\n",
    );
    t.file(
        "queue/items/two-b.md",
        "Part two.\nPart 1 built 2026-10-29: one.\n",
    );
    t.item(
        "app",
        "after",
        json!({
            "title": "After part 1.",
            "queued": hours_ago(1),
            "needs": ["two#1"],
        }),
    );

    let rows = lane(&t, "queue", &[], &no_prices());
    assert!(rows.bad.is_empty(), "{:?}", rows.bad);
    let drift = rows.rows.iter().find(|r| r.id == "drift").unwrap();
    assert_eq!(drift.md, "Drifted text.");
    let two = rows.rows.iter().find(|r| r.id == "two").unwrap();
    assert!(
        two.md.contains("Part one.") && two.md.contains("Part two."),
        "{}",
        two.md
    );
    let after = rows.rows.iter().find(|r| r.id == "after").unwrap();
    assert_eq!(after.waits, "");
}

#[test]
fn queue_table_shows_model_effort_and_estimates_for_each_source() {
    use prw_dev::reader::buildcosts::{price_on, PriceOn};
    use prw_dev::reader::estimate::{CostUnit, Estimate};
    use prw_dev::reader::settings::{RunsWhere, Settings, Source};
    use prw_dev::reader::sources::{Pool, Step, Way};

    let set = Settings::default();
    let built_rows = [
        Built {
            model: "sonnet".into(),
            effort: "low".into(),
            ..built(3.0, "S", "fix", Some(10.0))
        },
        Built {
            model: "opus".into(),
            effort: "high".into(),
            ..built(24.0, "XL", "feature", Some(30.0))
        },
    ];
    let mut rows = vec![
        QueueRow {
            id: "small".into(),
            title: "Small fix".into(),
            size: Some(Size::S),
            kind: Some(Kind::Other("fix".into())),
            priority: Priority::High,
            ..QueueRow::default()
        },
        QueueRow {
            id: "large".into(),
            title: "Large feature".into(),
            size: Some(Size::XL),
            kind: Some(Kind::Feature),
            priority: Priority::High,
            ..QueueRow::default()
        },
    ];
    price_on(
        &mut rows,
        &PriceOn {
            built: &built_rows,
            items: &NONE,
            usual: None,
            unit: Some(10.0),
            building: None,
            settings: Some(&set),
            lane_key: "",
            now: now(),
            log: &[],
        },
    );
    assert_eq!(rows[0].model.as_deref(), Some("sonnet"));
    assert_eq!(rows[0].effort.as_deref(), Some("low"));
    assert_eq!(
        rows[0]
            .estimate
            .as_ref()
            .and_then(Estimate::table_text)
            .as_deref(),
        Some("~0.3 %")
    );
    assert_eq!(rows[1].model.as_deref(), Some("opus"));
    assert_eq!(rows[1].effort.as_deref(), Some("high"));
    assert_eq!(
        rows[1]
            .estimate
            .as_ref()
            .and_then(Estimate::table_text)
            .as_deref(),
        Some("~2.4 %")
    );

    let mut read = saved();
    common::queue(&mut read, "queue", |q| q.rows = rows.clone());
    let h = common::drawn_from(Board::new(read), WIDE);
    let frame = common::card(&h, "FEATURES QUEUE").frame;
    for word in [
        "Model", "Effort", "Est.", "sonnet", "low", "~0.3 %", "opus", "high", "~2.4 %",
    ] {
        assert!(
            h.query_all_by_label(word)
                .any(|n| frame.contains(n.rect().center())),
            "missing {word} in FEATURES QUEUE"
        );
    }

    let under = Estimate {
        source: Step::Subscription,
        unit: CostUnit::ClaudeWeekPct,
        value: Some(0.04),
        has_fallback: false,
    };
    assert_eq!(under.table_text().as_deref(), Some("<0.1 %"));
    assert_eq!(under.short(), "under 0.1 % Claude week");

    let api = Estimate {
        source: Step::Api,
        unit: CostUnit::Dollars,
        value: Some(1.2),
        has_fallback: false,
    };
    assert_eq!(api.table_text().as_deref(), Some("~$1.20"));
    assert_eq!(api.real_text().as_deref(), Some("$1.20"));

    let quota = Estimate {
        source: Step::Agy(Pool::Gemini, Way::Subscription),
        unit: CostUnit::QuotaPct,
        value: Some(4.0),
        has_fallback: false,
    };
    assert_eq!(quota.table_text().as_deref(), Some("~4 %"));

    let tokens = Estimate {
        source: Step::Agy(Pool::Gemini, Way::Subscription),
        unit: CostUnit::Tokens,
        value: Some(0.12),
        has_fallback: false,
    };
    assert_eq!(tokens.table_text().as_deref(), Some("~120k tokens"));

    let mut cloud_set = Settings::default();
    if let Some(lane) = cloud_set.lanes.get_mut("") {
        lane.runs_on = Ok(RunsWhere::Cloud);
        lane.source = Ok(Source::Subscription);
    }
    let cloud_log = vec![
        "2026-10-30 09:00 [queue]   build session: READY abc1234 One · 5.00 M units (3 replies) · sonnet · low · workflows off".to_string(),
    ];
    let mut cloud_rows = vec![QueueRow {
        id: "cloud-one".into(),
        title: "Cloud item".into(),
        size: Some(Size::S),
        kind: Some(Kind::Feature),
        ..QueueRow::default()
    }];
    price_on(
        &mut cloud_rows,
        &PriceOn {
            built: &built_rows,
            items: &NONE,
            usual: None,
            unit: Some(10.0),
            building: None,
            settings: Some(&cloud_set),
            lane_key: "",
            now: now(),
            log: &cloud_log,
        },
    );
    assert_eq!(
        cloud_rows[0]
            .estimate
            .as_ref()
            .and_then(Estimate::table_text)
            .as_deref(),
        Some("~0.5 %")
    );
}

#[test]
fn queue_table_shows_unknown_with_hover_when_size_missing_or_settings_unread() {
    use prw_dev::reader::buildcosts::{price_on, PriceOn};
    use prw_dev::reader::settings::Settings;

    let set = Settings::default();
    let mut no_size = vec![QueueRow {
        id: "nosize".into(),
        title: "No size item".into(),
        size: None,
        kind: Some(Kind::Feature),
        ..QueueRow::default()
    }];
    price_on(
        &mut no_size,
        &PriceOn {
            built: &[],
            items: &NONE,
            usual: None,
            unit: Some(10.0),
            building: None,
            settings: Some(&set),
            lane_key: "",
            now: now(),
            log: &[],
        },
    );
    assert_eq!(no_size[0].model, None);
    assert_eq!(no_size[0].effort, None);
    assert_eq!(no_size[0].estimate, None);
    assert_eq!(
        no_size[0].unknown_why.as_deref(),
        Some("No size on this item.")
    );

    let mut unread = Settings::default();
    unread.lanes.get_mut("").unwrap().source = Err("state/sessions.json does not parse".into());
    let mut bad_rows = vec![QueueRow {
        id: "badset".into(),
        title: "Unread settings item".into(),
        size: Some(Size::S),
        kind: Some(Kind::Feature),
        ..QueueRow::default()
    }];
    price_on(
        &mut bad_rows,
        &PriceOn {
            built: &[],
            items: &NONE,
            usual: None,
            unit: Some(10.0),
            building: None,
            settings: Some(&unread),
            lane_key: "",
            now: now(),
            log: &[],
        },
    );
    assert_eq!(bad_rows[0].model, None);
    assert_eq!(bad_rows[0].effort, None);
    assert!(bad_rows[0]
        .unknown_why
        .as_deref()
        .unwrap()
        .contains("does not parse"));

    let mut read = saved();
    common::queue(&mut read, "queue", |q| {
        q.rows = vec![no_size[0].clone(), bad_rows[0].clone()];
    });
    let mut h = common::drawn_from(Board::new(read), WIDE);
    let frame = common::card(&h, "FEATURES QUEUE").frame;
    let unknowns: Vec<_> = h
        .query_all(By::new().label("unknown").role(Role::Label))
        .filter(|n| frame.contains(n.rect().center()))
        .map(|n| n.rect())
        .collect();
    assert_eq!(unknowns.len(), 6, "Model, Effort and Est. for both rows");
    h.hover_at(unknowns[0].center());
    settle(&mut h);
    assert!(
        h.query_all_by_label("No size on this item.")
            .next()
            .is_some(),
        "hover explains why the value is unknown"
    );
}

#[test]
fn queue_table_sorts_est_by_number_not_text() {
    use prw_dev::reader::estimate::{CostUnit, Estimate};
    use prw_dev::reader::sources::Step;

    let row = |id: &str, title: &str, value: Option<f64>| QueueRow {
        id: id.into(),
        title: title.into(),
        size: Some(Size::M),
        kind: Some(Kind::Feature),
        model: Some("sonnet".into()),
        effort: Some("medium".into()),
        estimate: value.map(|v| Estimate {
            source: Step::Subscription,
            unit: CostUnit::ClaudeWeekPct,
            value: Some(v),
            has_fallback: false,
        }),
        ..QueueRow::default()
    };
    let mut read = saved();
    common::queue(&mut read, "queue", |q| {
        q.rows = vec![
            row("r-big", "Big cost", Some(10.0)),
            row("r-unk", "Unknown cost", None),
            row("r-mid", "Mid cost", Some(2.4)),
            row("r-low", "Low cost", Some(0.3)),
            row("r-tiny", "Tiny cost", Some(0.05)),
        ];
    });
    let mut b = Board::new(read);
    b.selected = Some("FEATURES QUEUE".into());
    let mut h = common::drawn_from(b, WIDE);
    let frame = common::card(&h, "FEATURES QUEUE").frame;
    let est_head = h
        .query_all(By::new().label("Est.").role(Role::Button))
        .find(|n| frame.contains(n.rect().center()))
        .expect("Est. header");
    est_head.click();
    settle(&mut h);
    let y_of = |title: &str| {
        h.query_all_by_label(title)
            .find(|n| frame.contains(n.rect().center()))
            .unwrap_or_else(|| panic!("no row {title}"))
            .rect()
            .center()
            .y
    };
    assert!(y_of("Tiny cost") < y_of("Low cost"));
    assert!(y_of("Low cost") < y_of("Mid cost"));
    assert!(y_of("Mid cost") < y_of("Big cost"));
    assert!(y_of("Big cost") < y_of("Unknown cost"));
}

#[test]
fn a_long_note_leaves_title_its_180_px() {
    let (title, note) = prw_dev::cells::Cells::title_and_note(600.0, 6.0, 400.0);
    assert!(title >= 180.0, "title {title} must be at least 180 px");
    assert!(note <= 140.0, "note {note} must be at most 140 px");
    let (_, short) = prw_dev::cells::Cells::title_and_note(600.0, 6.0, 60.0);
    assert!(
        (short - 60.0).abs() < f32::EPSILON,
        "short note {short} kept"
    );
    let (narrow_title, narrow_note) = prw_dev::cells::Cells::title_and_note(220.0, 6.0, 140.0);
    assert!(
        narrow_title >= 180.0,
        "narrow title {narrow_title} keeps 180 px"
    );
    assert!(
        narrow_title + 6.0 + narrow_note <= 220.0 + f32::EPSILON,
        "fits in room"
    );
}

fn painted_text(
    h: &common::H,
    words: &str,
    frame: eframe::egui::Rect,
) -> (eframe::egui::Rect, bool) {
    h.output()
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            eframe::egui::Shape::Text(t) if t.galley.text() == words => {
                let rect = t.galley.rect.translate(t.pos.to_vec2());
                frame
                    .contains(rect.center())
                    .then_some((rect, t.galley.elided))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{words} is not painted"))
}

const LONG_TITLE: &str =
    "A queue title that goes on and on so that no table column can ever hold the whole of it";

fn noted(rows: Vec<QueueRow>) -> common::H {
    let mut read = saved();
    common::queue(&mut read, "queue", |q| q.rows = rows);
    let b = Board::new(read);
    let mut h = common::drawn_from(b, WIDE);
    tall(&mut h);
    h
}

fn waiting(id: &str, title: &str) -> QueueRow {
    QueueRow {
        id: id.into(),
        title: title.into(),
        size: Some(Size::S),
        kind: Some(Kind::Feature),
        ..QueueRow::default()
    }
}

#[test]
fn a_drawn_long_note_is_cut_with_its_whole_text_on_hover() {
    let note = "needs a picture, start the mockup agent";
    let row = QueueRow {
        picture: vec!["gone.png".into()],
        no_agent: true,
        ..waiting("noted", LONG_TITLE)
    };
    let mut h = noted(vec![row]);
    let frame = common::card(&h, "FEATURES QUEUE").frame;
    let (title, _) = painted_text(&h, LONG_TITLE, frame);
    let (drawn, cut) = painted_text(&h, note, frame);
    assert!(cut, "the note ends in an ellipsis");
    assert!(drawn.width() <= 140.5, "note {} px", drawn.width());
    assert!(
        drawn.left() - title.left() >= 180.0,
        "title has {} px",
        drawn.left() - title.left()
    );
    let before = h.query_all_by_label(note).count();
    h.hover_at(drawn.center());
    settle(&mut h);
    settle(&mut h);
    assert!(
        h.query_all_by_label(note).count() > before,
        "the hover shows the whole note"
    );
}

#[test]
fn an_after_note_keeps_its_width_and_its_click_jumps() {
    let need = "the-item-the-other-one-waits-for";
    let mut rows = vec![waiting(need, "The needed item")];
    rows.extend((0..40).map(|n| waiting(&format!("filler-{n}"), &format!("Filler {n}"))));
    rows.push(QueueRow {
        after: vec![need.into()],
        ..waiting("last", "The one that waits")
    });
    let mut h = noted(rows);
    let frame = common::card(&h, "FEATURES QUEUE").frame;
    let note = format!("after {need}");
    let (drawn, cut) = painted_text(&h, &note, frame);
    assert!(!cut && drawn.width() > 140.0, "note {} px", drawn.width());
    h.hover_at(drawn.center());
    h.drag_at(drawn.center());
    h.drop_at(drawn.center());
    settle(&mut h);
    settle(&mut h);
    assert!(
        h.query_by_label("The needed item").is_some(),
        "the click jumps to the needed item"
    );
}

#[test]
fn an_item_file_is_written_whole_past_a_stale_folder_at_the_old_temp_name() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("queue-stale-temp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("a.json.tmp")).unwrap();
    let file = dir.join("a.json");
    assert!(
        prw_dev::queue::pairs::Pairs::write_whole(&file, "x\n").is_ok(),
        "the write must not use the fixed name a.json.tmp"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "x\n");
    let _ = fs::remove_dir_all(&dir);
}
