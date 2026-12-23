use crate::common;
use common::saved;
use common::{
    ago, at, commit_at, commit_files, drawn_from, git, tag_head, texts_and_dots, Tools, WIDE,
};
use jiff::tz::TimeZone;
use prw_dev::reader::items::Listed;
use prw_dev::reader::jobs::walk;
use prw_dev::reader::parked::ParkedRow;
use prw_dev::reader::procs::ps_lines;
use prw_dev::reader::queue::QueueRow;
use prw_dev::reader::releases::{
    self, Blocker, BlockerState, Made, NextInputs, NextRelease, Released,
};
use prw_dev::reader::systems;
use prw_dev::reader::{Kept, Moment};
use prw_dev::Board;
use prw_ui::stepbar::Seg;
use serde_json::{json, Value};

const TICKETBOARD: &str = "dev/ticketboard/ticketboard/.claude-plugin/plugin.json";
const BEFORE_THE_MOVE: &str = "plugins/ticketboard/ticketboard/.claude-plugin/plugin.json";

fn now() -> jiff::Zoned {
    at("2026-10-31 12:00").to_zoned(TimeZone::system())
}

fn read(t: &Tools, log: &[&str]) -> Released {
    let lines: Vec<String> = log.iter().map(|l| format!("2026-10-31 {l}")).collect();
    releases::read(&mut Kept::default(), t.path(), &lines, &now())
}

fn push(t: &Tools) {
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
}

#[test]
fn a_release_lists_mains_subjects_since_the_tag_before() {
    let t = Tools::new("subjects");
    commit_files(&t, "First", &[("a.txt", "a")]);
    tag_head(&t, "v1.0.0");
    commit_files(&t, "Fix the pipe. Longer story here.", &[("b.txt", "b")]);
    commit_files(&t, "Merge pull request #5 from x/y", &[("c.txt", "c")]);
    commit_files(&t, "Only the tools changed", &[("dev/x.txt", "x")]);
    commit_files(&t, "Skills: edits to the review skill", &[("e.txt", "e")]);
    commit_files(&t, "Release v1.0.1", &[("d.txt", "d")]);
    tag_head(&t, "v1.0.1");
    push(&t);
    let got = read(&t, &["10:00   released v1.0.1"]);
    let app: Vec<_> = got
        .rows
        .iter()
        .filter(|r| r.made == Made::PrWatch)
        .collect();
    assert_eq!(app.len(), 1);
    let release = app[0];
    assert_eq!(
        (
            release.tag.as_str(),
            release.when.as_str(),
            release.sha.as_str()
        ),
        ("v1.0.1", "10:00", "")
    );
    assert_eq!(release.titles, ["Fix the pipe"]);
    assert_eq!(release.at, at("2026-10-31 10:00").as_second());
    let odd = read(&t, &["10:05   released v9.9.9"]);
    let row = odd.rows.iter().find(|r| r.tag == "v9.9.9").unwrap();
    assert!(row.titles.is_empty() && odd.bad.is_empty(), "{:?}", odd.bad);
}

