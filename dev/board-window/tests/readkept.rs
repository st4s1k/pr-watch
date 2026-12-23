use crate::common;
use common::{ago, commit_files, git, tag_head, tagged_repo, Tools, World};
use jiff::Zoned;
use prw_dev::reader::done::{self, LaneDone};
use prw_dev::reader::log::PastLog;
use prw_dev::reader::procs::{panes_from_meta_kept, Proc};
use prw_dev::reader::quota::{self, QuotaReading};
use prw_dev::reader::sessions;
use prw_dev::reader::{git_runs, Kept, Moment, MomentEnv};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

fn put(w: &World, name: &str, text: &str) {
    fs::write(w.path().join("state").join(name), text).unwrap();
}

#[test]
fn a_file_is_read_again_only_when_it_changes() {
    let w = World::new("reader-kept");
    put(&w, "sessions.json", r#"{"bugs": {"workflows": true}}"#);
    let mut kept = Kept::default();
    let mut read = json!({});
    let home = w.path().join("home");
    let claude = home.join(".claude");
    Moment::now(w.path())
        .in_claude(&home, &claude)
        .overlay(&mut kept, &mut read);
    let first = kept.reads;
    Moment::now(w.path())
        .in_claude(&home, &claude)
        .overlay(&mut kept, &mut read);
    assert_eq!(kept.reads, first, "nothing changed: nothing read");
    put(
        &w,
        "sessions.json",
        r#"{"bugs": {"workflows": false, "x": 1}}"#,
    );
    Moment::now(w.path())
        .in_claude(&home, &claude)
        .overlay(&mut kept, &mut read);
    assert_eq!(kept.reads, first + 1);
    assert_eq!(read["settings"]["lanes"]["bugs"]["workflows"], false);
}

fn stand_ins(t: &Tools, ps: &str) -> MomentEnv {
    t.file("ps.txt", ps);
    t.file("panes.txt", "");
    MomentEnv {
        home: t.path().join("home"),
        claude: t.path().join("claude"),
        config: t.path().join("home"),
        ps: Some(t.path().join("ps.txt")),
        panes: Some(t.path().join("panes.txt")),
        now: None,
    }
}

#[test]
fn a_moment_keeps_the_users_home_apart_from_claudes_folder() {
    let t = Tools::new("moment-home-apart");
    let env = stand_ins(&t, "");
    let home = t.path().join("home");
    let claude = t.path().join("claude");
    let moment = Moment::now_from(t.path(), None, &env);
    assert_eq!(moment.home, home);
    assert_eq!(moment.claude, claude);
}

#[test]
fn a_moment_takes_its_time_and_processes_from_the_value() {
    assert!(std::env::var_os("PRW_NOW").is_none(), "PRW_NOW is set");
    assert!(std::env::var_os("PRW_PS").is_none(), "PRW_PS is set");
    let t = Tools::new("moment-from-value");
    let env = MomentEnv {
        now: Some("2026-02-02 11:00".into()),
        ..stand_ins(&t, "   42     1 01:00 /usr/bin/made-up --flag\n")
    };
    let moment = Moment::now_from(t.path(), None, &env);
    assert_eq!(
        moment.zoned.strftime("%Y-%m-%d %H:%M").to_string(),
        "2026-02-02 11:00"
    );
    assert_eq!(
        moment.table.unwrap(),
        vec![Proc {
            pid: "42".into(),
            ppid: "1".into(),
            secs: 60,
            command: "/usr/bin/made-up --flag".into(),
        }]
    );
}

fn model_cache(label: &str) -> String {
    json!({"additionalModelOptionsCache": [{"label": label, "description": format!("{label} 9.9")}]})
        .to_string()
}

#[test]
fn the_model_list_reads_claude_json_in_claudes_config_folder() {
    let t = Tools::new("moment-claude-json");
    t.file("claude/.claude.json", &model_cache("Sonnet"));
    t.file("home/.claude.json", &model_cache("Haiku"));
    let env = MomentEnv {
        config: t.path().join("claude"),
        ..stand_ins(&t, "")
    };
    let moment = Moment::now_from(t.path(), None, &env);
    assert_eq!(moment.home, t.path().join("home"));
    let mut read = json!({});
    moment.overlay(&mut Kept::default(), &mut read);
    let versions: Vec<&str> = read["settings"]["models"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["version"].as_str())
        .collect();
    assert_eq!(versions, ["Opus", "Fable", "Sonnet 9.9", "Haiku"]);
}

#[test]
fn queue_log_with_its_archive_days() {
    let w = World::new("reader-log");
    let state = w.path().join("state");
    let archive = state.join("archive");
    fs::create_dir_all(&archive).unwrap();
    fs::write(state.join("queue.log"), "today 1\r\ntoday 2\n").unwrap();
    fs::write(archive.join("queue-2026-10-29.log"), "yesterday\n").unwrap();
    fs::write(archive.join("queue-2026-10-20.log"), "too old\n").unwrap();
    fs::write(archive.join("live-2026-10-29.log"), "another log\n").unwrap();
    let zipped = archive.join("queue-2026-10-28.log");
    fs::write(&zipped, "two days ago\nsecond\n").unwrap();
    assert!(Command::new("gzip")
        .arg(&zipped)
        .status()
        .unwrap()
        .success());
    let mut kept = Kept::default();
    let path = state.join("queue.log");
    let want = ["two days ago", "second", "yesterday", "today 1", "today 2"];
    assert_eq!(
        *PastLog { path: &path }.lines(&mut kept, "2026-10-30"),
        want
    );
    let first = kept.reads;
    assert_eq!(
        *PastLog { path: &path }.lines(&mut kept, "2026-10-30"),
        want
    );
    assert_eq!(
        kept.reads, first,
        "nothing changed: nothing read, nothing unzipped"
    );
}

const DAY: &str = "2026-10-30";

fn log_days(name: &str) -> (World, PathBuf) {
    let w = World::new(name);
    let state = w.path().join("state");
    let archive = state.join("archive");
    fs::create_dir_all(&archive).unwrap();
    fs::write(archive.join("queue-2026-10-23.log"), "a week ago\n").unwrap();
    let zipped = archive.join("queue-2026-10-28.log");
    fs::write(&zipped, "two days ago\nsecond\n").unwrap();
    assert!(Command::new("gzip")
        .arg(&zipped)
        .status()
        .unwrap()
        .success());
    fs::write(archive.join("queue-2026-10-29.log"), "yesterday\r\n").unwrap();
    let path = state.join("queue.log");
    fs::write(
        &path,
        "2026-10-30 09:00 today 1\r\n2026-10-30 09:01 today 2\n",
    )
    .unwrap();
    (w, path)
}

fn append(path: &Path, text: &str) {
    fs::OpenOptions::new()
        .append(true)
        .open(path)
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
}

fn fresh(path: &Path, day: &str) -> Vec<String> {
    PastLog { path }.lines(&mut Kept::default(), day).to_vec()
}

#[test]
fn an_unchanged_queue_log_is_split_no_more() {
    let (_w, path) = log_days("log-unchanged");
    let mut kept = Kept::default();
    let first = PastLog { path: &path }.lines(&mut kept, DAY);
    let split = kept.log.split;
    let second = PastLog { path: &path }.lines(&mut kept, DAY);
    assert_eq!(kept.log.split, split, "nothing changed: nothing split");
    assert_eq!(second, first);
}

#[test]
fn a_line_added_to_today_is_the_only_one_split() {
    let (_w, path) = log_days("log-one-more");
    let mut kept = Kept::default();
    PastLog { path: &path }.lines(&mut kept, DAY);
    let split = kept.log.split;
    append(&path, "2026-10-30 09:02 today 3\n");
    let got = PastLog { path: &path }.lines(&mut kept, DAY);
    assert_eq!(kept.log.split, split + 1);
    assert_eq!(got.to_vec(), fresh(&path, DAY));
}

#[test]
fn a_line_written_in_two_halves_shows_once_whole() {
    let (_w, path) = log_days("log-halves");
    let mut kept = Kept::default();
    PastLog { path: &path }.lines(&mut kept, DAY);
    append(&path, "2026-10-30 09:02 the first ha");
    let half = PastLog { path: &path }.lines(&mut kept, DAY);
    assert_eq!(half.to_vec(), fresh(&path, DAY));
    assert_eq!(half.last().unwrap(), "2026-10-30 09:02 the first ha");
    append(&path, "lf and the rest\n");
    let whole = PastLog { path: &path }.lines(&mut kept, DAY);
    assert_eq!(whole.to_vec(), fresh(&path, DAY));
    let line = "2026-10-30 09:02 the first half and the rest";
    assert_eq!(whole.iter().filter(|l| *l == line).count(), 1);
    assert!(!whole.iter().any(|l| l.ends_with("the first ha")));
}

#[test]
fn a_shorter_today_is_read_whole_again() {
    let (_w, path) = log_days("log-shorter");
    let mut kept = Kept::default();
    PastLog { path: &path }.lines(&mut kept, DAY);
    fs::write(&path, "short\n").unwrap();
    let got = PastLog { path: &path }.lines(&mut kept, DAY);
    assert_eq!(got.to_vec(), fresh(&path, DAY));
    assert_eq!(got.last().unwrap(), "short");
}

#[test]
fn a_day_that_rotates_builds_the_past_again() {
    let (w, path) = log_days("log-rotates");
    let mut kept = Kept::default();
    let before = PastLog { path: &path }.lines(&mut kept, DAY);
    assert!(before.iter().any(|l| l == "a week ago"));
    drop(before);
    let archive = w.path().join("state/archive");
    fs::rename(&path, archive.join("queue-2026-10-30.log")).unwrap();
    fs::write(&path, "2026-10-31 00:01 a new day\n").unwrap();
    let got = PastLog { path: &path }.lines(&mut kept, "2026-10-31");
    assert_eq!(got.to_vec(), fresh(&path, "2026-10-31"));
    assert!(!got.iter().any(|l| l == "a week ago"), "8 days old: gone");
    assert_eq!(
        got.iter().map(String::as_str).collect::<Vec<_>>(),
        [
            "two days ago",
            "second",
            "yesterday",
            "2026-10-30 09:00 today 1",
            "2026-10-30 09:01 today 2",
            "2026-10-31 00:01 a new day",
        ]
    );
}

#[test]
fn any_appends_read_kept_give_what_a_fresh_read_gives() {
    let (_w, path) = log_days("log-appends");
    let mut kept = Kept::default();
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    for step in 0..200 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let piece = match seed % 6 {
            0 => format!("2026-10-30 10:00 plain {step}\n"),
            1 => format!("2026-10-30 10:01 crlf {step}\r\n"),
            2 => "\n".to_string(),
            3 => "\r\n".to_string(),
            4 => format!("2026-10-30 10:02 half {step}"),
            _ => format!(" and {step} more"),
        };
        append(&path, &piece);
        let got = PastLog { path: &path }.lines(&mut kept, DAY);
        assert_eq!(
            got.to_vec(),
            fresh(&path, DAY),
            "after step {step}: {piece:?}"
        );
    }
}

