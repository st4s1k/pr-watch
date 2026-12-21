use crate::common;
use common::{ago, commit_files, git, tag_head, tagged_repo, Tools, World};
use prw_dev::reader::log::PastLog;
use prw_dev::reader::procs::{panes_from_meta_kept, Proc};
use prw_dev::reader::{git_runs, Kept, Moment};
use serde_json::json;
use std::fs;
use std::process::Command;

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
    assert_eq!(PastLog { path: &path }.lines(&mut kept, "2026-10-30"), want);
    let first = kept.reads;
    assert_eq!(PastLog { path: &path }.lines(&mut kept, "2026-10-30"), want);
    assert_eq!(
        kept.reads, first,
        "nothing changed: nothing read, nothing unzipped"
    );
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
    use prw_dev::reader::quota::{self, QuotaReading};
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