#[test]
fn only_the_ticket_boards_plugin_json_makes_a_board_row() {
    let t = Tools::new("boards");
    commit_files(&t, "First", &[("a.txt", "a")]);
    commit_at(
        &t,
        &ago(3),
        "Devboard 1.27.3: the chart is faster. More story.",
        &[
            (
                "dev/devboard/.claude-plugin/plugin.json",
                r#"{"version": "1.27.3"}"#,
            ),
            ("dev/devboard/x.ts", "x"),
        ],
    );
    let ticket = commit_at(
        &t,
        &ago(2),
        "Ticket board mod 0.37.4: links",
        &[(TICKETBOARD, r#"{"version": "0.37.4"}"#)],
    );
    commit_at(&t, &ago(1), "A tools change", &[("dev/runner/a.sh", "x")]);
    push(&t);
    let got = read(&t, &[]);
    assert!(got.bad.is_empty(), "{:?}", got.bad);
    let seen: Vec<_> = got
        .rows
        .iter()
        .map(|r| (r.made, r.tag.as_str(), r.titles[0].as_str(), r.sha.as_str()))
        .collect();
    assert_eq!(
        seen,
        [(
            Made::Ticketboard,
            "Ticket board 0.37.4",
            "links",
            ticket.as_str()
        )],
        "the board's own name cut off the subject"
    );
    assert!(got.rows.iter().all(|r| r.at > 0 && !r.when.is_empty()));
}

#[test]
fn a_board_version_from_before_the_move_keeps_its_row() {
    let t = Tools::new("moved");
    commit_files(&t, "First", &[("a.txt", "a")]);
    commit_at(
        &t,
        &ago(2),
        "Ticket board 0.46.0: the old place",
        &[(BEFORE_THE_MOVE, r#"{"version": "0.46.0"}"#)],
    );
    commit_at(
        &t,
        &ago(1),
        "Ticket board 0.46.1: the new place",
        &[(TICKETBOARD, r#"{"version": "0.46.1"}"#)],
    );
    push(&t);
    let got = read(&t, &[]);
    assert!(got.bad.is_empty(), "{:?}", got.bad);
    let seen: Vec<_> = got
        .rows
        .iter()
        .map(|r| (r.tag.as_str(), r.titles[0].as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            ("Ticket board 0.46.1", "the new place"),
            ("Ticket board 0.46.0", "the old place")
        ]
    );
}

#[test]
fn a_restart_on_new_code_is_one_devboard_row() {
    let t = Tools::new("restart");
    let first = commit_files(&t, "First", &[("dev/board-window/src/a.rs", "0")]);
    t.file("state/.board-built", &first);
    commit_at(&t, &ago(2), "Memory note", &[("dev/memory/x.md", "m")]);
    let built = commit_at(
        &t,
        &ago(1),
        "Window and memory",
        &[("dev/memory/y.md", "m"), ("dev/board-window/src/y.rs", "y")],
    );
    let mut b = Board::new(common::quiet());
    b.keep_built(t.path(), Some(&built));
    push(&t);
    let got = read(&t, &[]);
    let seen: Vec<_> = got
        .rows
        .iter()
        .map(|r| (r.made, r.tag.as_str(), r.titles.clone(), r.sha.as_str()))
        .collect();
    assert_eq!(
        seen,
        [(
            Made::Devboard,
            "Devboard",
            vec!["Window and memory".to_string()],
            built.as_str()
        )]
    );
}

#[test]
fn a_push_of_only_memory_specs_or_tools_files_is_no_row() {
    let t = Tools::new("specs");
    commit_files(&t, "First", &[("a.txt", "a")]);
    commit_at(&t, &ago(3), "A note", &[("dev/memory/x.md", "m")]);
    commit_at(
        &t,
        &ago(2),
        "A design for the chart",
        &[("dev/specs/a.md", "design")],
    );
    commit_at(&t, &ago(1), "A tools change", &[("dev/runner/a.sh", "x")]);
    push(&t);
    let got = read(&t, &[]);
    assert!(
        got.rows.is_empty() && got.bad.is_empty(),
        "{:?} {:?}",
        got.rows,
        got.bad
    );
}

#[test]
fn three_yesterday_and_one_today_read_1_today() {
    let t = Tools::new("today");
    commit_files(&t, "First", &[("a.txt", "a")]);
    for (i, hours) in [26, 27, 28].into_iter().enumerate() {
        commit_at(
            &t,
            &ago(hours * 60),
            &format!("Yesterday {i}"),
            &[(TICKETBOARD, &format!(r#"{{"version": "1.0.{i}"}}"#))],
        );
    }
    commit_at(
        &t,
        &ago(0),
        "Today",
        &[(TICKETBOARD, r#"{"version": "1.1.0"}"#)],
    );
    push(&t);
    let got = releases::read(&mut Kept::default(), t.path(), &[], &jiff::Zoned::now());
    assert_eq!(
        (got.rows.len(), got.today),
        (4, 1),
        "the card says what is today's, not how many it lists"
    );
}

#[test]
fn a_second_read_runs_no_git_for_a_kept_tag() {
    let t = Tools::new("kept");
    t.file("state/.keep", "");
    commit_files(&t, "First", &[("a.txt", "a")]);
    tag_head(&t, "v1.0.0");
    commit_files(&t, "Fix the pipe", &[("b.txt", "b")]);
    commit_at(
        &t,
        &ago(1),
        "Ticketboard 1.27.3: faster",
        &[(TICKETBOARD, r#"{"version": "1.27.3"}"#)],
    );
    tag_head(&t, "v1.0.1");
    push(&t);
    let first = read(&t, &["10:00   released v1.0.1"]);
    assert_eq!(
        first
            .rows
            .iter()
            .find(|r| r.tag == "v1.0.1")
            .unwrap()
            .titles,
        ["Fix the pipe"]
    );
    let say = |name: &str, new: Value| {
        let file = t.path().join("state").join(name);
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let edited: serde_json::Map<String, Value> = kept
            .as_object()
            .unwrap()
            .keys()
            .map(|k| (k.clone(), new.clone()))
            .collect();
        assert!(!edited.is_empty(), "{name} kept nothing");
        std::fs::write(file, Value::Object(edited).to_string()).unwrap();
    };
    say(".progress-releases-2.json", json!(["Edited subject"]));
    say(".progress-boards.json", json!("9.9.9"));
    let again = read(&t, &["10:00   released v1.0.1"]);
    assert_eq!(
        again
            .rows
            .iter()
            .find(|r| r.tag == "v1.0.1")
            .unwrap()
            .titles,
        ["Edited subject"]
    );
    assert!(
        again.rows.iter().any(|r| r.tag == "Ticket board 9.9.9"),
        "{:?}",
        again.rows.iter().map(|r| &r.tag).collect::<Vec<_>>()
    );
}

#[test]
fn a_new_tag_is_saved_beside_the_tags_already_kept() {
    let t = Tools::new("kept-beside");
    let old = "0".repeat(40);
    let file = t.path().join("state/.progress-releases-2.json");
    t.file(
        "state/.progress-releases-2.json",
        &json!({ &old: ["An older subject"] }).to_string(),
    );
    commit_files(&t, "First", &[("a.txt", "a")]);
    tag_head(&t, "v1.0.0");
    commit_files(&t, "Fix the pipe", &[("b.txt", "b")]);
    tag_head(&t, "v1.0.1");
    push(&t);
    let mut kept = Kept::default();
    releases::read(&mut kept, t.path(), &[], &now());
    let lines = ["2026-10-31 10:00   released v1.0.1".to_string()];
    let got = releases::read(&mut kept, t.path(), &lines, &now());
    let row = got.rows.iter().find(|r| r.tag == "v1.0.1").unwrap();
    assert_eq!(row.titles, ["Fix the pipe"]);
    let saved: serde_json::Map<String, Value> =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved[&old], json!(["An older subject"]), "{saved:?}");
    assert_eq!(saved.len(), 2, "the new tag is saved too: {saved:?}");
    assert!(
        saved.values().any(|v| *v == json!(["Fix the pipe"])),
        "{saved:?}"
    );
}

#[test]
fn a_git_that_fails_is_red() {
    let t = Tools::new("gitfails");
    commit_files(&t, "First", &[("a.txt", "a")]);
    tag_head(&t, "v1.0.0");
    commit_files(&t, "Release v1.0.1", &[("b.txt", "b")]);
    tag_head(&t, "v1.0.1");
    let got = read(&t, &["10:00   released v1.0.1"]);
    assert!(got.rows.iter().any(|r| r.tag == "v1.0.1"));
    assert!(
        got.bad
            .iter()
            .any(|l| l.starts_with("Released: git log of main failed")),
        "{:?}",
        got.bad
    );
    t.file(
        "state/queue.log",
        &format!(
            "{}   released v1.0.1\n",
            jiff::Zoned::now().strftime("%Y-%m-%d %H:%M")
        ),
    );
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let unread = made["unread"].as_array().unwrap();
    assert!(
        unread.iter().any(|l| l
            .as_str()
            .unwrap()
            .starts_with("Released: git log of main failed")),
        "{unread:?}"
    );
    let mut r = saved();
    r["releases"] = made["releases"].clone();
    let h = drawn_from(Board::new(r), WIDE);
    let frame = common::card(&h, "RELEASED").frame;
    let texts: Vec<_> = texts_and_dots(&h)
        .0
        .into_iter()
        .filter(|x| frame.contains(x.rect.center()))
        .collect();
    let red = texts
        .iter()
        .find(|x| x.words.starts_with("Released: git log of main failed"))
        .expect("the reason is drawn");
    assert_eq!(red.colour, prw_ui::theme::SPRING_NIGHT.red);
    assert!(
        texts.iter().any(|x| x.words == "not read"),
        "the head says what it could not read"
    );
}

#[test]
fn two_systems_in_one_line_are_two_notes_the_same_twice_one() {
    let lines: Vec<String> = [
        "2026-10-31 09:00 [refactor] systems abc1234: fails on windows, linux",
        "2026-10-31 09:05 systems abc1234: fails on windows",
        "2026-10-31 09:10 [refactor] systems def5678: fails on linux",
        "2026-10-30 09:00 [refactor] systems 1111111: fails on windows",
        "2026-10-31 09:15 systems abc12345: fails on mac",
    ]
    .iter()
    .map(std::string::ToString::to_string)
    .collect();
    let got = systems::read(&lines, &now());
    let pairs: Vec<(&str, &str)> = got
        .iter()
        .map(|s| (s.system.as_str(), s.sha.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("windows", "abc1234"),
            ("linux", "abc1234"),
            ("linux", "def5678")
        ]
    );
    assert!(got.iter().all(|s| s.at.is_some()), "each says when");
    let mut r = saved();
    r["systems"] = json!(got);
    let mut h = drawn_from(Board::new(r), WIDE);
    common::fold(&mut h, "Notifications");
    let (texts, _) = texts_and_dots(&h);
    let said = |system: &str, sha: &str| {
        format!("{system} fails on {sha} in the check of the three systems")
    };
    for (system, sha) in [
        ("windows", "abc1234"),
        ("linux", "abc1234"),
        ("linux", "def5678"),
    ] {
        assert_eq!(
            texts
                .iter()
                .filter(|x| x.words == said(system, sha))
                .count(),
            1,
            "{system} {sha}"
        );
    }
}

#[test]
fn a_board_version_node_kept_as_nothing_is_read_again() {
    let t = Tools::new("emptyversion");
    t.file("state/.keep", "");
    commit_files(&t, "First", &[("a.txt", "a")]);
    commit_at(
        &t,
        &ago(1),
        "Ticketboard 1.27.3: faster",
        &[(TICKETBOARD, r#"{"version": "1.27.3"}"#)],
    );
    push(&t);
    let first = read(&t, &[]);
    assert_eq!(first.rows[0].tag, "Ticket board 1.27.3");
    let file = t.path().join("state/.progress-boards.json");
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let empty: serde_json::Map<String, Value> = kept
        .as_object()
        .unwrap()
        .keys()
        .map(|k| (k.clone(), json!("")))
        .collect();
    std::fs::write(&file, Value::Object(empty).to_string()).unwrap();
    assert_eq!(read(&t, &[]).rows[0].tag, "Ticket board 1.27.3");
}

#[test]
fn every_release_of_today_stays_even_past_ten() {
    let t = Tools::new("today-many");
    commit_files(&t, "First", &[("a.txt", "a")]);
    push(&t);
    let older = |n: usize| {
        (0..n)
            .map(|i| format!("2026-10-30 1{}:00 released v0.0.{i}", i % 10))
            .collect::<Vec<_>>()
    };
    let new = |n: usize| {
        (0..n)
            .map(|i| {
                format!(
                    "2026-10-31 {:02}:{:02} released v1.0.{i}",
                    i / 6 + 1,
                    i % 6 * 10
                )
            })
            .collect::<Vec<_>>()
    };
    let run = |mut lines: Vec<String>, more: Vec<String>| {
        lines.extend(more);
        releases::read(&mut Kept::default(), t.path(), &lines, &now())
    };
    let many = run(older(5), new(13));
    assert_eq!((many.rows.len(), many.today), (13, 13));
    let few = run(older(20), new(4));
    assert_eq!((few.rows.len(), few.today), (10, 4));
}

fn next_row(id: &str, title: &str, building: bool) -> QueueRow {
    QueueRow {
        id: id.into(),
        title: title.into(),
        building,
        ..QueueRow::default()
    }
}

fn next_parked(id: &str, title: &str) -> ParkedRow {
    ParkedRow {
        title: title.into(),
        day: "12-14 10:00".into(),
        why: "waits".into(),
        file: format!("parked/bugs/{id}.json"),
        md: String::new(),
        cut: None,
        size: None,
        kind: None,
        model: None,
        effort: None,
        estimate: None,
        unknown_why: None,
    }
}

#[test]
fn next_release_up_to_date_when_unreleased_has_no_titles() {
    let t = Tools::new("next-up-to-date");
    commit_files(
        &t,
        "Release v1.429.1",
        &[(
            "CHANGELOG.md",
            "# Changelog\n\n## Unreleased\n\n## 2026-12\n- [v1.429.1](changelog/v1.429.1.md)\n",
        )],
    );
    tag_head(&t, "v1.429.1");
    push(&t);
    let got = releases::read_next(
        &mut Kept::default(),
        &NextInputs {
            tools: t.path(),
            log: &[],
            runs: &[],
            procs: &[],
            queues: &[],
            parked: &[],
            gate_holds: false,
            now: at("2026-12-14 15:00"),
        },
    );
    assert_eq!(got.changes, Vec::<String>::new());
    assert_eq!(got.latest_tag, "v1.429.1");
    assert_eq!(got.next_tag, "");
    assert!(got.is_up_to_date());
}

#[test]
fn next_release_waiting_on_frozen_bugs_and_red_suite_tests() {
    let t = Tools::new("next-frozen");
    commit_files(&t, "Release v1.429.0", &[("a.txt", "a")]);
    tag_head(&t, "v1.429.0");
    commit_files(
        &t,
        "Add changes",
        &[(
            "CHANGELOG.md",
            "# Changelog\n\n## Unreleased\n\n### Fixed slow window frames\n\n- **Fixed** Faster frames.\n\n### Refused writes log as info\n\n- **Fixed** Quieter logs.\n",
        )],
    );
    push(&t);
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join(".release-kind"), "patch\n").unwrap();
    std::fs::write(
        state.join("lane-bugs.json"),
        r#"{"freeze":["bug-a","bug-b","bug-c","bug-done"]}"#,
    )
    .unwrap();
    std::fs::write(
        state.join("lane-suite.json"),
        r#"{"freeze":["suite-a","suite-done"]}"#,
    )
    .unwrap();
    let queues = vec![
        (
            "bugs",
            Listed {
                rows: vec![
                    next_row("bug-a", "Retry backoff skips stale lock", true),
                    next_row("bug-b", "Table column drag drops focus", false),
                ],
                bad: vec![],
            },
        ),
        (
            "testfix",
            Listed {
                rows: vec![next_row("suite-a", "Fix red suite timeout", false)],
                bad: vec![],
            },
        ),
    ];
    let parked = vec![(
        "bugs",
        Listed {
            rows: vec![next_parked("bug-c", "Needs decision on lock")],
            bad: vec![],
        },
    )];
    let got = releases::read_next(
        &mut Kept::default(),
        &NextInputs {
            tools: t.path(),
            log: &[],
            runs: &[],
            procs: &[],
            queues: &queues,
            parked: &parked,
            gate_holds: false,
            now: at("2026-12-14 15:00"),
        },
    );
    assert_eq!(got.latest_tag, "v1.429.0");
    assert_eq!(got.next_tag, "v1.429.1");
    assert_eq!(
        got.changes,
        vec!["Fixed slow window frames", "Refused writes log as info"]
    );
    assert_eq!(
        got.bugs,
        vec![
            Blocker {
                id: "bug-a".into(),
                title: "Retry backoff skips stale lock".into(),
                state: BlockerState::Building,
            },
            Blocker {
                id: "bug-b".into(),
                title: "Table column drag drops focus".into(),
                state: BlockerState::Queued,
            },
            Blocker {
                id: "bug-c".into(),
                title: "Needs decision on lock".into(),
                state: BlockerState::Parked,
            },
        ]
    );
    assert_eq!(
        got.suite_blockers,
        vec![Blocker {
            id: "suite-a".into(),
            title: "Fix red suite timeout".into(),
            state: BlockerState::Queued,
        }]
    );
    assert_eq!(got.steps(), [Seg::Done, Seg::Held, Seg::Held, Seg::Wait]);
}

fn listed_bug_read(tag: &str, listed: &str, gate_holds: bool) -> NextRelease {
    let t = Tools::new(tag);
    commit_at(
        &t,
        "2026-12-22T04:30:00+00:00",
        "Release v1.429.0",
        &[("a.txt", "a")],
    );
    tag_head(&t, "v1.429.0");
    commit_files(&t, "Later work", &[("b.txt", "b")]);
    push(&t);
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("lane-bugs.json"), listed).unwrap();
    let queues = vec![(
        "bugs",
        Listed {
            rows: vec![next_row("bug-a", "Retry backoff skips stale lock", false)],
            bad: vec![],
        },
    )];
    releases::read_next(
        &mut Kept::default(),
        &NextInputs {
            tools: t.path(),
            log: &[],
            runs: &[],
            procs: &[],
            queues: &queues,
            parked: &[],
            gate_holds,
            now: at("2026-12-22 15:00"),
        },
    )
}

#[test]
fn next_release_ends_its_wait_for_listed_bugs_12_hours_after_the_tag_or_3_under_the_gate() {
    let end = |at: &str| Some(at.parse::<jiff::Timestamp>().unwrap().as_second());
    let listed = r#"{"freeze":["bug-a"]}"#;
    assert_eq!(
        listed_bug_read("next-end", listed, false).goes_out_by,
        end("2026-12-22T16:30:00Z")
    );
    assert_eq!(
        listed_bug_read("next-end-gate", listed, true).goes_out_by,
        end("2026-12-22T07:30:00Z")
    );
    assert_eq!(
        listed_bug_read("next-end-none", r#"{"freeze":[]}"#, false).goes_out_by,
        None,
        "no listed bug, no wait"
    );
}

#[test]
fn next_release_says_the_end_of_its_wait_as_a_clock_time() {
    let now = at("2026-12-22 15:00").to_zoned(TimeZone::system());
    let said = |end: &str| {
        NextRelease {
            goes_out_by: Some(at(end).as_second()),
            ..NextRelease::default()
        }
        .wait_end_line(&now)
    };
    assert_eq!(
        said("2026-12-22 16:30").as_deref(),
        Some("The release goes out at 16:30 at the latest")
    );
    assert_eq!(
        said("2026-12-23 04:30").as_deref(),
        Some("The release goes out at 12-23 04:30 at the latest")
    );
    assert_eq!(
        said("2026-12-22 15:00").as_deref(),
        Some("The release goes out at the next look")
    );
    assert_eq!(NextRelease::default().wait_end_line(&now), None);
}

#[test]
fn next_release_suite_running_sets_suite_step_now() {
    let t = Tools::new("next-suite-running");
    commit_files(&t, "Release v1.429.0", &[("a.txt", "a")]);
    tag_head(&t, "v1.429.0");
    commit_files(
        &t,
        "Add change",
        &[(
            "CHANGELOG.md",
            "# Changelog\n\n## Unreleased\n\n### One fix\n\n- **Fixed** Done.\n",
        )],
    );
    push(&t);
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    let since = at("2026-12-14 14:55").to_string();
    std::fs::write(
        state.join("tests-job.json"),
        json!({"state": "running", "since": since}).to_string(),
    )
    .unwrap();
    let got = releases::read_next(
        &mut Kept::default(),
        &NextInputs {
            tools: t.path(),
            log: &[],
            runs: &[],
            procs: &[],
            queues: &[],
            parked: &[],
            gate_holds: false,
            now: at("2026-12-14 15:00"),
        },
    );
    assert_eq!(got.suite_running, Some(5));
    assert_eq!(got.steps(), [Seg::Done, Seg::Done, Seg::Now, Seg::Wait]);
}

#[test]
fn next_release_cutting_dmg_sets_publish_step_now() {
    let t = Tools::new("next-cutting");
    commit_files(&t, "Release v1.429.0", &[("a.txt", "a")]);
    tag_head(&t, "v1.429.0");
    commit_files(
        &t,
        "Add change",
        &[(
            "CHANGELOG.md",
            "# Changelog\n\n## Unreleased\n\n### One fix\n\n- **Fixed** Done.\n",
        )],
    );
    push(&t);
    let procs = ps_lines("200 1 04:15 bash bin/release.sh v1.429.1\n");
    let got = releases::read_next(
        &mut Kept::default(),
        &NextInputs {
            tools: t.path(),
            log: &[],
            runs: &[],
            procs: &procs,
            queues: &[],
            parked: &[],
            gate_holds: false,
            now: at("2026-12-14 15:00"),
        },
    );
    assert_eq!(got.cutting_minutes, Some(4));
    assert_eq!(got.steps(), [Seg::Done, Seg::Done, Seg::Done, Seg::Now]);
}

#[test]
fn next_release_failed_cut_sets_publish_step_held_with_log() {
    let t = Tools::new("next-failed");
    commit_files(&t, "Release v1.429.0", &[("a.txt", "a")]);
    tag_head(&t, "v1.429.0");
    commit_files(
        &t,
        "Add change",
        &[(
            "CHANGELOG.md",
            "# Changelog\n\n## Unreleased\n\n### One fix\n\n- **Fixed** Done.\n",
        )],
    );
    push(&t);
    let log = vec![
        "2026-12-14 14:50   release v1.429.1 failed (see /tmp/release-v1.429.1-failed.log)"
            .to_string(),
    ];
    let got = releases::read_next(
        &mut Kept::default(),
        &NextInputs {
            tools: t.path(),
            log: &log,
            runs: &walk(&log).runs,
            procs: &[],
            queues: &[],
            parked: &[],
            gate_holds: false,
            now: at("2026-12-14 15:00"),
        },
    );
    assert_eq!(
        got.failed_log.as_deref(),
        Some("/tmp/release-v1.429.1-failed.log")
    );
    assert_eq!(got.scan_stopped, None);
    assert_eq!(got.steps(), [Seg::Done, Seg::Done, Seg::Done, Seg::Held]);
}

#[test]
fn next_release_scan_stopped_sets_publish_step_held_with_reason_and_log() {
    let t = Tools::new("next-scan-stopped");
    commit_files(&t, "Release v1.429.0", &[("a.txt", "a")]);
    tag_head(&t, "v1.429.0");
    commit_files(
        &t,
        "Add change",
        &[(
            "CHANGELOG.md",
            "# Changelog\n\n## Unreleased\n\n### One fix\n\n- **Fixed** Done.\n",
        )],
    );
    push(&t);
    let log = vec![
        "2026-12-17 15:39   release v1.429.1 stopped by the scan of its files: STOP: leaked token (see /tmp/release-v1.429.1-failed-1539.log)"
            .to_string(),
    ];
    let got = releases::read_next(
        &mut Kept::default(),
        &NextInputs {
            tools: t.path(),
            log: &log,
            runs: &walk(&log).runs,
            procs: &[],
            queues: &[],
            parked: &[],
            gate_holds: false,
            now: at("2026-12-17 15:45"),
        },
    );
    assert_eq!(got.scan_stopped.as_deref(), Some("STOP: leaked token"));
    assert_eq!(
        got.failed_log.as_deref(),
        Some("/tmp/release-v1.429.1-failed-1539.log")
    );
    assert_eq!(got.steps(), [Seg::Done, Seg::Done, Seg::Done, Seg::Held]);
}

#[test]
fn unpushed_local_tag_does_not_bump_newest_release_newest_tag_or_read_next() {
    let t = Tools::new("unpushed-local-tag");
    commit_files(&t, "Release v1.429.0", &[("a.txt", "a")]);
    tag_head(&t, "v1.429.0");
    commit_files(
        &t,
        "Add change",
        &[(
            "CHANGELOG.md",
            "# Changelog\n\n## Unreleased\n\n### One fix\n\n- **Fixed** Done.\n",
        )],
    );
    push(&t);

    commit_files(&t, "Release v1.430.0", &[("b.txt", "b")]);
    tag_head(&t, "v1.430.0");

    let repo = t.path().parent().unwrap();
    assert_eq!(
        releases::newest_release(&mut Kept::default(), repo),
        "v1.429.0"
    );
    let got = releases::read_next(
        &mut Kept::default(),
        &NextInputs {
            tools: t.path(),
            log: &[],
            runs: &[],
            procs: &[],
            queues: &[],
            parked: &[],
            gate_holds: false,
            now: at("2026-12-20 12:00"),
        },
    );
    assert_eq!(got.latest_tag, "v1.429.0");
    assert_eq!(got.next_tag, "v1.429.1");
}

#[test]
fn next_release_cutting_keeps_cutting_version_over_bumped_changelog() {
    let t = Tools::new("cutting-keeps-version");
    commit_files(&t, "Release v1.429.0", &[("a.txt", "a")]);
    tag_head(&t, "v1.429.0");
    commit_files(
        &t,
        "Add feature",
        &[(
            "CHANGELOG.md",
            "# Changelog\n\n## Unreleased\n\n### New feature\n\n- **Added** Something.\n",
        )],
    );
    push(&t);
    let procs = ps_lines("200 1 04:15 bash bin/release.sh v1.429.1\n");
    let got = releases::read_next(
        &mut Kept::default(),
        &NextInputs {
            tools: t.path(),
            log: &[],
            runs: &[],
            procs: &procs,
            queues: &[],
            parked: &[],
            gate_holds: false,
            now: at("2026-12-20 12:00"),
        },
    );
    assert_eq!(got.next_tag, "v1.429.1");
}

#[test]
fn next_release_drops_old_scan_stop_and_failure_when_newer_cut_starts_or_resumes() {
    let t = Tools::new("next-drops-old-stop");
    commit_files(&t, "Release v1.429.0", &[("a.txt", "a")]);
    tag_head(&t, "v1.429.0");
    commit_files(
        &t,
        "Add change",
        &[(
            "CHANGELOG.md",
            "# Changelog\n\n## Unreleased\n\n### One fix\n\n- **Fixed** Done.\n",
        )],
    );
    push(&t);
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("lane-suite.json"), r#"{"freeze":["suite-a"]}"#).unwrap();
    let queues = vec![(
        "testfix",
        Listed {
            rows: vec![next_row("suite-a", "Fix red suite test", false)],
            bad: vec![],
        },
    )];
    let stops = [
        "2026-12-17 15:39   release v1.429.1 stopped by the scan of its files: STOP: leaked token (see /tmp/release-v1.429.1-failed-1539.log)",
        "2026-12-17 15:39   release v1.429.1 failed (see /tmp/release-v1.429.1-failed-1539.log)",
    ];
    let clears = [
        "2026-12-17 16:00   release suite on abc1234: the full suite on main's head",
        "2026-12-17 16:00   resuming draft release v1.429.1",
        "2026-12-17 16:00 resumed Release cut, by hand",
    ];
    for stop in stops {
        for clear in clears {
            let log = vec![stop.to_string(), clear.to_string()];
            let got = releases::read_next(
                &mut Kept::default(),
                &NextInputs {
                    tools: t.path(),
                    log: &log,
                    runs: &walk(&log).runs,
                    procs: &[],
                    queues: &queues,
                    parked: &[],
                    gate_holds: false,
                    now: at("2026-12-17 16:05"),
                },
            );
            assert_eq!(got.scan_stopped, None, "stop={stop} clear={clear}");
            assert_eq!(got.failed_log, None, "stop={stop} clear={clear}");
            assert_eq!(
                got.steps(),
                [Seg::Done, Seg::Done, Seg::Held, Seg::Wait],
                "stop={stop} clear={clear}"
            );
        }
    }
}
