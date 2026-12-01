use crate::common;
use common::{at, built, Tools};
use jiff::Timestamp;
use prw_dev::reader::buildcosts::{self, Built};
use prw_dev::reader::Kept;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn now() -> Timestamp {
    at("2026-10-30 12:00")
}

fn reply(id: &str, out: u64) -> Value {
    json!({"type": "assistant", "timestamp": "2026-10-30T10:10:00.000Z", "requestId": format!("req-{id}"),
        "message": {"id": id, "model": "claude-opus-5-5", "usage": {"input_tokens": 0, "output_tokens": out}}})
}

struct Answers<'a> {
    t: &'a Tools,
    claude: PathBuf,
}

impl Answers<'_> {
    fn log(&self, sid: &str, out: u64) {
        let dir = self.claude.join("projects/-x");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(format!("{sid}.jsonl")),
            format!("{}\n", reply(sid, out)),
        )
        .unwrap();
    }

    fn build(&self, name: &str, sid: &str, how: &str, done: &str) {
        self.t
            .file(&format!("sessions/{name}"), "READY abc1234 Title of a\n");
        self.t
            .file(&format!("sessions/{name}.sid"), &format!("{sid}\n"));
        self.t.file(&format!("sessions/{name}.how"), how);
        let file = fs::File::options()
            .write(true)
            .open(self.t.path().join("sessions").join(name))
            .unwrap();
        file.set_modified(at(done).into()).unwrap();
    }
}

#[test]
fn a_finished_build_is_read_once_and_kept() {
    let t = Tools::new("builds");
    let claude = t.path().parent().unwrap().join("claude");
    let w = Answers {
        t: &t,
        claude: claude.clone(),
    };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.item("done/bugs", "a", json!({"kind": "bug"}));
    w.log("sid-b", 1_000_000);
    w.log("sid-p", 200_000);
    t.file("sessions/20261030-095000-plan.txt.sid", "sid-p\n");
    w.build(
        "20261030-100000-build.txt",
        "sid-b",
        "claude\nbugs\n3\n20261030-095000-plan.txt\n",
        "2026-10-30 10:26",
    );
    let one = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    let ready = |b: Built| Built {
        lane: "bugs".into(),
        ready: "abc1234 Title of a".into(),
        sid: "sid-b".into(),
        ..b
    };
    assert_eq!(one, [ready(built(6.0, "S", "bug", Some(26.0)))], "own and plan sessions, the item's size and kind, the minutes to its READY, its lane and result");
    let kept = fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap();
    assert!(kept.contains("20261030-100000-build.txt"), "{kept}");
    fs::remove_dir_all(claude.join("projects")).unwrap();
    assert_eq!(
        buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()),
        one
    );
    for (i, name) in ["20261030-110000", "20261030-111000", "20261030-112000"]
        .iter()
        .enumerate()
    {
        w.log(&format!("sid-{i}"), 200_000);
        w.build(
            &format!("{name}-build.txt"),
            &format!("sid-{i}"),
            "claude\nbugs\n",
            "2026-10-30 11:40",
        );
    }
    assert_eq!(
        buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()).len(),
        3,
        "two new ones with the old one"
    );
    assert_eq!(
        buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()).len(),
        4,
        "the last one the next pass"
    );
    t.file("sessions/20261030-120000-build.txt", "FAILED nothing\n");
    t.file("sessions/20261030-120000-build.txt.sid", "sid-f\n");
    t.file("sessions/20261030-120100-build.txt", "working\n");
    t.file("sessions/20261030-120100-build.txt.sid", "sid-w\n");
    let all = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    assert!(all.iter().all(|b| b.units > 0.0));
    let kept = fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap();
    assert!(
        kept.contains("20261030-120000-build.txt") && !kept.contains("20261030-120100-build.txt"),
        "{kept}"
    );
}

#[test]
fn a_log_not_read_whole_is_no_build_to_go_by() {
    let t = Tools::new("unfinished");
    let claude = t.path().parent().unwrap().join("claude");
    let w = Answers {
        t: &t,
        claude: claude.clone(),
    };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.item("done/bugs", "a", json!({"kind": "bug"}));
    let dir = claude.join("projects/-x");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("sid-u.jsonl"),
        reply("sid-u", 1_000_000).to_string(),
    )
    .unwrap();
    w.build(
        "20261030-100000-build.txt",
        "sid-u",
        "claude\nbugs\n",
        "2026-10-30 10:26",
    );
    assert!(
        buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now()).is_empty(),
        "a low figure is not its cost"
    );
    let kept = fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap();
    assert!(
        kept.contains("20261030-100000-build.txt") && kept.contains("\"units\":null"),
        "{kept}"
    );
}

#[test]
fn an_old_entry_reads_without_model_and_a_new_one_keeps_it() {
    let t = Tools::new("buildmodel");
    let claude = t.path().parent().unwrap().join("claude");
    let w = Answers {
        t: &t,
        claude: claude.clone(),
    };
    fs::create_dir_all(t.path().join("state")).unwrap();
    t.file("sessions/20261030-090000-build.txt.sid", "sid-old\n");
    t.file(
        "state/.board-build-costs.json",
        r#"{"20261030-090000-build.txt": {"units": 1.0, "minutes": 3.0, "ready": "r", "sid": "sid-old"}}"#,
    );
    w.log("sid-new", 1_000_000);
    w.build(
        "20261030-100000-build.txt",
        "sid-new",
        "build · opus · high · workflows off\nbugs\n",
        "2026-10-30 10:26",
    );
    let all = buildcosts::read_at(&mut Kept::default(), t.path(), &claude, now());
    let said: Vec<(&str, &str)> = all
        .iter()
        .map(|b| (b.model.as_str(), b.effort.as_str()))
        .collect();
    assert_eq!(said, [("", ""), ("opus", "high")]);
    let kept: Value = serde_json::from_str(
        &fs::read_to_string(t.path().join("state/.board-build-costs.json")).unwrap(),
    )
    .unwrap();
    let new = &kept["20261030-100000-build.txt"];
    assert_eq!(
        (&new["model"], &new["effort"]),
        (&json!("opus"), &json!("high"))
    );
}
