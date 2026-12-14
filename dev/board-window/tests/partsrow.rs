use crate::common;
use common::*;

use egui_kittest::kittest::Queryable;
use prw_dev::reader::items::{Kind, Priority, Size};
use prw_dev::reader::laststep::LastStep;
use prw_dev::reader::parts::{PartLine, PartMark};
use prw_dev::reader::partsrow::{self, PartsItem, PartsRow, Where};
use prw_dev::reader::queue::QueueRow;
use prw_dev::reader::runner::State;
use prw_dev::reader::shipping::StageState;
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::reader::Kept;
use prw_dev::Recorder;
use std::fmt::Write;

fn parts() -> PartsRow {
    PartsRow {
        part: 4,
        total: Some(8),
        pushes: 5,
        last_push: Some(("15:48".into(), "d4b4406".into())),
        ..Default::default()
    }
}

fn read_of(age: u64, parts: Option<PartsRow>) -> serde_json::Value {
    let mut r = saved();
    common::item(&mut r, "tools", |f| {
        f.item = "The oak table is sanded before the elm chairs".into();
        f.since = "15:54".into();
        f.stages = vec![
            Stage::new(
                StageName::Build,
                StageState::Running,
                "26",
                "min",
                "building",
                6.0,
            )
            .fraction(0.5),
            Stage::waits(StageName::Check, "tests and the type check", 2.0),
            Stage::waits(StageName::Merge, "onto main, pushed", 1.0),
            Stage::waits(StageName::Live, "after the runners' restart", 1.0),
        ];
        f.parts = parts;
        f.step = Some(LastStep {
            words: "read items.rs".into(),
            age,
        });
    });
    common::runner(&mut r, "tools", |x| {
        x.running = true;
        x.state = State::Building;
        x.paused = None;
    });
    r
}

fn shown(r: serde_json::Value) -> H {
    let mut h = running(r, &Recorder::new(), WIDE);
    h.state_mut().web = "https://example.test/oak".into();
    fold(&mut h, "Tools");
    h
}

fn building(age: u64, parts: Option<PartsRow>) -> H {
    shown(read_of(age, parts))
}

fn says(h: &H, words: &str) -> bool {
    h.query_all_by_label(words).next().is_some()
}

#[test]
fn the_card_says_the_part_in_hand_and_the_last_step_under_build() {
    let mut h = building(20, Some(parts()));
    for words in [
        "Parts",
        "Part 4 of 8",
        "· last push 15:48",
        "d4b4406",
        "· 5 pushes today",
        "read items.rs · 20 s ago",
    ] {
        assert!(says(&h, words), "the card does not say \"{words}\"");
    }
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "in-flight-stuck-alive", Some(frame));
}

#[test]
fn a_build_with_no_step_for_five_minutes_counts_the_quiet() {
    let mut h = building(7 * 60, Some(parts()));
    assert!(says(&h, "quiet 7 min · read items.rs") && !says(&h, "building"));
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "in-flight-stuck-quiet", Some(frame));
}

#[test]
fn an_item_with_no_parts_has_no_parts_row() {
    let h = building(20, None);
    assert!(!says(&h, "Parts") && says(&h, "read items.rs · 20 s ago"));
}

fn built_at(stamp: &str) -> i64 {
    at(stamp).as_second()
}

fn sixteen(done: u32) -> PartsRow {
    let list = (1..=16)
        .map(|n| PartLine {
            n,
            mark: if n <= done {
                PartMark::Done
            } else {
                PartMark::Hand
            },
            when: String::new(),
            commit: String::new(),
            words: format!("part {n}"),
            size: String::new(),
            at: match n {
                1..=5 => built_at("2026-12-01 09:00"),
                6..=9 => built_at("2026-12-01 13:00"),
                _ => 0,
            },
        })
        .collect();
    PartsRow {
        part: done + 1,
        total: Some(16),
        list,
        ..PartsRow::default()
    }
}

#[test]
fn an_early_end_says_so() {
    let mut row = sixteen(9);
    let lines = ["2026-12-01 12:00 start: The sweep.".to_string()];
    partsrow::ended(&mut row, &lines);
    assert_eq!(
        row.ended,
        [
            "Build ended after part 9",
            "Built parts 6 to 9, 4 of 16",
            "Next build starts at part 10"
        ]
    );
    let mut row = sixteen(9);
    let lines = [
        "2026-12-01 12:00 start: The sweep.".to_string(),
        "2026-12-01 15:00   parked \"The sweep\": the part list changed".to_string(),
    ];
    partsrow::ended(&mut row, &lines);
    assert_eq!(
        row.ended[0],
        "Build ended after part 9: parked \"The sweep\": the part list changed"
    );
    let mut row = sixteen(9);
    let lines = [
        "2026-12-01 12:00 start: The sweep.".to_string(),
        "2026-12-01 14:40   part 10 plans again: the plan names files the last part moved"
            .to_string(),
        "2026-12-01 14:41   plan session: READY".to_string(),
    ];
    partsrow::ended(&mut row, &lines);
    assert_eq!(
        row.ended[0],
        "Build ended after part 9: part 10 plans again: the plan names files the last part moved"
    );
}