#[test]
fn the_card_keeps_the_newest_30_stamped_lines() {
    let now: Zoned = "2026-10-31T09:00:00+02:00[Europe/Athens]".parse().unwrap();
    let mut lines: Vec<String> = (0..100)
        .map(|i| format!("2026-10-31 {:02}:{:02} line {i}", 6 + i / 60, i % 60))
        .collect();
    for at in [99, 90, 81, 75, 66, 60] {
        lines.insert(at, format!("no date {at}"));
    }
    lines.push("short".into());
    let want = [
        "07:39 line 99",
        "07:38 line 98",
        "07:37 line 97",
        "07:36 line 96",
        "07:35 line 95",
        "07:34 line 94",
        "07:33 line 93",
        "07:32 line 92",
        "07:31 line 91",
        "07:30 line 90",
        "07:29 line 89",
        "07:28 line 88",
        "07:27 line 87",
        "07:26 line 86",
        "07:25 line 85",
        "07:24 line 84",
        "07:23 line 83",
        "07:22 line 82",
        "07:21 line 81",
        "07:20 line 80",
        "07:19 line 79",
        "07:18 line 78",
        "07:17 line 77",
        "07:16 line 76",
        "07:15 line 75",
        "07:14 line 74",
        "07:13 line 73",
        "07:12 line 72",
        "07:11 line 71",
        "07:10 line 70",
    ];
    assert_eq!(PastLog::card(&lines, true, &now).unwrap(), want);
}

