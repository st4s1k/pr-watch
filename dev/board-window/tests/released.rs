// The Released card and Notifications' news of releases and red systems, read by the window from real files in a temp tools
// folder (queue.log's lines, state/.progress-releases-2.json and .progress-boards.json) and a temp git repo with tags and
// main's commits (the read in Rust, part 11). A git call that fails or a version it cannot read is red where the row would
// be, and counted in the header.
mod common;
use common::saved;
use common::{
    ago, at, commit_at, commit_files, drawn_from, git, tag_head, texts_and_dots, Tools, WIDE,
};
use jiff::tz::TimeZone;
use prw_dev::reader::releases::{self, Made, Released};
use prw_dev::reader::systems;
use prw_dev::reader::{Kept, Moment};
use prw_dev::Board;
use serde_json::{json, Value};

const TICKETBOARD: &str = "dev/ticketboard/ticketboard/.claude-plugin/plugin.json";
/// Where the board's plugin.json was before the move to dev/ticketboard (2026-11-23)
const BEFORE_THE_MOVE: &str = "plugins/ticketboard/ticketboard/.claude-plugin/plugin.json";

/// 2026-10-31 12:00, this Mac's time
fn now() -> jiff::Zoned {
    at("2026-10-31 12:00").to_zoned(TimeZone::system())
}

/// The Released card read with these queue.log lines of 2026-10-31
fn read(t: &Tools, log: &[&str]) -> Released {
    let lines: Vec<String> = log.iter().map(|l| format!("2026-10-31 {l}")).collect();
    releases::read(&mut Kept::default(), t.path(), &lines, &now())
}

/// origin/main at the newest commit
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
    // no commit that touched only dev/, none of "Merge ", "Skills: edits" and "Release "; each cut at its first ". "
    assert_eq!(release.titles, ["Fix the pipe"]);
    assert_eq!(release.at, at("2026-10-31 10:00").as_second());
    // a tag git does not have has no subjects, and no reason: the line says it was released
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
    // both are kept in node's files, by the tag's sha and "<sha>:<kind>"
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
    // the kept ones show, even to a window that starts again: no git log for a tag or a commit it has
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
fn a_git_that_fails_is_red() {
    let t = Tools::new("gitfails");
    commit_files(&t, "First", &[("a.txt", "a")]);
    tag_head(&t, "v1.0.0");
    commit_files(&t, "Release v1.0.1", &[("b.txt", "b")]);
    tag_head(&t, "v1.0.1");
    // origin/main is not there: the boards' own releases cannot be read, PR Watch's still are
    let got = read(&t, &["10:00   released v1.0.1"]);
    assert!(got.rows.iter().any(|r| r.tag == "v1.0.1"));
    assert!(
        got.bad
            .iter()
            .any(|l| l.starts_with("Released: git log of main failed")),
        "{:?}",
        got.bad
    );
    // the header counts it and the card says it in red, with a count of what it could not read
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
    assert_eq!(red.colour, prw_dev::theme::RED);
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
        "2026-10-30 09:00 [refactor] systems 1111111: fails on windows", // over a day ago
        "2026-10-31 09:15 systems abc12345: fails on mac",               // not a sha of 7
    ]
    .iter()
    .map(|l| l.to_string())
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
    // Notifications tells one note for each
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
    // node kept "" when it could not read a version: that is no version, and the commit is read again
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
