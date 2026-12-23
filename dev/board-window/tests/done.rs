use crate::common;
use common::saved;
use common::{ago, drawn_from, git, WIDE};
use egui_kittest::kittest::Queryable;
use prw_dev::reader::done::{read, DoneRow, LaneDone};
use prw_dev::reader::items::Priority;
use prw_dev::reader::{Kept, Moment};
use prw_dev::Board;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const DAY: i64 = 24 * 60;

struct Repo {
    dir: PathBuf,
    a: String,
    b: String,
}

impl Repo {
    fn new(name: &str) -> Repo {
        let dir =
            std::env::temp_dir().join(format!("board-window-done-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev/state")).unwrap();
        git(&dir, &ago(0), &["init", "-q", "-b", "main"]);
        let commit = |file: &str, message: &str, minutes: i64| {
            fs::write(dir.join(file), message).unwrap();
            git(&dir, &ago(minutes), &["add", file]);
            git(&dir, &ago(minutes), &["commit", "-q", "-m", message]);
            git(&dir, &ago(0), &["rev-parse", "HEAD"])
        };
        let a = commit("a.txt", "A item\n\nSonar: 2 fixed", 10 * DAY + 120);
        commit("release.txt", "Release v1.0.0", 10 * DAY + 60);
        git(&dir, &ago(0), &["tag", "v1.0.0"]);
        let b = commit("b.txt", "B item", 2 * DAY);
        git(&dir, &ago(0), &["checkout", "-q", "--orphan", "queue"]);
        git(&dir, &ago(0), &["rm", "-rf", "-q", "."]);
        git(
            &dir,
            &ago(0),
            &["update-ref", "refs/remotes/origin/main", "refs/heads/main"],
        );
        Repo { dir, a, b }
    }

    fn tools(&self) -> PathBuf {
        self.dir.join("dev")
    }

    fn queue(&self, subject: &str, files: &[(&str, &str)], minutes: i64) {
        for (path, text) in files {
            let at = self.dir.join(path);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, text).unwrap();
            git(&self.dir, &ago(0), &["add", path]);
        }
        git(&self.dir, &ago(minutes), &["commit", "-q", "-m", subject]);
        git(
            &self.dir,
            &ago(0),
            &[
                "update-ref",
                "refs/remotes/origin/queue",
                "refs/heads/queue",
            ],
        );
    }

    fn done(&self, lane: &str, id: &str, title: &str, sha: &str, minutes: i64) {
        let path = format!("done/{lane}/{id}.json");
        self.queue(
            &format!("done: {title} ({})", &sha[..7]),
            &[(&path, "{}")],
            minutes,
        );
    }

    fn rows(&self, lane: &str) -> Vec<DoneRow> {
        match self.lane(lane) {
            Ok(rows) => rows,
            Err(why) => panic!("{lane}: {why}"),
        }
    }

    fn lane(&self, lane: &str) -> LaneDone {
        let all = read(&mut Kept::default(), &self.tools()).lanes;
        all.into_iter().find(|(key, _)| *key == lane).unwrap().1
    }

    fn shown(&self, rev: &str) -> String {
        let said = git(&self.dir, &ago(0), &["log", "-1", "--format=%cI", rev]);
        said.parse::<jiff::Timestamp>()
            .unwrap()
            .to_zoned(jiff::tz::TimeZone::system())
            .strftime("%m-%d %H:%M")
            .to_string()
    }

    fn press(&self, file: &str, time: &str) {
        fs::write(
            self.tools().join("state").join(file),
            json!({ "doneSeen": time }).to_string(),
        )
        .unwrap();
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn titles(rows: &[DoneRow]) -> Vec<&str> {
    rows.iter().map(|r| r.title.as_str()).collect()
}

#[test]
fn tools_done_and_part_commits_both_show() {
    let r = Repo::new("both");
    let a7 = r.a[..7].to_string();
    fs::create_dir_all(r.tools().join("queue/items")).unwrap();
    fs::write(r.tools().join("queue/items/x.md"), "Why: x.\n").unwrap();
    r.queue(
        &format!("done: X ({a7})"),
        &[("done/tools/x.json", "{\"content\": [\"items/x.md\"]}")],
        30,
    );
    r.queue(&format!("part: Y ({a7})"), &[("tools/y.json", "{}")], 10);
    fs::create_dir_all(r.tools().join("queue/done/tools")).unwrap();
    fs::write(
        r.tools().join("queue/done/tools/x.json"),
        "{\"content\": [\"items/x.md\"]}",
    )
    .unwrap();
    let rows = r.rows("tools");
    assert_eq!(titles(&rows), ["Y", "X"], "newest first");
    assert_eq!(rows[1].sha, a7);
    assert_eq!(rows[1].md, "Why: x.");
    assert_eq!(rows[0].md, "");
    assert_eq!(rows[0].day.len(), "10-24 15:30".len());
}

#[test]
fn never_pressed_keeps_yesterdays_items() {
    let r = Repo::new("yesterday");
    r.done("tools", "old", "Made yesterday", &r.a, DAY + 10);
    assert_eq!(titles(&r.rows("tools")), ["Made yesterday"]);
}

#[test]
fn an_app_lane_keeps_an_item_older_than_five_days() {
    let r = Repo::new("old");
    r.done("app", "a", "Item A", &r.a, 10 * DAY);
    let rows = r.rows("queue");
    assert_eq!(titles(&rows), ["Item A"]);
}

#[test]
fn a_push_that_changed_the_sha_is_found_by_its_title() {
    let r = Repo::new("rebased");
    r.queue(
        "done: A item (1234567)",
        &[("done/app/a.json", "{}")],
        10 * DAY,
    );
    let rows = r.rows("queue");
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].sha,
        r.a[..7],
        "main's commit is the one shown: {rows:?}"
    );
}