#[test]
#[ignore = "speed, run by hand"]
fn the_queue_log_read_with_one_line_more_each_time() {
    let w = World::new("reader-log-speed");
    let state = w.path().join("state");
    let archive = state.join("archive");
    fs::create_dir_all(&archive).unwrap();
    let line = |day: u32, n: usize| format!("2026-12-{day} 10:15 {n:>6} {}\n", "x".repeat(92));
    let day_of = |day: u32, lines: usize| (0..lines).map(|n| line(day, n)).collect::<String>();
    for day in 14..=20 {
        let file = archive.join(format!("queue-2026-12-{day}.log"));
        fs::write(&file, day_of(day, 2235)).unwrap();
        if day < 20 {
            assert!(Command::new("gzip").arg(&file).status().unwrap().success());
        }
    }
    let path = state.join("queue.log");
    fs::write(&path, day_of(21, 1359)).unwrap();
    let now: Zoned = "2026-12-21T12:00:00+02:00[Europe/Athens]".parse().unwrap();
    let log = PastLog { path: &path };
    let mut kept = Kept::default();
    let warm = log.lines(&mut kept, "2026-12-21");
    let bytes: usize = warm.iter().map(|l| l.len() + 1).sum();
    eprintln!("{} lines, {bytes} bytes", warm.len());
    drop(warm);
    let mut times = Vec::new();
    for n in 0..20 {
        fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(line(21, 9000 + n).as_bytes())
            .unwrap();
        let split = kept.log.split;
        let start = Instant::now();
        let lines = log.lines(&mut kept, "2026-12-21");
        let card = PastLog::card(&lines, true, &now).unwrap();
        times.push(start.elapsed());
        assert_eq!(card.len(), 30);
        assert_eq!(kept.log.split - split, 1, "one line more: one line split");
    }
    times.sort();
    eprintln!("middle of 20 reads: {:?}", (times[9] + times[10]) / 2);
}

