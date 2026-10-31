// The builds that finished, read by the window from made-up answer, session-id, .how and Claude log files: each build's
// cost (its own session and its plan and failed sessions), size, kind and time, read once and kept, and a log not read
// whole as no build to go by.
mod common;
use board_window::reader::buildcosts::{self, Built};
use board_window::reader::Kept;
use common::{at, built, Tools};
use jiff::Timestamp;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn now() -> Timestamp {
    at("2026-10-30 12:00")
}

/// A reply of the model with these tokens (as the transcripts have it)
fn reply(id: &str, out: u64) -> Value {
    json!({"type": "assistant", "timestamp": "2026-10-30T10:10:00.000Z", "requestId": format!("req-{id}"),
        "message": {"id": id, "model": "claude-opus-5-5", "usage": {"input_tokens": 0, "output_tokens": out}}})
}

/// A build answer in sessions/ with its session id and the log of that session in Claude's folder; the answer's last
/// write is `done`
struct Answers<'a> {
    t: &'a Tools,
    claude: PathBuf,
}

impl Answers<'_> {
    fn log(&self, sid: &str, out: u64) {
        let dir = self.claude.join("projects/-x");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{sid}.jsonl")), format!("{}\n", reply(sid, out))).unwrap();
    }

    fn build(&self, name: &str, sid: &str, how: &str, done: &str) {
        self.t.file(&format!("sessions/{name}"), "READY abc1234 Title of a\n");
        self.t.file(&format!("sessions/{name}.sid"), &format!("{sid}\n"));
        self.t.file(&format!("sessions/{name}.how"), how);
        let file = fs::File::options().write(true).open(self.t.path().join("sessions").join(name)).unwrap();
        file.set_modified(at(done).into()).unwrap();
    }
}

#[test]
fn a_finished_build_is_read_once_and_kept() {
    let t = Tools::new("builds");
    let claude = t.path().parent().unwrap().join("claude");
    let w = Answers { t: &t, claude: claude.clone() };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.item("done/bugs", "a", json!({"kind": "bug"}));
    // 5.0 M units of its own session and 1.0 of the plan session its .how names on the 4th line
    w.log("sid-b", 1_000_000);
    w.log("sid-p", 200_000);
    t.file("sessions/20261030-095000-plan.txt.sid", "sid-p\n");
    w.build("20261030-100000-build.txt", "sid-b", "claude\nbugs\n3\n20261030-095000-plan.txt\n", "2026-10-30 10:26");
    let one = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    let ready = |b: Built| Built { lane: "bugs".into(), ready: "abc1234 Title of a".into(), ..b };
    assert_eq!(one, [ready(built(6.0, "S", "bug", Some(26.0)))], "own and plan sessions, the item's size and kind, the minutes to its READY, its lane and result");
    let kept = fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap();
    assert!(kept.contains("20261030-100000-build.txt"), "{kept}");
    // the logs are gone: it was read once, and is kept
    fs::remove_dir_all(claude.join("projects")).unwrap();
    assert_eq!(buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()), one);
    // a few new ones a pass: three more builds, two are read at first
    for (i, name) in ["20261030-110000", "20261030-111000", "20261030-112000"].iter().enumerate() {
        w.log(&format!("sid-{i}"), 200_000);
        w.build(&format!("{name}-build.txt"), &format!("sid-{i}"), "claude\nbugs\n", "2026-10-30 11:40");
    }
    assert_eq!(buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()).len(), 3, "two new ones with the old one");
    assert_eq!(buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()).len(), 4, "the last one the next pass");
    // a missing file of ours starts from node's, whose builds have no lane nor result: filled once from their answers
    fs::remove_file(t.path().join("state/.board-build-costs.json")).unwrap();
    t.file("state/.build-costs.json", r#"{"20261030-100000-build.txt": {"units": 7.5, "size": "M", "kind": "feature", "minutes": 12}}"#);
    let all = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    assert!(all.contains(&ready(built(7.5, "M", "feature", Some(12.0)))), "{all:?}");
    let kept = fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap();
    assert!(kept.contains("\"ready\":\"abc1234 Title of a\""), "kept with it: {kept}");
    // one whose answer is gone has no result to be found by: kept as it was
    fs::remove_file(t.path().join("sessions/20261030-100000-build.txt")).unwrap();
    fs::remove_file(t.path().join("state/.board-build-costs.json")).unwrap();
    let all = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    assert!(all.contains(&built(7.5, "M", "feature", Some(12.0))), "{all:?}");
    // a session that said FAILED has no build to go by; one still running is not read yet
    t.file("sessions/20261030-120000-build.txt", "FAILED nothing\n");
    t.file("sessions/20261030-120000-build.txt.sid", "sid-f\n");
    t.file("sessions/20261030-120100-build.txt", "working\n");
    t.file("sessions/20261030-120100-build.txt.sid", "sid-w\n");
    let all = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    assert!(all.iter().all(|b| b.units > 0.0));
    let kept = fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap();
    assert!(kept.contains("20261030-120000-build.txt") && !kept.contains("20261030-120100-build.txt"), "{kept}");
}

#[test]
fn a_log_not_read_whole_is_no_build_to_go_by() {
    let t = Tools::new("unfinished");
    let claude = t.path().parent().unwrap().join("claude");
    let w = Answers { t: &t, claude: claude.clone() };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.item("done/bugs", "a", json!({"kind": "bug"}));
    let dir = claude.join("projects/-x");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("sid-u.jsonl"), reply("sid-u", 1_000_000).to_string()).unwrap(); // its last line never got its newline
    w.build("20261030-100000-build.txt", "sid-u", "claude\nbugs\n", "2026-10-30 10:26");
    assert!(buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()).is_empty(), "a low figure is not its cost");
    let kept = fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap();
    assert!(kept.contains("20261030-100000-build.txt") && kept.contains("\"units\":null"), "{kept}");
}
