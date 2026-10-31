// The Rust reader (src/reader/) and today's TypeScript reader (devboard/progress.mjs, run by node on a copy of its
// files) give the same board data on three made-up state folders: a normal day, the network red with marks waiting, and
// a runner paused with the Stop pressed, in the new file names and the old. And a file is read again only when it
// changes. No real state, no window.
mod common;
use board_window::reader::log::past_lines;
use board_window::reader::holds::{By, Holds, How, Pause, Stop};
use board_window::reader::settings::{LaneSet, Source, Stage};
use board_window::reader::usage::Usage;
use board_window::reader::{doctors, overlay, overlay_in, watchdog, Kept};
use common::World;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

fn put(w: &World, name: &str, text: &str) {
    fs::write(w.path().join("state").join(name), text).unwrap();
}

fn now() -> String {
    jiff::Zoned::now().strftime("%Y-%m-%dT%H:%M:%S").to_string()
}

/// What node's reader says of the folder: its own copy of the reader beside the state
fn node(w: &World) -> Value {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../devboard");
    let to = w.path().join("devboard");
    fs::create_dir_all(&to).unwrap();
    let copy = Command::new("cp")
        .arg("-R")
        .arg(from.join("hooks"))
        .arg(from.join("progress.mjs"))
        .arg(&to)
        .status()
        .unwrap();
    assert!(copy.success());
    let out = Command::new("node")
        .arg(to.join("progress.mjs"))
        .args(["--json", "--peek", "--kept"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "node: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

/// Node's pause, lane_pauses, pause_at and stop as the typed Holds
fn holds_of(want: &Value) -> Holds {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let map = |v: &Value| -> BTreeMap<String, Value> { v.as_object().cloned().unwrap_or_default().into_iter().collect() };
    Holds {
        pause: want["pause"].as_object().map(|p| Pause {
            by: if p["by"] == "you" { By::You } else { By::Network },
            since: Ok(text(&p["since"])),
            waiting_for: p["waiting_for"].as_array().into_iter().flatten().map(text).collect(),
        }),
        lanes: map(&want["lane_pauses"]).into_iter().map(|(k, v)| (k, Ok(text(&v)))).collect(),
        here: map(&want["pause_at"]).into_iter().map(|(k, v)| (k, text(&v))).collect(),
        bad: vec![],
        off: vec![], // node does not make them for the window
        stops: BTreeMap::new(), // node does not make them for the window
        stop: want["stop"].as_object().map(|s| Stop {
            how: if s["how"] == "after" { How::After } else { How::Now },
            since: text(&s["since"]),
            waits: text(&s["waits"]),
            ended: text(&s["ended"]),
        }),
    }
}

/// Node's settings as the typed lanes
fn lanes_of(want: &Value) -> BTreeMap<String, LaneSet> {
    let text = |v: &Value| Ok(v.as_str().unwrap_or("").to_string());
    let stage = |v: &Value| Stage { model: text(&v["model"]), effort: text(&v["effort"]) };
    let source = |v: &Value| match v.as_str() {
        Some("subscription") => Ok(Source::Subscription),
        Some("antigravity") => Ok(Source::Antigravity),
        _ => Ok(Source::Api),
    };
    let lanes = want["settings"].as_object().unwrap();
    lanes
        .iter()
        .map(|(k, v)| (k.clone(), LaneSet { plan: stage(&v["plan"]), build: stage(&v["build"]), workflows: v["workflows"] == true, source: source(&v["source"]) }))
        .collect()
}

fn agree(w: &World) -> Value {
    let want = node(w);
    let mut got = json!({"runner": {"state": "stopped"}});
    overlay(&mut Kept::default(), w.path(), &mut got);
    let holds: Holds = serde_json::from_value(got["holds"].clone()).unwrap();
    assert_eq!(holds, holds_of(&want), "holds");
    let settings: board_window::reader::settings::Settings = serde_json::from_value(got["settings"].clone()).unwrap();
    assert_eq!(settings.lanes, lanes_of(&want), "settings");
    want
}

#[test]
fn a_normal_day() {
    let w = World::new("reader-normal");
    put(
        &w,
        "health.json",
        &json!({"green": true, "at": now(), "failing": [], "red_since": null}).to_string(),
    );
    put(
        &w,
        "sessions.json",
        r#"{"": {"model": "sonnet", "effort": "high", "workflows": false}, "tools": {"plan": {"model": "opus", "effort": "max"}, "build": {"model": "fable", "effort": "high"}, "workflows": true, "cloud": true}, "testfix": {"load": 200}}"#,
    );
    agree(&w);
}

#[test]
fn the_network_red_and_marks_waiting() {
    let w = World::new("reader-red");
    put(&w, "health.json", &json!({"green": false, "at": now(), "failing": ["GitHub", "Claude login"], "red_since": "2026-10-30T06:10:00"}).to_string());
    put(
        &w,
        "lane-bugs.json",
        r#"{"pause-here": "Fix the thing", "seen": "x"}"#,
    );
    put(&w, "PAUSE-AT-tools", "Old mark\n");
    let said = agree(&w);
    assert_eq!(said["pause"]["by"], "network");
    assert_eq!(said["pause_at"]["bugs"], "Fix the thing");
}

#[test]
fn a_paused_runner_and_a_stop_in_the_new_and_the_old_names() {
    let w = World::new("reader-paused");
    put(
        &w,
        "holds.json",
        r#"{"paused": {"bugs": "2026-10-30T05:30:00", "all": "2026-10-30T04:00:00"}}"#,
    );
    put(&w, "PAUSED-testfix", "2026-10-30T05:40:00\n");
    put(&w, "PAUSED-tests", "");
    put(
        &w,
        "STOPPED",
        "2026-10-30T06:17 after\nwaits: bugs\nwaits: the tests job\n",
    );
    put(
        &w,
        "sessions.json",
        r#"{"bugs": {"model": "default", "effort": "low", "cloud": true}, "tools": {"source": "cloud"}}"#,
    );
    let said = agree(&w);
    assert_eq!(said["settings"]["bugs"]["source"], "subscription"); // the old cloud: true, the cloud left the sources
    assert_eq!(said["settings"]["tools"]["source"], "subscription"); // a stored "cloud" the same
    assert_eq!(said["stop"]["how"], "after");
    assert_eq!(said["lane_pauses"]["testfix"], "05:40");
    put(&w, ".lane-ids", "x");
    put(&w, "PAUSED-tests", "2026-10-30T05:41:00");
    put(&w, "PAUSED-tools", "2026-10-30T05:42:00");
    put(
        &w,
        "STOPPED",
        "2026-10-30T06:17 now\nended 2026-10-30T06:30\n",
    );
    put(&w, "lane-queue.json", r#"{"pause-here": "old name"}"#);
    put(&w, "lane-app.json", r#"{"pause-here": "new name"}"#);
    agree(&w);
}

#[test]
fn a_file_is_read_again_only_when_it_changes() {
    let w = World::new("reader-kept");
    put(&w, "sessions.json", r#"{"bugs": {"workflows": true}}"#);
    let mut kept = Kept::default();
    let mut read = json!({});
    let home = w.path().join("home"); // not the real one: Claude Code may write its .claude.json any time
    let claude = home.join(".claude");
    overlay_in(&mut kept, w.path(), &home, &claude, &mut read);
    let first = kept.reads;
    overlay_in(&mut kept, w.path(), &home, &claude, &mut read);
    assert_eq!(kept.reads, first, "nothing changed: nothing read");
    put(
        &w,
        "sessions.json",
        r#"{"bugs": {"workflows": false, "x": 1}}"#,
    );
    overlay_in(&mut kept, w.path(), &home, &claude, &mut read);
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
    assert_eq!(past_lines(&mut kept, &path, "2026-10-30"), want);
    let first = kept.reads;
    assert_eq!(past_lines(&mut kept, &path, "2026-10-30"), want);
    assert_eq!(
        kept.reads, first,
        "nothing changed: nothing read, nothing unzipped"
    );
}

#[test]
fn the_usage_fields_files_alone_give() {
    let w = World::new("reader-usage");
    put(&w, ".progress-usage", "x\n40 % of this 5 h window (resets 14:00), 62 % of the week (resets Mon 09:00), 62.4 % with this Mac's use since it reached 60 %; calendar 55 %, 7 points ahead; no pause from Tue 09:00; on pace again about Wed 10:30 ≈\n");
    put(
        &w,
        "gate.json",
        r#"{"points": 12.5, "gap": 3, "resume": false}"#,
    );
    put(
        &w,
        "gate-held.json",
        r#"{"week_reset": "2999-01-01T00:00:00"}"#,
    );
    fs::create_dir_all(w.path().join("usage")).unwrap();
    fs::write(
        w.path().join("usage/usage-calibration.json"),
        r#"{"week_per_pct": 2500000, "window_per_pct": 0}"#,
    )
    .unwrap();
    let want = node(&w);
    assert!(want["usage"].is_object(), "node gave a usage");
    let mut got = json!({"runner": {"state": "stopped"}});
    overlay(&mut Kept::default(), w.path(), &mut got);
    let u: Usage = serde_json::from_value(got["usage"].clone()).unwrap();
    let line = u.line().expect("the usage line");
    let number = |n: Option<f64>| n.map_or(Value::Null, |n| json!(n));
    // the typed fields against node's, field by field
    for (field, typed) in [
        ("gate_points", json!(u.gate.points)),
        ("gate_gap", json!(u.gate.gap)),
        ("gate_resume", json!(u.gate.resume)),
        ("gate_held", json!(u.held)),
        ("week_unit", number(u.week_unit)),
        ("window_unit", number(u.window_unit)),
        ("window", json!(line.window)),
        ("window_resets", json!(line.window_resets)),
        ("week", json!(line.week)),
        ("week_resets", json!(line.week_resets)),
        ("calendar", number(line.calendar)),
        ("pace", json!(line.pace)),
        ("gate_back", json!(line.back)),
        ("gate_opens", json!(line.opens)),
        ("gate_free", json!(line.free)),
        ("estimated", json!(line.estimated)),
        ("week_used", number(line.week_used)),
    ] {
        let node = want["usage"].get(field).unwrap_or(&Value::Null);
        match (typed.as_f64(), node.as_f64()) {
            (Some(a), Some(b)) => assert_eq!(a, b, "{field}"), // 3 and 3.0 are the same number
            _ => assert_eq!(typed, *node, "{field}"),
        }
    }
    assert!(u.held);
}

#[test]
fn the_process_table_and_its_trees() {
    use board_window::reader::procs::{etime_secs, labels, ps_lines, ship_run, under, under_job};
    let table = ps_lines(
        "    1     0  5-01:02:03 /sbin/launchd\n  10     1    01:00:05 run-queue.sh tests\n  11    10       00:30 bash tests/run.sh\n  20     1       10:00 claude -p go\n  21    20       10:00 node cli.mjs live /a/b.txt build\n  30    20       00:09 node cli.mjs ship abc1234 now\n",
    );
    assert_eq!(table.len(), 6);
    assert_eq!(table[0].secs, 5 * 86400 + 3723);
    assert_eq!(table[2].command, "bash tests/run.sh");
    assert_eq!(etime_secs("12"), 12);
    assert_eq!(etime_secs("3:04"), 184);
    let tree = under(&table, vec!["20".into()]);
    assert_eq!(tree.len(), 3);
    assert!(under_job("11", &table) && !under_job("20", &table));
    assert_eq!(labels(&table)["20"], "build");
    assert_eq!(
        ship_run(&table, &tree),
        Some(("abc1234".into(), 9, "30".into()))
    );
}

#[test]
fn what_builds_pushes_and_releases_take() {
    use board_window::reader::ship::{build_minutes, built_waiting, medians};
    let log: Vec<String> = [
        "2026-10-07 14:00  start: a",
        "2026-10-07 14:10  build session: READY abc1234 Title one · more",
        "2026-10-07 14:20  abc1234 parses",
        "2026-10-07 14:23  pushed abc1234 to main",
        "2026-10-07 14:30  released v1.2.3",
        "2026-10-07 15:00  start: b",
        "2026-10-07 15:05  build session: READY def5678 Title two · x",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(build_minutes(&log), Some(8.0)); // 10 and 5: the middle 7.5, to the even one
    assert_eq!(medians(&log), (3.0, 7.0));
    assert_eq!(built_waiting(&log, false, "").as_deref(), Some("Title two"));
    assert_eq!(built_waiting(&log, true, ""), None);
    assert_eq!(built_waiting(&log, false, "def5678"), None);
    assert_eq!(build_minutes(&[]), None);
}

#[test]
fn a_release_a_rerun_and_a_planned_restart() {
    use board_window::reader::procs::{ps_lines, under};
    use board_window::reader::runners::{planned, releasing, rerunning};
    use std::collections::HashSet;
    let table = ps_lines(
        "  20     1    10:00 tmux x\n  21    20     3:05 bash bin/release.sh v1.2.3 --go\n  22     1     1:00 bash bin/release.sh v2.0.0\n  23     1     2:10 bash tests/run.sh test_a.B.c test_a.B.d\n  24     1       59 bash tests/run.sh\n",
    );
    let tree = under(&table, vec!["20".into()]);
    let none = HashSet::new();
    let bug = releasing(&table, &tree, true, &none).unwrap();
    assert_eq!((bug.version.as_str(), bug.minutes, bug.seconds), ("v1.2.3", 3, 185));
    assert_eq!(releasing(&table, &tree, false, &none).unwrap().version, "v2.0.0");
    assert!(releasing(&table, &tree, true, &tree).is_none());
    assert_eq!(rerunning(&table).unwrap().what, "2 tests");
    assert_eq!(
        rerunning(&ps_lines("1 0 5 bash tests/run.sh test_x\n")).unwrap().what,
        "test_x"
    );
    assert!(rerunning(&ps_lines("1 0 5 bash tests/run.sh\n")).is_none());
    let dir = std::env::temp_dir().join(format!("bw-planned-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".restart-pr-watch-bugs"), "").unwrap();
    let now = std::time::SystemTime::now();
    assert!(planned(&dir, "pr-watch-bugs", now));
    assert!(!planned(&dir, "pr-watch-rust", now));
    assert!(!planned(
        &dir,
        "pr-watch-bugs",
        now + std::time::Duration::from_secs(4 * 3600)
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn what_the_watchdog_said_agrees_with_node() {
    let w = World::new("reader-watchdog");
    let log = [
        "2026-10-30 04:10 watchdog: old line",
        "2026-10-30 05:20 start: Some item · XS",
        "2026-10-30 06:40 watchdog: the bug runner stuck at Check",
        "2026-10-30 07:05 watchdog: the bug runner unstuck (it ran 5 min)",
    ];
    put(&w, "queue.log", &(log.join("\n") + "\n"));
    put(&w, ".progress-seen", "2026-10-30T06:00:00");
    let want = node(&w)["watchdog"].clone();
    let lines: Vec<String> = log.iter().map(|l| l.to_string()).collect();
    let now = jiff::Zoned::now().datetime();
    let mut kept = Kept::default();
    let start = watchdog::start(&mut kept, &w.path().join("state"), now);
    let got = watchdog::fields(&lines, &start);
    assert_eq!(got["last"], want["last"]);
    assert_eq!(got["since"], want["since"]);
    assert_eq!(got["since"].as_array().unwrap().len(), 2);
    let none = watchdog::start(&mut kept, &w.path().join("none"), now);
    assert_eq!(none.len(), 19);
}

#[test]
fn the_doctors_agree_with_node() {
    let w = World::new("reader-doctors");
    let now = jiff::Timestamp::now().as_second();
    let tries = |ago: &[i64]| {
        let t: Vec<String> = ago.iter().map(|a| (now - a).to_string()).collect();
        json!({ "tries": t.join("\n") }).to_string()
    };
    put(&w, "lane-bugs.json", &tries(&[3600, 7200, 10800, 50000])); // 3 recent: used all
    put(&w, "lane-queue.json", &tries(&[600])); // 1
    put(&w, "lane-tests.json", &tries(&[100, 200, 300])); // the tests job, old names
    put(&w, "lane-odd.json", "not json");
    let want = node(&w)["watchdog"].clone();
    let mut kept = Kept::default();
    let (most, full) = doctors::read(&mut kept, &w.path().join("state"), now);
    assert_eq!(most as u64, want["doctors"].as_u64().unwrap());
    assert_eq!(json!(full), want["full"]);
    assert_eq!(full.len(), 2);
}

#[test]
fn by_size_reads_the_map_each_size_checked() {
    let w = World::new("reader-by-size");
    let size = |w: &World| {
        let mut kept = Kept::default();
        let state = w.path().join("state");
        board_window::reader::settings::read(&mut kept, &state, &w.path().join("sessions"), &w.path().join("home")).by_size
    };
    let ok = |s: &str| Ok(s.to_string());
    let all = |s: [Result<String, String>; 4]| ["S", "M", "L", "XL"].into_iter().map(String::from).zip(s).collect::<BTreeMap<_, _>>();
    assert_eq!(size(&w), all([ok("medium"), ok("high"), ok("high"), ok("high")]));
    put(&w, "sessions.json", r#"{"bySize": {"S": "high", "M": "x"}}"#);
    let got = size(&w);
    assert_eq!((got["S"].clone(), got["L"].clone()), (ok("high"), ok("high")));
    assert!(got["M"].clone().unwrap_err().contains("\"x\""), "a bad size is an error, not a default");
    put(&w, "sessions.json", r#"{"bySize": {"XL": "max", "L": "by-size"}}"#);
    let got = size(&w);
    assert_eq!((got["XL"].clone(), got["S"].clone()), (ok("max"), ok("medium")));
    assert!(got["L"].clone().unwrap_err().contains("\"by-size\""));
}