#[test]
fn a_warm_read_spawns_no_git_until_a_ref_moves() {
    let t = Tools::new("reader-warm");
    let first = tagged_repo(&t, ("a.txt", "First"), &[]).remove(0);
    commit_files(&t, "Release v1.2.4", &[("b.txt", "b")]);
    tag_head(&t, "v1.2.4");
    let sha = commit_files(&t, "The item", &[("c.txt", "c")]);
    let (own, other) = (&sha[..7], &first[..7]);
    for name in [
        "refs/remotes/origin/main",
        "refs/heads/queue",
        "refs/remotes/origin/queue",
    ] {
        git(
            t.path().parent().unwrap(),
            &ago(0),
            &["update-ref", name, "HEAD"],
        );
    }
    t.file(
        "state/queue.log",
        &format!(
            "2026-10-30 10:00   build session: READY {other} Other\n\
             2026-10-30 10:05   released v1.2.4\n\
             2026-10-30 10:10   {own} parses\n"
        ),
    );
    let mut kept = Kept::default();
    let mut read = || {
        let mut out = json!({});
        Moment::made_up(t.path(), t.path()).overlay(&mut kept, &mut out);
        out
    };
    read();
    let n = git_runs();
    let warm = read();
    assert_eq!(git_runs(), n, "no ref moved: no git spawned");
    assert_eq!(warm["flights"]["queue"]["Ok"]["Item"]["commit"], own);
    tag_head(&t, "v1.2.5");
    read();
    assert!(git_runs() > n, "a new tag asks git again");
}

fn made_up_read(t: &Tools, kept: &mut Kept) -> Value {
    let mut out = json!({});
    Moment::made_up(t.path(), t.path()).overlay(kept, &mut out);
    out.as_object_mut().unwrap().remove("now");
    out
}

fn read_like_a_fresh_one(t: &Tools, kept: &mut Kept) -> Value {
    let got = made_up_read(t, kept);
    assert_eq!(got, made_up_read(t, &mut Kept::default()));
    got
}

fn move_ref(t: &Tools, name: &str, to: &str) {
    let repo = t.path().parent().unwrap();
    git(repo, &ago(0), &["update-ref", name, to]);
}

fn three_hundred_items(name: &str) -> Tools {
    let t = Tools::new(name);
    let first = tagged_repo(&t, ("a.txt", "First"), &[]).remove(0);
    move_ref(&t, "refs/remotes/origin/main", &first);
    t.file("now.txt", "2026-10-30 12:00");
    t.file("state/queue.log", "2026-10-30 09:00 a line\n");
    for n in 0..300 {
        let (lane, id) = (["app", "bugs"][n % 2], format!("item-{n:03}"));
        t.item(lane, &id, json!({}));
        if n < 2 {
            let text = format!("Why: {id}.\n\nBuilt in 3 parts: (1) one; (2) two; (3) three.\n");
            t.file(&format!("queue/items/{id}.md"), &text);
        }
    }
    t
}

#[test]
fn the_text_of_an_item_is_parsed_again_only_when_it_changes_however_many_there_are() {
    let t = three_hundred_items("kept-300-items");
    let mut kept = Kept::default();
    let first = read_like_a_fresh_one(&t, &mut kept);
    let rows = |lane: &str| first["queues"][lane]["rows"].as_array().unwrap().len();
    assert_eq!((rows("queue"), rows("bugs")), (150, 150));
    let parsed = kept.parsed;
    let second = read_like_a_fresh_one(&t, &mut kept);
    assert_eq!(kept.parsed, parsed, "nothing changed: nothing parsed");
    assert_eq!(first["queues"], second["queues"]);
    t.file(
        "queue/items/item-007.md",
        "Why: other words for this one.\n",
    );
    read_like_a_fresh_one(&t, &mut kept);
    assert_eq!(kept.parsed, parsed + 1, "one text changed: one text parsed");
}

#[test]
fn the_text_of_an_item_that_left_the_queue_is_held_no_more() {
    let t = three_hundred_items("kept-item-left");
    let mut kept = Kept::default();
    made_up_read(&t, &mut kept);
    assert_eq!(kept.parts.texts(), 300);
    fs::remove_file(t.path().join("queue/app/item-000.json")).unwrap();
    read_like_a_fresh_one(&t, &mut kept);
    assert_eq!(kept.parts.texts(), 299);
}

const SUITE: &str = "2026-10-30 09:00 tests v1.2.3: the full suite, beside the builds\n";
const TESTS_JOB: &str = "  400     1    10:00 /x/release/prw-dev run tests\n";