#[test]
fn a_part_commit_with_no_sha_is_ignored_and_one_with_a_sha_shows() {
    let r = Repo::new("part-needs-sha");
    r.queue("part: A item", &[("app/b.json", "{}")], 10 * DAY);
    assert_eq!(
        titles(&r.rows("queue")),
        [""; 0],
        "sha-less part commit stays hidden"
    );
    assert_eq!(titles(&r.rows("tools")), [""; 0]);
    let a7 = r.a[..7].to_string();
    r.queue(
        &format!("part: A item ({a7})"),
        &[("app/b.json", "{\"built\": true}")],
        10 * DAY,
    );
    let rows = r.rows("queue");
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].sha,
        r.a[..7],
        "main's commit is the one shown: {rows:?}"
    );
}

#[test]
fn one_push_is_one_row_though_the_queue_branch_names_it_three_times() {
    let r = Repo::new("thrice");
    let a7 = r.a[..7].to_string();
    r.queue(
        &format!("part: A item ({a7})"),
        &[("app/a.json", "{}")],
        10 * DAY + 300,
    );
    r.queue(
        &format!("part: A item ({a7})"),
        &[("app/a.json", "{\"again\": true}")],
        10 * DAY + 299,
    );
    r.done("app", "a", "A item", &r.a, 10 * DAY);
    let rows = r.rows("queue");
    assert_eq!(titles(&rows), ["A item"], "{rows:?}");
    assert_eq!(rows[0].sha, r.a[..7]);
    assert_eq!(
        rows[0].day,
        r.shown(&r.a),
        "the time the commit reached main, not of the done mark or the release"
    );
}

#[test]
fn parts_that_each_name_their_own_push_are_a_row_each() {
    let r = Repo::new("own-pushes");
    let (a7, b7) = (r.a[..7].to_string(), r.b[..7].to_string());
    r.queue(&format!("part: X ({a7})"), &[("tools/x.json", "{}")], 30);
    r.queue(
        &format!("part: X ({b7})"),
        &[("tools/x.json", "{\"two\": true}")],
        20,
    );
    r.queue("done: X (1234567)", &[("done/tools/x.json", "{}")], 10);
    let rows = r.rows("tools");
    let shas: Vec<&str> = rows.iter().map(|x| x.sha.as_str()).collect();
    assert_eq!(
        shas,
        ["1234567", b7.as_str(), a7.as_str()],
        "newest first: {rows:?}"
    );
}

#[test]
fn an_app_commit_after_the_last_release_waits() {
    let r = Repo::new("waits");
    r.done("bugs", "b", "Item B", &r.b, DAY);
    r.done("bugs", "a", "Item A", &r.a, 10 * DAY);
    assert_eq!(titles(&r.rows("bugs")), ["Item A"]);
}

#[test]
fn one_press_empties_that_lane_only() {
    let r = Repo::new("press");
    r.done("tools", "t", "Tools item", &r.a, 5);
    r.done("bugs", "a", "Bugs item", &r.a, 10 * DAY);
    assert_eq!(r.rows("tools").len(), 1);
    r.press("lane-tools.json", &ago(0)[..19]);
    assert_eq!(r.rows("tools"), []);
    assert_eq!(titles(&r.rows("bugs")), ["Bugs item"]);
    r.done("tools", "u", "Next item", &r.a, -1);
    assert_eq!(titles(&r.rows("tools")), ["Next item"]);
}

