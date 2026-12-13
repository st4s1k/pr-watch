use crate::common;
use common::{ago, at, commit_at, commit_files, git, tag_head, Tools};
use jiff::tz::TimeZone;
use prw_dev::live::its_own;
use prw_dev::reader::procs::Proc;
use prw_dev::reader::shares::{self, Shares};
use prw_dev::reader::{Kept, Moment};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn reply(id: &str, time: &str, model: &str, output: u64) -> String {
    json!({"timestamp": time, "requestId": format!("req-{id}"), "message": {"id": id, "model": model, "usage": {"input_tokens": 0, "output_tokens": output}}}).to_string()
}

struct World {
    tools: Tools,
    claude: PathBuf,
}

impl World {
    fn new(name: &str) -> World {
        let tools = Tools::new(name);
        let claude = tools.path().parent().unwrap().join("claude");
        fs::create_dir_all(claude.join("projects/-work-pr-watch")).unwrap();
        tools.file("state/.keep", "");
        World { tools, claude }
    }

    fn session(&self, name: &str, sid: &str, runner: &str, result: &str, log: &[String]) {
        let t = &self.tools;
        t.file(
            &format!("sessions/{name}"),
            &format!("some work\n{result}\n"),
        );
        t.file(&format!("sessions/{name}.sid"), &format!("{sid}\n"));
        if !runner.is_empty() {
            t.file(
                &format!("sessions/{name}.how"),
                &format!("build · opus · high\n{runner}\n"),
            );
        }
        fs::write(
            self.claude
                .join(format!("projects/-work-pr-watch/{sid}.jsonl")),
            log.join("\n") + "\n",
        )
        .unwrap();
    }

    fn read(&self, alive: &[Proc]) -> Shares {
        shares::read(
            &mut Kept::default(),
            self.tools.path(),
            &self.claude,
            alive,
            Some(at("2026-10-26 07:00").as_second()),
            &TimeZone::system(),
        )
        .map_err(|why| why.to_string())
    }

    fn store(&self) -> Value {
        serde_json::from_str(
            &fs::read_to_string(self.tools.path().join("state/.board-shares.json")).unwrap(),
        )
        .unwrap()
    }
}

fn running(pid: &str) -> Proc {
    Proc {
        pid: pid.into(),
        ppid: "1".into(),
        secs: 10,
        command: "claude -p".into(),
    }
}

#[test]
fn one_runners_answer_files_and_a_claude_log_give_its_share() {
    let w = World::new("share");
    let (opus, week) = ("claude-opus-5-5", "2026-10-29T03:00:00.000Z");
    w.session(
        "20261029-050000-build.txt",
        "sid-tools",
        "tools",
        "READY abc1234 a title",
        &[
            reply("m1", week, opus, 1_000_000),
            reply("m1", week, opus, 1_000_000),
            reply("m0", "2026-10-25T00:00:00.000Z", opus, 500_000),
        ],
    );
    w.session(
        "20261029-060000-fix.txt",
        "sid-bugs",
        "bugs",
        "",
        &[reply("m2", week, "claude-sonnet-5-5", 1_000_000)],
    );
    w.tools
        .file("sessions/20261029-060000-fix.txt.pid", "4242\n");
    w.session(
        "20261029-070000-doctor.txt",
        "sid-doctor",
        "runner",
        "FAILED x",
        &[reply("m3", week, opus, 200_000)],
    );
    let got = w
        .read(&[running("4242")])
        .unwrap()
        .expect("every session read once");
    assert_eq!(
        (got.tools, got.bugs, got.of("doctor")),
        (5.0, 3.0, 1.0),
        "M units: 5 for 1 M output, 3 at 0.6, 1 for 0.2 M"
    );
    let store = w.store();
    assert_eq!(store["sids"]["sid-tools"]["done"], true);
    assert_eq!(store["sids"]["sid-tools"]["places"], json!({}));
    assert_eq!(store["sids"]["sid-bugs"]["done"], false);
    assert_eq!(store["sids"]["sid-bugs"]["lane"], "bugs");
    assert_eq!(store["sids"]["sid-doctor"]["lane"], "others");
    assert_eq!(w.read(&[running("4242")]).unwrap(), Some(got));
}

#[test]
fn a_session_not_read_yet_says_reading() {
    let w = World::new("reading");
    let week = "2026-10-29T03:00:00.000Z";
    for i in 0..4 {
        w.session(
            &format!("202610{}-050000-build.txt", 26 + i),
            &format!("sid-{i}"),
            "tools",
            "READY x y",
            &[reply(&format!("m{i}"), week, "claude-opus-5-5", 1_000_000)],
        );
    }
    assert_eq!(
        w.read(&[]),
        Ok(None),
        "the fourth session was not read: no share, not '< 1 %'"
    );
    assert_eq!(
        w.read(&[]).unwrap().expect("every session read once").tools,
        20.0
    );
}