#[test]
fn the_queue_log_is_walked_once_until_it_changes() {
    let t = Tools::new("kept-walk");
    t.file("now.txt", "2026-10-30 12:00");
    t.file("ps.txt", TESTS_JOB);
    t.file(
        "state/archive/queue-2026-10-29.log",
        "2026-10-29 09:00 yesterday\n",
    );
    t.file("state/queue.log", SUITE);
    let mut kept = Kept::default();
    let first = read_like_a_fresh_one(&t, &mut kept);
    assert_eq!(first["tests_job"]["Ok"]["state"], "Running");
    let split = kept.log.split;
    assert_eq!(read_like_a_fresh_one(&t, &mut kept), first);
    assert_eq!((kept.log.walked, kept.log.split), (1, split), "unchanged");

    let log = t.path().join("state/queue.log");
    append(&log, "2026-10-30 10:00 tests v1.2.3: passed\n");
    let passed = read_like_a_fresh_one(&t, &mut kept);
    assert_eq!(
        (kept.log.walked, kept.log.split),
        (2, split + 1),
        "one line more"
    );
    assert_ne!(passed["tests_job"], first["tests_job"]);

    t.file("state/queue.log", "2026-10-30 09:00 short\n");
    read_like_a_fresh_one(&t, &mut kept);
    assert_eq!(kept.log.walked, 3, "a shorter log");

    fs::rename(&log, t.path().join("state/archive/queue-2026-10-30.log")).unwrap();
    t.file("state/queue.log", "2026-10-31 00:01 a new day\n");
    t.file("now.txt", "2026-10-31 00:05");
    read_like_a_fresh_one(&t, &mut kept);
    assert_eq!(kept.log.walked, 4, "a day that rotates");
    read_like_a_fresh_one(&t, &mut kept);
    assert_eq!(kept.log.walked, 4);
}

struct DoneWorld {
    t: Tools,
    kept: Kept,
}

impl DoneWorld {
    fn read(&mut self) -> LaneDone {
        let app = |kept: &mut Kept| {
            let lanes = done::read(kept, self.t.path()).lanes;
            lanes
                .into_iter()
                .find(|(key, _)| *key == "queue")
                .unwrap()
                .1
        };
        let got = app(&mut self.kept);
        assert_eq!(got, app(&mut Kept::default()), "as a fresh read");
        got
    }

    fn titles(&mut self) -> Vec<String> {
        let rows = self.read().unwrap();
        rows.into_iter().map(|row| row.title).collect()
    }

    fn done(&self, title: &str, id: &str) {
        let file = format!("done/app/{id}.json");
        let queue = commit_files(&self.t, &format!("done: {title}"), &[(&file, "{}")]);
        move_ref(&self.t, "refs/heads/queue", &queue);
    }
}

#[test]
fn the_done_list_is_joined_with_main_again_only_when_a_ref_moves() {
    let t = Tools::new("kept-done");
    let first = tagged_repo(&t, ("a.txt", "First"), &[]).remove(0);
    move_ref(&t, "refs/remotes/origin/main", &first);
    let mut w = DoneWorld {
        t,
        kept: Kept::default(),
    };
    w.done("First", "first");
    assert_eq!(w.titles(), ["First"]);
    let made = w.kept.parsed;
    assert_eq!(w.titles(), ["First"]);
    assert_eq!(w.kept.parsed, made, "no ref moved: nothing made again");

    w.done("Second", "second");
    assert_eq!(w.titles(), ["First"], "Second is not on main yet");
    assert_eq!(w.kept.parsed, made + 1, "the queue branch moved");

    let main = commit_files(&w.t, "Second", &[("b.txt", "b")]);
    tag_head(&w.t, "v1.2.4");
    move_ref(&w.t, "refs/remotes/origin/main", &main);
    let mut titles = w.titles();
    titles.sort();
    assert_eq!(titles, ["First", "Second"]);
    assert_eq!(w.kept.parsed, made + 2, "main moved");

    let later = jiff::Timestamp::now() + jiff::SignedDuration::from_hours(1);
    let seen = json!({"doneSeen": later.to_string()}).to_string();
    w.t.file("state/lane-app.json", &seen);
    assert!(w.titles().is_empty(), "Mark all seen");
    assert_eq!(w.kept.parsed, made + 2, "a mark makes nothing again");
}

#[test]
fn a_done_list_that_cannot_read_main_is_an_error_until_main_reads() {
    let t = Tools::new("kept-done-no-main");
    let first = tagged_repo(&t, ("a.txt", "First"), &[]).remove(0);
    let mut w = DoneWorld {
        t,
        kept: Kept::default(),
    };
    w.done("First", "first");
    for _ in 0..2 {
        let why = w.read().unwrap_err();
        assert!(why.contains("main"), "{why}");
    }
    move_ref(&w.t, "refs/remotes/origin/main", &first);
    assert_eq!(w.titles(), ["First"]);
}