#[test]
fn a_mark_that_does_not_read_is_red() {
    let r = Repo::new("mark");
    r.done("tools", "t", "Tools item", &r.a, 5);
    r.press("lane-tools.json", "yesterday");
    let why = r.lane("tools").unwrap_err();
    assert!(
        why.contains("Mark all seen's time does not read") && why.contains("yesterday"),
        "{why}"
    );
    assert!(r.lane("bugs").is_ok());
}

#[test]
fn the_item_in_flight_that_is_live_is_not_in_done() {
    let r = Repo::new("live");
    r.done("tools", "t", "Going live.", &r.a, 5);
    fs::write(
        r.tools().join("state/standing-tools.json"),
        json!({"version": 1, "lane": "tools", "worker": "tools", "item": "Going live", "stage": "live", "since": 1, "pid": 0, "at": 1}).to_string(),
    )
    .unwrap();
    assert_eq!(r.rows("tools"), []);
}

#[test]
fn a_failed_git_read_shows_red_and_counts() {
    let dir = std::env::temp_dir().join(format!("board-window-done-nogit-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("dev/state")).unwrap();
    let tools = dir.join("dev");
    let all = read(&mut Kept::default(), &tools).lanes;
    assert_eq!(all.len(), 5);
    assert!(all.iter().all(|(_, d)| d.is_err()));
    let mut made = json!({});
    Moment::now(&tools).overlay(&mut Kept::default(), &mut made);
    let unread: Vec<&Value> = made["unread"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x.as_str().unwrap().contains("Done"))
        .collect();
    assert_eq!(unread.len(), 5);
    let mut r: Value = saved();
    r["done"] = made["done"].clone();
    r["unread"] = json!(unread);
    let mut h = drawn_from(Board::new(r), WIDE);
    common::fold(&mut h, "Tools");
    for lane in ["FEATURES", "BUGS", "TESTS", "TOOLS", "REFACTOR"] {
        common::card(&h, &format!("{lane} DONE"));
    }
    let n = h
        .query_all_by_label_contains("git log of the queue branch failed")
        .count();
    assert_eq!(n, 5, "each lane says why");
    assert_eq!(common::read_row(&mut h), "5 read problems");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_done_item_shows_its_size_and_its_high_mark_and_one_with_neither_shows_blank() {
    let r = Repo::new("size-high");
    let a7 = r.a[..7].to_string();
    r.queue(
        &format!("done: Big ({a7})"),
        &[("done/tools/big.json", "{}")],
        30,
    );
    r.queue(
        &format!("done: Plain ({a7})"),
        &[("done/tools/plain.json", "{}")],
        20,
    );
    fs::create_dir_all(r.tools().join("queue/done/tools")).unwrap();
    fs::write(
        r.tools().join("queue/done/tools/big.json"),
        "{\"size\": \"M\", \"vip\": true, \"content\": []}",
    )
    .unwrap();
    fs::write(
        r.tools().join("queue/done/tools/plain.json"),
        "{\"content\": []}",
    )
    .unwrap();
    let rows = r.rows("tools");
    assert_eq!(
        (rows[1].size.as_str(), rows[1].priority),
        ("M", Priority::High)
    );
    assert_eq!(
        (rows[0].size.as_str(), rows[0].priority),
        ("", Priority::Medium)
    );
}

#[test]
fn a_shipped_item_gone_from_the_disk_is_read_from_its_done_commit() {
    let r = Repo::new("shipped");
    let a7 = r.a[..7].to_string();
    let item = "{\"size\": \"L\", \"vip\": true, \"content\": [\"items/x.md\"]}";
    r.queue(
        &format!("done: X ({a7})"),
        &[("done/tools/x.json", item), ("items/x.md", "Why: x.\n")],
        30,
    );
    git(
        &r.dir,
        &ago(5),
        &["rm", "-q", "done/tools/x.json", "items/x.md"],
    );
    git(&r.dir, &ago(5), &["commit", "-q", "-m", "shipped: X"]);
    git(
        &r.dir,
        &ago(0),
        &[
            "update-ref",
            "refs/remotes/origin/queue",
            "refs/heads/queue",
        ],
    );
    let rows = r.rows("tools");
    assert_eq!(titles(&rows), ["X"], "the shipped commit is no row");
    assert_eq!(
        (rows[0].size.as_str(), rows[0].priority, rows[0].md.as_str()),
        ("L", Priority::High, "Why: x.")
    );
    let b7 = r.b[..7].to_string();
    let new_item = "{\"id\":\"y\",\"size\":\"M\"}";
    r.queue(
        &format!("done: Y ({b7})"),
        &[
            ("done/tools/y.json", new_item),
            ("items/y.md", "Why: y by id.\n"),
        ],
        10,
    );
    git(
        &r.dir,
        &ago(3),
        &["rm", "-q", "done/tools/y.json", "items/y.md"],
    );
    git(&r.dir, &ago(3), &["commit", "-q", "-m", "shipped: Y"]);
    git(
        &r.dir,
        &ago(0),
        &[
            "update-ref",
            "refs/remotes/origin/queue",
            "refs/heads/queue",
        ],
    );
    let rows = r.rows("tools");
    let y = rows.iter().find(|row| row.title == "Y").unwrap();
    assert_eq!((y.size.as_str(), y.md.as_str()), ("M", "Why: y by id."));
}

#[test]
fn a_read_with_unchanged_refs_spawns_no_git() {
    let r = Repo::new("nogit");
    let b7 = r.b[..7].to_string();
    r.done("tools", "x", "X", &r.a, 30);
    r.done("app", "y", "Y", &r.b, 20);
    let mut kept = Kept::default();
    let before = prw_dev::reader::git_runs();
    let first = read(&mut kept, &r.tools()).lanes;
    let n = prw_dev::reader::git_runs();
    assert_eq!(
        n - before,
        4,
        "one queue log for all five lanes, merged release tags, main's log and x's show"
    );
    let again = read(&mut kept, &r.tools()).lanes;
    assert_eq!(
        prw_dev::reader::git_runs(),
        n,
        "no ref moved: no git spawned"
    );
    assert_eq!(format!("{first:?}"), format!("{again:?}"));
    r.done("tools", "z", "Z", &r.b, 10);
    let last = read(&mut kept, &r.tools()).lanes;
    assert_eq!(
        prw_dev::reader::git_runs() - n,
        2,
        "one queue log for all five lanes and z's show"
    );
    let tools = last
        .into_iter()
        .find(|(k, _)| *k == "tools")
        .unwrap()
        .1
        .unwrap();
    assert!(titles(&tools).contains(&"Z"), "{b7}");
}

fn import(dir: &Path, stream: &str) {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["fast-import", "--quiet", "--force"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
}

fn many(branch: &str, from: &str, commits: &[(String, String)]) -> String {
    let at = jiff::Timestamp::now().as_second() - 600;
    let mut out = String::new();
    for (n, (subject, file)) in commits.iter().enumerate() {
        writeln!(
            out,
            "commit refs/heads/{branch}\ncommitter t <t@t> {at} +0000\ndata {}\n{subject}",
            subject.len()
        )
        .unwrap();
        if n == 0 && !from.is_empty() {
            writeln!(out, "from {from}").unwrap();
        }
        if !file.is_empty() {
            writeln!(out, "M 100644 inline {file}\ndata 2\n{{}}").unwrap();
        }
    }
    out
}

#[test]
fn many_done_titles_are_matched_again_only_when_a_ref_moves() {
    let r = Repo::new("many");
    let main: Vec<_> = (0..120)
        .map(|n| (format!("Item {n}"), String::new()))
        .collect();
    let done: Vec<_> = (0..120)
        .map(|n| (format!("done: Item {n}"), format!("done/app/{n}.json")))
        .collect();
    import(&r.dir, &many("main", &r.b, &main));
    git(&r.dir, &ago(0), &["tag", "v1.0.1", "main"]);
    git(
        &r.dir,
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "refs/heads/main"],
    );
    import(&r.dir, &many("queue", "", &done));
    git(
        &r.dir,
        &ago(0),
        &[
            "update-ref",
            "refs/remotes/origin/queue",
            "refs/heads/queue",
        ],
    );
    let mut kept = Kept::default();
    read(&mut kept, &r.tools());
    let before = prw_dev::reader::plain_calls();
    let lanes = read(&mut kept, &r.tools()).lanes;
    let calls = prw_dev::reader::plain_calls() - before;
    let app = lanes.into_iter().find(|(k, _)| *k == "queue").unwrap().1;
    assert_eq!(app.unwrap().len(), 120);
    assert_eq!(calls, 0, "no ref moved: no title is made plain again");
}

#[test]
fn reads_queue_commits_from_private_queue_remote_without_origin_queue() {
    let r = Repo::new("queue-remote");
    let a7 = r.a[..7].to_string();
    r.done("app", "older", "Older item", &r.a, 10 * DAY);
    r.done("app", "from-queue", "From queue", &r.a, 10 * DAY - 5);
    git(
        &r.dir,
        &ago(0),
        &["update-ref", "-d", "refs/remotes/origin/queue"],
    );
    git(
        &r.dir,
        &ago(0),
        &["update-ref", "refs/remotes/queue/queue", "refs/heads/queue"],
    );
    git(&r.dir, &ago(0), &["reset", "--hard", "HEAD~1"]);
    let rows = r.rows("queue");
    assert_eq!(titles(&rows), ["From queue", "Older item"]);
    assert_eq!(rows[0].sha, a7);
}

#[test]
fn done_counts_items_released_by_a_merged_second_parent_tag() {
    let r = Repo::new("merged-tag");
    git(&r.dir, &ago(0), &["checkout", "-q", "main"]);
    git(&r.dir, &ago(0), &["checkout", "-q", "-b", "release"]);
    fs::write(r.dir.join("rel2.txt"), "Release v1.1.0").unwrap();
    git(&r.dir, &ago(DAY), &["add", "rel2.txt"]);
    git(&r.dir, &ago(DAY), &["commit", "-q", "-m", "Release v1.1.0"]);
    git(&r.dir, &ago(0), &["tag", "v1.1.0"]);
    git(&r.dir, &ago(0), &["checkout", "-q", "main"]);
    fs::write(r.dir.join("c.txt"), "C item").unwrap();
    git(&r.dir, &ago(DAY / 2), &["add", "c.txt"]);
    git(&r.dir, &ago(DAY / 2), &["commit", "-q", "-m", "C item"]);
    let c = git(&r.dir, &ago(0), &["rev-parse", "HEAD"]);
    git(
        &r.dir,
        &ago(DAY / 4),
        &["merge", "-q", "--no-ff", "release", "-m", "merge release"],
    );
    git(
        &r.dir,
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "refs/heads/main"],
    );
    git(&r.dir, &ago(0), &["checkout", "-q", "--orphan", "queue"]);
    git(&r.dir, &ago(0), &["rm", "-rf", "-q", "."]);
    r.done("app", "b", "Item B", &r.b, 2 * DAY);
    r.done("app", "c", "Item C", &c, DAY / 2);
    assert_eq!(titles(&r.rows("queue")), ["Item B"]);
}

#[test]
fn done_picks_highest_version_tag_over_later_dated_older_tag() {
    let r = Repo::new("version-order");
    git(&r.dir, &ago(0), &["checkout", "-q", "main"]);
    fs::write(r.dir.join("older.txt"), "Older release").unwrap();
    git(&r.dir, &ago(10), &["add", "older.txt"]);
    git(&r.dir, &ago(10), &["commit", "-q", "-m", "Older release"]);
    git(&r.dir, &ago(10), &["tag", "v1.0.1"]);
    fs::write(r.dir.join("d.txt"), "D item").unwrap();
    git(&r.dir, &ago(DAY), &["add", "d.txt"]);
    git(&r.dir, &ago(DAY), &["commit", "-q", "-m", "D item"]);
    let d = git(&r.dir, &ago(0), &["rev-parse", "HEAD"]);
    git(&r.dir, &ago(DAY), &["tag", "v1.1.0"]);
    git(
        &r.dir,
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "refs/heads/main"],
    );
    git(&r.dir, &ago(0), &["checkout", "-q", "--orphan", "queue"]);
    git(&r.dir, &ago(0), &["rm", "-rf", "-q", "."]);
    r.done("app", "d", "Item D", &d, DAY);
    assert_eq!(titles(&r.rows("queue")), ["Item D"]);
}

#[test]
fn an_unreadable_lane_mark_file_is_red_not_none() {
    let r = Repo::new("mark-unread");
    r.done("app", "a", "Item A", &r.a, 10 * DAY);
    assert_eq!(titles(&r.rows("queue")), ["Item A"]);
    fs::write(r.tools().join("state/lane-app.json"), [0xff, 0xfe]).unwrap();
    let why = r.lane("queue").unwrap_err();
    assert_eq!(why, "state/lane-app.json cannot be read");
}