#[test]
fn no_calibration_is_no_week_and_a_week_that_moved_starts_the_file_again() {
    let w = World::new("noweek");
    w.session(
        "20261029-050000-build.txt",
        "sid-1",
        "tools",
        "READY x y",
        &[reply(
            "m1",
            "2026-10-29T03:00:00.000Z",
            "claude-opus-5-5",
            1_000_000,
        )],
    );
    let none = shares::read(
        &mut Kept::default(),
        w.tools.path(),
        &w.claude,
        &[],
        None,
        &TimeZone::system(),
    );
    assert_eq!(
        none.unwrap_err().to_string(),
        "the week's start is not known: no usage calibration"
    );
    assert!(w.read(&[]).is_ok());
    let start = w.store()["start"].as_i64().unwrap();
    let moved = shares::read(
        &mut Kept::default(),
        w.tools.path(),
        &w.claude,
        &[],
        Some(start + 20),
        &TimeZone::system(),
    );
    assert_eq!(moved.unwrap().unwrap().tools, 5.0);
    assert_eq!(w.store()["start"].as_i64().unwrap(), start);
    let next = shares::read(
        &mut Kept::default(),
        w.tools.path(),
        &w.claude,
        &[],
        Some(start + 7 * 24 * 3600),
        &TimeZone::system(),
    );
    assert_eq!(
        next.unwrap().unwrap().tools,
        0.0,
        "the reply is before the new week"
    );
    assert_eq!(w.store()["start"].as_i64().unwrap(), start + 7 * 24 * 3600);
}