#[test]
fn the_sessions_take_the_queue_log_the_read_already_has() {
    let t = Tools::new("kept-sessions-log");
    t.file("state/archive/queue-2026-10-29.log", "yesterday\n");
    t.file("state/queue.log", "2026-10-30 09:00 today\n");
    let now: Zoned = "2026-10-30T12:00:00"
        .parse::<jiff::civil::DateTime>()
        .unwrap()
        .to_zoned(jiff::tz::TimeZone::system())
        .unwrap();
    let mut kept = Kept::default();
    let claude = t.path().join("claude");
    sessions::read_in(
        &mut kept,
        &sessions::Dirs::of(t.path(), &claude),
        &Ok(vec![]),
        &[],
        &[],
        now.timestamp(),
    );
    let split = kept.log.split;
    assert_eq!(split, 2, "one line of today, one of yesterday");
    let path = t.path().join("state/queue.log");
    let lines = PastLog { path: &path }.lines(&mut kept, DAY);
    assert_eq!(lines.len(), 2);
    assert_eq!(kept.log.split, split, "cut once for both");
}

#[test]
fn panes_from_meta_kept_skips_unchanged_meta_files() {
    let w = World::new("panes-meta-kept");
    let dir = w.path().join("sessions");
    fs::create_dir_all(&dir).unwrap();
    let meta = dir.join("pr-watch-queue.meta.json");
    fs::write(&meta, r#"{"name":"pr-watch-queue","pid":101}"#).unwrap();
    let table = vec![
        Proc {
            pid: "101".into(),
            ppid: "1".into(),
            secs: 5,
            command: "prw-dev run loop".into(),
        },
        Proc {
            pid: "202".into(),
            ppid: "1".into(),
            secs: 5,
            command: "prw-dev run loop".into(),
        },
    ];
    let mut kept = Kept::default();
    let first = panes_from_meta_kept(&mut kept, &dir, &table);
    assert_eq!(first, vec![("pr-watch-queue".into(), "101".into())]);
    let reads = kept.reads;
    let second = panes_from_meta_kept(&mut kept, &dir, &table);
    assert_eq!(second, first);
    assert_eq!(kept.reads, reads, "unchanged meta file is not re-read");
    fs::write(&meta, r#"{"name":"pr-watch-queue","pid":202,"v":1}"#).unwrap();
    let third = panes_from_meta_kept(&mut kept, &dir, &table);
    assert_eq!(third, vec![("pr-watch-queue".into(), "202".into())]);
    assert_eq!(kept.reads, reads + 1);
}

#[test]
fn the_quota_history_is_parsed_once_for_two_reads_of_an_unchanged_file() {
    let w = World::new("history-once");
    let state = w.path().join("state");
    let file = state.join(quota::HISTORY_FILE);
    let one = vec![QuotaReading {
        at: 100,
        limits: vec![],
    }];
    fs::write(&file, serde_json::to_string(&one).unwrap()).unwrap();
    let mut kept = Kept::default();
    let first = quota::read_history_kept(&mut kept, &state);
    let parsed = kept.parsed;
    let second = quota::read_history_kept(&mut kept, &state);
    assert_eq!(
        kept.parsed, parsed,
        "an unchanged history file is not parsed again"
    );
    assert_eq!(first.to_vec(), one);
    assert_eq!(second.to_vec(), one);
    let two = vec![
        QuotaReading {
            at: 100,
            limits: vec![],
        },
        QuotaReading {
            at: 200,
            limits: vec![],
        },
    ];
    fs::write(&file, serde_json::to_string(&two).unwrap()).unwrap();
    let third = quota::read_history_kept(&mut kept, &state);
    assert_eq!(
        kept.parsed,
        parsed + 1,
        "a changed history file is parsed again"
    );
    assert_eq!(third.to_vec(), two);
}

fn costs_row(n: usize, title: &str) -> Value {
    let size = ["S", "M", "L"][n % 3];
    json!({
        "source": "claude",
        "size": size,
        "kind": "feature",
        "lane": "app",
        "started": "2026-12-01T10:00:00Z",
        "shipped": "2026-12-01T12:00:00Z",
        "estimate_units": 1.25,
        "real_units": 1.5,
        "real_pct": 2.5,
        "sessions": [format!("session-{n:05}-a"), format!("session-{n:05}-b")],
        "title": title,
    })
}

fn history_row(n: usize) -> Value {
    let limit = |family: &str, span: &str| json!({"family": family, "span": span, "left": 42.5, "refill": "in 3 h"});
    json!({"at": 1_765_000_000 + n * 180, "limits": [
        limit("Claude models", "FiveHours"),
        limit("Gemini models", "Week"),
    ]})
}

fn releases_row(n: usize) -> Value {
    json!((0..12)
        .map(|k| format!("Made-up subject {k} of release {n}, a line of plain words"))
        .collect::<Vec<_>>())
}

fn big(w: &World, name: &str, size: usize, row: impl Fn(usize) -> (String, Value), list: bool) {
    let (mut rows, mut map, mut len, mut n) = (vec![], serde_json::Map::new(), 2, 0);
    while len < size {
        let (key, value) = row(n);
        len += value.to_string().len() + if list { 1 } else { key.len() + 4 };
        if list {
            rows.push(value);
        } else {
            map.insert(key, value);
        }
        n += 1;
    }
    let text = if list {
        Value::from(rows).to_string()
    } else {
        Value::Object(map).to_string()
    };
    put(w, name, &text);
}

const COSTS: &str = "item-costs.json";
const HISTORY: &str = "agy-quota-reads.json";
const RELEASES: &str = ".progress-releases-2.json";

fn three_big_files(w: &World, scale: usize) {
    let item = |n| (format!("item-{n:05}"), costs_row(n, "A made-up item title"));
    big(w, COSTS, 580_941 / scale, item, false);
    big(
        w,
        HISTORY,
        1_489_300 / scale,
        |n| (String::new(), history_row(n)),
        true,
    );
    let tag = |n| (format!("{n:040x}"), releases_row(n));
    big(w, RELEASES, 412_913 / scale, tag, false);
}

fn overlay(w: &World, kept: &mut Kept, read: &mut Value) {
    let home = w.path().join("home");
    let claude = home.join(".claude");
    Moment::now(w.path())
        .in_claude(&home, &claude)
        .overlay(kept, read);
}

#[test]
fn an_unchanged_file_is_parsed_once() {
    let w = World::new("parsed-once");
    put(&w, "one.json", r#"{"a": 1, "b": 2}"#);
    let file = w.path().join("state/one.json");
    let mut kept = Kept::default();
    let first = kept.parsed::<BTreeMap<String, u32>>(&file).unwrap();
    let second = kept.parsed::<BTreeMap<String, u32>>(&file).unwrap();
    assert!(
        Arc::ptr_eq(&first, &second),
        "the kept value is handed out again"
    );
    assert_eq!(kept.parsed, 1, "one parse for two calls");
    assert_eq!(first["b"], 2);
}

#[test]
fn a_changed_file_is_parsed_again() {
    let w = World::new("parsed-changed");
    put(&w, "one.json", "[1, 2]");
    let file = w.path().join("state/one.json");
    let mut kept = Kept::default();
    assert_eq!(*kept.parsed::<Vec<u32>>(&file).unwrap(), [1, 2]);
    put(&w, "one.json", "[1, 2, 3]");
    assert_eq!(
        *kept.parsed::<Vec<u32>>(&file).unwrap(),
        [1, 2, 3],
        "new length"
    );
    put(&w, "one.json", "[7, 8, 9]");
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert_eq!(
        *kept.parsed::<Vec<u32>>(&file).unwrap(),
        [7, 8, 9],
        "same length, new time"
    );
    assert_eq!(kept.parsed, 3);
}

#[test]
fn a_file_that_does_not_parse_is_tried_again_only_when_it_changes() {
    let w = World::new("parsed-broken");
    put(&w, "one.json", "[1, 2");
    let file = w.path().join("state/one.json");
    let mut kept = Kept::default();
    assert!(kept.parsed::<Vec<u32>>(&file).is_none());
    let tried = kept.parsed;
    assert_eq!(tried, 1, "the broken text was parsed once");
    assert!(kept.parsed::<Vec<u32>>(&file).is_none());
    assert_eq!(
        kept.parsed, tried,
        "an unchanged broken file is not parsed again"
    );
    put(&w, "one.json", "[1, 2]");
    assert_eq!(*kept.parsed::<Vec<u32>>(&file).unwrap(), [1, 2]);
}

#[test]
fn a_missing_file_comes_once_it_is_written() {
    let w = World::new("parsed-missing");
    let file = w.path().join("state/one.json");
    let mut kept = Kept::default();
    assert!(kept.parsed::<Vec<u32>>(&file).is_none());
    assert!(kept.parsed::<Vec<u32>>(&file).is_none());
    assert_eq!(kept.parsed, 0, "nothing to parse");
    put(&w, "one.json", "[5]");
    assert_eq!(*kept.parsed::<Vec<u32>>(&file).unwrap(), [5]);
    assert_eq!(kept.parsed, 1);
}

#[test]
fn the_three_big_files_are_parsed_only_when_they_change() {
    let w = World::new("big-three");
    let (mut kept, mut read) = (Kept::default(), json!({}));
    overlay(&w, &mut kept, &mut read);
    let without = kept.parsed;
    three_big_files(&w, 100);
    overlay(&w, &mut kept, &mut read);
    let first = kept.parsed;
    assert_eq!(first, without + 3, "each new file parsed once");
    overlay(&w, &mut kept, &mut read);
    assert_eq!(kept.parsed, first, "nothing changed: nothing parsed");
    let text = fs::read_to_string(w.path().join("state").join(COSTS)).unwrap();
    let mut costs: serde_json::Map<String, Value> = serde_json::from_str(&text).unwrap();
    let mut row = costs_row(7, "One more item");
    row["shipped"] = json!("2026-12-02T12:00:00Z");
    costs.insert("item-new".into(), row);
    put(&w, COSTS, &Value::Object(costs).to_string());
    overlay(&w, &mut kept, &mut read);
    assert_eq!(kept.parsed, first + 1, "only the changed file parsed again");
    let ids: Vec<&str> = read["item_history"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .flat_map(|h| h["rows"].as_array().into_iter().flatten())
        .filter_map(|r| r["id"].as_str())
        .collect();
    assert!(ids.contains(&"item-new"), "the new item is read: {ids:?}");
}

fn middle(mut times: Vec<f64>) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

#[test]
#[ignore = "speed, run by hand"]
fn an_unchanged_read_with_the_three_big_files_takes() {
    let w = World::new("big-three-speed");
    three_big_files(&w, 1);
    for name in [COSTS, HISTORY, RELEASES] {
        let size = fs::metadata(w.path().join("state").join(name))
            .unwrap()
            .len();
        println!("{name}: {size} bytes");
    }
    let (mut kept, mut read) = (Kept::default(), json!({}));
    overlay(&w, &mut kept, &mut read);
    let warm = kept.parsed;
    let mut times = vec![];
    for _ in 0..20 {
        let start = Instant::now();
        overlay(&w, &mut kept, &mut read);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    println!(
        "unchanged read: middle {:.1} ms, {} parses in 20 reads",
        middle(times),
        kept.parsed - warm
    );
    let history = quota::read_history_kept(&mut kept, &w.path().join("state"));
    let mut trip = vec![];
    for _ in 0..20 {
        let start = Instant::now();
        let r = json!({ "quota_history": json!(&*history) });
        let back = Vec::<QuotaReading>::deserialize(&r["quota_history"]).unwrap();
        trip.push(start.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(back.len(), history.len());
    }
    println!(
        "quota_history through the read's JSON: middle {:.1} ms",
        middle(trip)
    );
}

#[test]
fn kept_there_tells_missing_from_unreadable_and_recovers() {
    let w = World::new("kept-there");
    let path = w.path().join("state/sample.json");
    let mut kept = Kept::default();
    assert_eq!(kept.there(&path, "state/sample.json").unwrap(), None);

    fs::write(&path, "ok").unwrap();
    assert_eq!(
        kept.there(&path, "state/sample.json").unwrap(),
        Some("ok".into())
    );

    fs::write(&path, [0xff, 0xfe, 0xfd]).unwrap();
    let why = kept
        .there(&path, "state/sample.json")
        .unwrap_err()
        .to_string();
    assert_eq!(why, "state/sample.json cannot be read");
    let reads = kept.reads;
    assert_eq!(
        kept.there(&path, "state/sample.json")
            .unwrap_err()
            .to_string(),
        why
    );
    assert_eq!(kept.reads, reads, "unchanged unread file is not re-read");

    fs::write(&path, "good text").unwrap();
    assert_eq!(
        kept.there(&path, "state/sample.json").unwrap(),
        Some("good text".into())
    );
}

#[test]
fn fact_two_readers_name_unreadable_files_with_existing_words() {
    use prw_dev::reader::{credit, errors, items, series, usage};

    let t = Tools::new("fact-two-unread");
    let state = t.path().join("state");
    fs::create_dir_all(&state).unwrap();
    let now = prw_dev::reader::moment::local("2026-10-31T12:00:00").unwrap();

    fs::write(state.join(".progress-series"), [0xff, 0xfe]).unwrap();
    assert_eq!(
        series::read(&mut Kept::default(), t.path())
            .unwrap_err()
            .to_string(),
        "state/.progress-series cannot be read"
    );

    fs::write(state.join("errors.json"), [0xff, 0xfe]).unwrap();
    assert_eq!(
        errors::read(&mut Kept::default(), t.path(), &[], true, &now)
            .unwrap_err()
            .to_string(),
        "state/errors.json cannot be read"
    );

    fs::write(state.join("gate.json"), [0xff, 0xfe]).unwrap();
    let u = usage::read(&mut Kept::default(), t.path(), &now);
    assert_eq!(
        u.gate.bad.get("gate.json").map(String::as_str),
        Some("state/gate.json cannot be read")
    );

    fs::write(state.join("api-credit.json"), [0xff, 0xfe]).unwrap();
    assert_eq!(
        credit::read(&mut Kept::default(), &state, 0)
            .unwrap_err()
            .to_string(),
        "state/api-credit.json cannot be read"
    );

    let queue = t.path().join("queue");
    fs::create_dir_all(queue.join("app")).unwrap();
    fs::write(queue.join("app/broken.json"), [0xff, 0xfe]).unwrap();
    let listed = items::folder(&mut Kept::default(), &queue, "app");
    assert_eq!(listed.bad, ["app/broken.json: cannot read the file"]);
}