#[test]
fn a_whole_item_says_no_early_end() {
    let mut row = sixteen(16);
    let lines = ["2026-12-01 12:00 start: The sweep.".to_string()];
    partsrow::ended(&mut row, &lines);
    assert_eq!(row.ended, Vec::<String>::new());
    let mut none = sixteen(0);
    partsrow::ended(&mut none, &lines);
    assert_eq!(none.ended, Vec::<String>::new());
}

#[test]
fn a_stuck_stage_draws_amber_with_its_reason() {
    let mut r = read_of(20, Some(parts()));
    r["stuck"] = serde_json::json!([{
        "key": "doctors:tools:14:44",
        "tone": "warning",
        "what": "Tools: 3 of 3 doctors used, next free at 14:44",
        "since": "",
        "lane": "tools",
    }]);
    let mut h = shown(r);
    assert!(says(
        &h,
        "3 of 3 doctors used, next free at 14:44 · left for you"
    ));
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "in-flight-stuck-stage", Some(frame));
}

#[test]
fn the_card_draws_the_queue_row_facts_and_the_ended_lines() {
    let mut p = parts();
    p.list = (1..=8)
        .map(|n| PartLine {
            n,
            mark: if n < 5 {
                PartMark::Done
            } else {
                PartMark::Hand
            },
            when: String::new(),
            commit: String::new(),
            words: format!("part {n}"),
            size: String::new(),
            at: 0,
        })
        .collect();
    p.ended = vec![
        "Build ended after part 4: part 5 plans again: the plan names files part 4 moved".into(),
        "Built parts 3 to 4, 2 of 8".into(),
        "Next build starts at part 5".into(),
    ];
    let mut r = read_of(20, Some(p));
    common::queue(&mut r, "tools", |q| {
        q.rows = vec![QueueRow {
            id: "oak".into(),
            title: "The oak table is sanded before the elm chairs".into(),
            size: Some(Size::XL),
            kind: Some(Kind::Feature),
            priority: Priority::Urgent,
            minutes: Some(67.0),
            md: "Sand the oak table before the elm chairs.".into(),
            ..QueueRow::default()
        }];
    });
    let mut h = shown(r);
    fold(&mut h, "Part 4 of 8");
    for words in [
        "Its build takes about 67\u{a0}min.",
        "Next build starts at part 5",
        "Built parts 3 to 4, 2 of 8",
    ] {
        assert!(says(&h, words), "the card does not say \"{words}\"");
    }
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "in-flight-queue-facts", Some(frame));
}