#[test]
fn the_files_the_reader_saves_are_its_own_and_wake_no_read() {
    let w = World::new("own");
    let t = &w.tools;
    commit_files(t, "First", &[("a.txt", "a")]);
    tag_head(t, "v1.0.0");
    commit_files(t, "Release v1.0.1", &[("b.txt", "b")]);
    tag_head(t, "v1.0.1");
    commit_at(
        t,
        &ago(1),
        "Ticketboard 1.27.3: faster",
        &[(
            "dev/ticketboard/ticketboard/.claude-plugin/plugin.json",
            r#"{"version": "1.27.3"}"#,
        )],
    );
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    t.file(
        "state/queue.log",
        &format!(
            "{}   released v1.0.1\n",
            jiff::Zoned::now().strftime("%Y-%m-%d %H:%M")
        ),
    );
    t.file(
        "usage/usage-calibration.json",
        &json!({"week_per_pct": 2500000, "week_reset": "2999-01-01T00:00:00"}).to_string(),
    );
    let week = jiff::Timestamp::now().to_string();
    w.session(
        "20261029-050000-build.txt",
        "sid-1",
        "tools",
        "READY abc1234 a title",
        &[reply("m1", &week, "claude-opus-5-5", 1_000_000)],
    );
    let names = |t: &Tools| -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(t.path().join("state"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    };
    let before = names(t);
    Moment::now(t.path())
        .in_claude(&w.claude, &w.claude)
        .overlay(&mut Kept::default(), &mut json!({}));
    let made: Vec<String> = names(t)
        .into_iter()
        .filter(|n| !before.contains(n))
        .collect();
    for kept in [
        ".board-shares.json",
        ".progress-releases-2.json",
        ".progress-boards.json",
    ] {
        assert!(
            made.iter().any(|n| n == kept),
            "the overlay did not save {kept}: {made:?}"
        );
    }
    for name in &made {
        assert!(
            its_own(&t.path().join("state").join(name)),
            "{name} is saved by the reader and would wake it"
        );
    }
}

#[test]
fn a_running_session_reads_on_only_what_grew_and_one_that_goes_on_is_read_again() {
    let w = World::new("growth");
    let (opus, week) = ("claude-opus-5-5", "2026-10-29T03:00:00.000Z");
    let log = |n: usize| {
        (0..n)
            .map(|i| reply(&format!("m{i}"), week, opus, 1_000_000))
            .collect::<Vec<_>>()
    };
    w.session("20261029-050000-build.txt", "sid-1", "tools", "", &log(1));
    w.tools
        .file("sessions/20261029-050000-build.txt.pid", "4242\n");
    let alive = [running("4242")];
    assert_eq!(w.read(&alive).unwrap().unwrap().tools, 5.0);
    let place = |w: &World| {
        w.store()["sids"]["sid-1"]["places"]
            .as_object()
            .unwrap()
            .values()
            .next()
            .unwrap()["at"]
            .as_u64()
            .unwrap()
    };
    let was = place(&w);
    fs::write(
        w.claude.join("projects/-work-pr-watch/sid-1.jsonl"),
        log(3).join("\n") + "\n",
    )
    .unwrap();
    assert_eq!(
        w.read(&alive).unwrap().unwrap().tools,
        15.0,
        "the first reply is not counted twice"
    );
    assert!(place(&w) > was, "it read on from where it stopped");
    w.tools.file(
        "sessions/20261029-050000-build.txt",
        "work\nREADY abc1234 a title\n",
    );
    assert_eq!(w.read(&[]).unwrap().unwrap().tools, 15.0);
    assert_eq!(w.store()["sids"]["sid-1"]["done"], true);
    w.tools.file("sessions/20261029-080000-fix.txt", "work\n");
    w.tools
        .file("sessions/20261029-080000-fix.txt.sid", "sid-1\n");
    w.tools.file(
        "sessions/20261029-080000-fix.txt.how",
        "fix · opus\ntools\n",
    );
    w.tools
        .file("sessions/20261029-080000-fix.txt.pid", "4242\n");
    fs::write(
        w.claude.join("projects/-work-pr-watch/sid-1.jsonl"),
        log(4).join("\n") + "\n",
    )
    .unwrap();
    assert_eq!(
        w.read(&alive).unwrap().unwrap().tools,
        20.0,
        "from its start, each reply once"
    );
    assert_eq!(w.store()["sids"]["sid-1"]["done"], false);
}

#[test]
fn each_jobs_share_is_its_own() {
    let w = World::new("job-shares");
    let (opus, week) = ("claude-opus-5-5", "2026-10-29T03:00:00.000Z");
    w.session(
        "20261029-050000-groom.txt",
        "sid-groom",
        "runner",
        "READY\n",
        &[reply("m1", week, opus, 400_000)],
    );
    w.session(
        "20261029-060000-doctor.txt",
        "sid-doctor",
        "runner",
        "READY\n",
        &[reply("m2", week, opus, 200_000)],
    );
    let got = w.read(&[]).unwrap().expect("every session read once");
    assert_eq!(got.of("groom"), 2.0);
    assert_eq!(got.of("doctor"), 1.0);
}

#[test]
fn read_agy_sums_pool_units_by_runner_and_job() {
    use prw_dev::reader::sources::Pool;

    let t = Tools::new("agy-shares");
    let brain = t.path().parent().unwrap().join("brain");
    let now = jiff::Timestamp::now().as_second();
    let start = now - 3600;
    let end = now + 3600;
    let tz = TimeZone::system();
    let stamp = jiff::Timestamp::from_second(now - 600)
        .unwrap()
        .to_zoned(tz.clone())
        .strftime("%Y%m%d-%H%M%S")
        .to_string();

    t.file(&format!("sessions/{stamp}-build.txt.sid"), "sid-tools\n");
    t.file(
        &format!("sessions/{stamp}-build.txt.how"),
        "build · gemini-4-neon high\ntools\n",
    );
    t.file(&format!("sessions/{stamp}-groom.txt.sid"), "sid-groom\n");
    t.file(
        &format!("sessions/{stamp}-groom.txt.how"),
        "groom · gemini-4-neon high\nrunner\n",
    );

    let write_agy = |sid: &str, model: &str, input: u64, output: u64| {
        let dir = brain.join(sid).join(".system_generated/logs");
        fs::create_dir_all(&dir).unwrap();
        let ts = jiff::Timestamp::from_second(now - 300).unwrap().to_string();
        let line = json!({
            "step_index": 1,
            "created_at": ts,
            "type": "PLANNER_RESPONSE",
            "model": model,
            "input_tokens": input,
            "output_tokens": output,
            "content": "ok"
        });
        fs::write(dir.join("transcript_full.jsonl"), format!("{line}\n")).unwrap();
    };
    write_agy("sid-tools", "gemini-2.5-pro", 1_000_000, 1_000_000);
    write_agy("sid-groom", "gemini-2.5-pro", 500_000, 500_000);
    write_agy("sid-claude", "claude-opus-5-5", 500_000, 500_000);
    write_agy("sid-other", "gemini-2.5-pro", 500_000, 0);

    let mut kept = Kept::default();
    let got = shares::read_agy(&mut kept, t.path(), &brain, Pool::Gemini, start, end, &tz)
        .unwrap()
        .expect("gemini shares");
    assert!(got.tools > got.of("groom"));
    assert!(got.of("groom") > 0.0);
    assert!(got.others > 0.0);
    assert_eq!(got.bugs, 0.0);

    let claude = shares::read_agy(&mut kept, t.path(), &brain, Pool::Claude, start, end, &tz)
        .unwrap()
        .expect("claude shares");
    assert!(claude.others > 0.0);
    assert_eq!(claude.tools, 0.0);
}