fn fourteen_part_fixture(name: &str) -> (Tools, String, String, Vec<String>, String) {
    let t = Tools::new(name);
    let title = "The core splits by how often its parts change";
    let mut parts_md = String::from("Built in 14 parts:");
    for n in 1..=14 {
        let sep = if n == 14 { "." } else { ";" };
        let _ = write!(parts_md, " ({n}) step {n}{sep}");
    }
    parts_md.push_str(
        "\nPart 1 built 2026-12-08: step 1.\n\
         Part 2 built 2026-12-08: step 2.\n\
         Part 3 built 2026-12-08: step 3.\n",
    );
    commit_at(
        &t,
        "2026-12-08T00:30:00Z",
        &format!("{title}, part 1: step 1"),
        &[("p1.txt", "1")],
    );
    commit_at(
        &t,
        "2026-12-08T00:40:00Z",
        &format!("{title}, part 2: step 2"),
        &[("p2.txt", "2")],
    );
    commit_at(
        &t,
        "2026-12-08T00:50:00Z",
        &format!("{title}, part 3: step 3"),
        &[("p3.txt", "3")],
    );
    let p4 = commit_at(
        &t,
        "2026-12-08T01:42:00Z",
        &format!("{title}, part 4: step 4"),
        &[("p4.txt", "4")],
    );
    let p5 = commit_at(
        &t,
        "2026-12-08T02:36:00Z",
        &format!("{title}, part 5: step 5"),
        &[("p5.txt", "5")],
    );
    let repo = t.path().parent().unwrap();
    git(
        repo,
        "2026-12-08T02:37:00Z",
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    let lines = vec![
        format!("2026-12-08 01:18 [refactor] start: {title}"),
        format!("2026-12-08 01:42 [refactor]   built part 4 ({})", &p4[..7]),
        format!("2026-12-08 02:10 [refactor] start: {title}"),
        format!("2026-12-08 02:36 [refactor]   built part 5 ({})", &p5[..7]),
        "2026-12-08 02:39 [refactor]   review: 0 finds".into(),
        format!(
            "2026-12-08 02:52 [refactor]   check: cargo tests ({})",
            &p4[..7]
        ),
    ];
    (t, parts_md, p4, lines, p5)
}

#[test]
fn idle_parts_after_check_and_earlier_build_are_not_in_hand() {
    let (t, md, p4, lines, p5) = fourteen_part_fixture("parts-idle-0255");
    let repo = t.path().parent().unwrap();
    let plans = t.path().join("state/plans");
    let w = Where {
        repo,
        plans: &plans,
        lane: "refactor",
        tip: &p4,
        checks: true,
    };
    let row = w
        .read(
            &mut Kept::default(),
            &PartsItem {
                id: "core-splits",
                md: &md,
                title: "The core splits by how often its parts change",
            },
            &lines,
            "",
            at("2026-12-08 02:55"),
        )
        .expect("14-part row");
    assert_eq!(row.list[3].mark, PartMark::Check);
    assert_eq!(row.list[4].mark, PartMark::Done);
    assert_eq!(row.list[4].commit, &p5[..7]);
    let p5_when = "2026-12-08T02:36:00Z"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .to_zoned(jiff::tz::TimeZone::system())
        .strftime("%m-%d %H:%M")
        .to_string();
    assert_eq!(row.list[4].when, p5_when);
    for part in &row.list[5..] {
        assert_eq!(
            part.mark,
            PartMark::ToCome,
            "part {} should be ToCome",
            part.n
        );
    }
    let mut h = shown(read_of(20, Some(row)));
    fold(&mut h, "Part 4 of 14");
    assert!(says(&h, "in its check"));
    assert!(says(&h, "next"));
    assert!(says(&h, "to come"));
    assert!(!says(&h, "in hand since 01:18"));
}

#[test]
fn running_build_session_marks_unbuilt_parts_in_hand_from_its_start() {
    let (t, md, p4, mut lines, p5) = fourteen_part_fixture("parts-running-0250");
    lines.push(
        "2026-12-08 02:50 [refactor] start: The core splits by how often its parts change".into(),
    );
    let repo = t.path().parent().unwrap();
    let plans = t.path().join("state/plans");
    let w = Where {
        repo,
        plans: &plans,
        lane: "refactor",
        tip: &p4,
        checks: true,
    };
    let row = w
        .read(
            &mut Kept::default(),
            &PartsItem {
                id: "core-splits",
                md: &md,
                title: "The core splits by how often its parts change",
            },
            &lines,
            "02:50",
            at("2026-12-08 02:55"),
        )
        .expect("14-part row");
    assert_eq!(row.list[3].mark, PartMark::Check);
    assert_eq!(row.list[4].mark, PartMark::Done);
    assert_eq!(row.list[4].commit, &p5[..7]);
    for part in &row.list[5..] {
        assert_eq!(part.mark, PartMark::Hand, "part {} should be Hand", part.n);
    }
    let mut h = shown(read_of(20, Some(row)));
    fold(&mut h, "Part 4 of 14");
    assert!(says(&h, "in hand since 02:50"));
    assert!(!says(&h, "in hand since 01:18"));
}

#[test]
fn earlier_built_part_waiting_for_check_is_never_in_hand() {
    let (t, md, _p4, lines, p5) = fourteen_part_fixture("parts-earlier-built");
    let repo = t.path().parent().unwrap();
    let plans = t.path().join("state/plans");
    let w = Where {
        repo,
        plans: &plans,
        lane: "refactor",
        tip: "",
        checks: false,
    };
    let row = w
        .read(
            &mut Kept::default(),
            &PartsItem {
                id: "core-splits",
                md: &md,
                title: "The core splits by how often its parts change",
            },
            &lines,
            "",
            at("2026-12-08 02:55"),
        )
        .expect("14-part row");
    assert_eq!(row.list[4].mark, PartMark::Done);
    assert_eq!(row.list[4].commit, &p5[..7]);
    assert!(row.list.iter().all(|p| p.mark != PartMark::Hand));
}
