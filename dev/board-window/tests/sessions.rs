use crate::common;
use common::saved;
use common::{drawn_from, fold, Tools, WIDE};
use egui_kittest::kittest::Queryable;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use prw_dev::reader::log::PastLog;
use prw_dev::reader::models::ModelRow;
use prw_dev::reader::procs::ps_lines;
use prw_dev::reader::sessions::{self, Cost, Dirs, On, Sessions};
use prw_dev::reader::transcripts::{self, Place, Places};
use prw_dev::reader::Kept;
use prw_dev::Board;
use prw_dev::Error;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

struct World {
    t: Tools,
    claude: PathBuf,
    home: PathBuf,
    clone: PathBuf,
    work: PathBuf,
}

impl World {
    fn new(name: &str) -> World {
        let t = Tools::new(name);
        let base = t.path().parent().unwrap().to_path_buf();
        let (clone, work) = (base.join("pr-watch"), base.join("pr-watch-work"));
        let (claude, home) = (base.join("claude"), base.join("home"));
        for dir in [&clone, &claude, &home, &work] {
            fs::create_dir_all(dir).unwrap();
        }
        World {
            t,
            claude,
            home,
            clone,
            work,
        }
    }

    fn dirs(&self) -> Dirs {
        Dirs {
            tools: self.t.path().to_path_buf(),
            claude: self.claude.clone(),
            home: self.home.clone(),
            clone: self.clone.clone(),
            work: self.work.clone(),
        }
    }

    fn record(&self, pid: &str, sid: &str, cwd: &Path, more: Value) {
        let mut r = json!({"pid": pid.parse::<u64>().unwrap(), "sessionId": sid, "cwd": cwd, "startedAt": 1_000_000_u64,
            "kind": "interactive", "status": "idle"});
        let Value::Object(map) = more else {
            panic!("more is not an object");
        };
        for (k, v) in map {
            r[k] = v;
        }
        self.claude_file(&format!("sessions/{pid}.json"), &r.to_string());
    }

    fn claude_file(&self, rel: &str, text: &str) {
        let at = self.claude.join(rel);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, text).unwrap();
    }

    fn log(&self, cwd: &Path, sid: &str, lines: &[Value]) -> PathBuf {
        let folder: String = cwd
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let text: String = lines.iter().fold(String::new(), |mut out, l| {
            let _ = writeln!(out, "{l}");
            out
        });
        self.claude_file(&format!("projects/{folder}/{sid}.jsonl"), &text);
        self.claude.join(format!("projects/{folder}/{sid}.jsonl"))
    }

    fn answer(&self, name: &str, pid: &str, beside: &[(&str, &str)]) {
        self.t
            .file(&format!("sessions/{name}.pid"), &format!("{pid}\n"));
        for (ext, text) in beside {
            self.t.file(&format!("sessions/{name}{ext}"), text);
        }
    }
}

const SONNET_5_5: &str = "claude-sonnet-5-5";

fn reply(id: &str, model: &str, out: u64) -> Value {
    json!({"type": "assistant", "timestamp": "2026-10-31T00:10:00.000Z", "requestId": format!("req-{id}"),
        "message": {"id": id, "model": model, "usage": {"input_tokens": 0, "output_tokens": out}}})
}

fn rows() -> Vec<ModelRow> {
    vec![ModelRow {
        alias: "sonnet".into(),
        version: "Sonnet 5.5".into(),
        line: String::new(),
    }]
}

fn zone() -> TimeZone {
    TimeZone::get("Europe/Athens").unwrap()
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn seen(w: &World, table: &str, now: Timestamp) -> Sessions {
    sessions::read_in(
        &mut Kept::default(),
        &w.dirs(),
        &Ok(ps_lines(table)),
        &[],
        &rows(),
        now,
    )
}

fn runner_table(answer: &str, command: &str) -> String {
    format!(
        "  101     1    10:00 bash\n  102   101    10:00 /t/board-window/target/release/prw-dev run live {answer} build\n  103   101    10:00 {command}\n"
    )
}

#[test]
fn two_replies_with_the_same_message_id_count_once() {
    let w = World::new("sessions-once");
    let cwd = w.clone.join("dev");
    w.record("103", "sid-a", &cwd, json!({}));
    w.log(
        &cwd,
        "sid-a",
        &[
            reply("m1", "claude-opus-5-5", 1_000_000),
            reply("m1", "claude-opus-5-5", 1_000_000),
            reply("m2", "claude-opus-5-5", 200_000),
        ],
    );
    let got = transcripts::cost(&w.claude, "103", &mut Places::default());
    assert_eq!(
        got.unwrap(),
        6.0,
        "5 M units and 1 M units, the first reply once"
    );
}

#[test]
fn output_cache_and_sonnet_weights_add_up() {
    let tokens = |model: &str| prw_core::cli::logtokens::LogTokens {
        model: model.into(),
        input: 1000.0,
        cache_read: 10000.0,
        cache_creation: 2000.0,
        cache_creation_1h: 1000.0,
        output: 100.0,
        message_key: String::new(),
    };
    assert_eq!(transcripts::token_units(&tokens("claude-opus-5-5")), 5750.0);
    assert_eq!(
        transcripts::token_units(&tokens("claude-fable-5-2")),
        11500.0
    );
    assert_eq!(
        transcripts::token_units(&tokens("claude-sonnet-5-5")),
        3450.0
    );
    assert_eq!(
        transcripts::token_units(&tokens("claude-haiku-5-5")),
        1150.0
    );
    assert_eq!(
        transcripts::token_units(&tokens("some-other-model")),
        5750.0
    );
}

#[test]
fn a_log_read_twice_reads_only_what_grew() {
    let w = World::new("sessions-grew");
    let cwd = w.clone.join("dev");
    let path = w.log(&cwd, "sid-b", &[reply("m1", "claude-opus-5-5", 100)]);
    let mut place = Place::default();
    transcripts::read_on(&path, &mut place);
    assert_eq!(
        (place.at, place.units),
        (fs::metadata(&path).unwrap().len(), 500.0)
    );
    let more = format!(
        "{}\n{}\n",
        reply("m1", "claude-opus-5-5", 100),
        reply("m2", "claude-opus-5-5", 20)
    );
    let mut text = fs::read_to_string(&path).unwrap();
    text.push_str(&more);
    fs::write(&path, &text).unwrap();
    transcripts::read_on(&path, &mut place);
    assert_eq!((place.at, place.units), (text.len() as u64, 600.0));
    fs::write(&path, format!("{text}{{\"type\":\"assist")).unwrap();
    transcripts::read_on(&path, &mut place);
    assert_eq!(place.at, text.len() as u64);
    fs::write(&path, format!("{}\n", reply("m9", "claude-opus-5-5", 10))).unwrap();
    transcripts::read_on(&path, &mut place);
    assert_eq!(place.units, 50.0);
    let file = w.t.path().join("state/.progress-board-costs.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut first = Places::open(&file);
    w.record("103", "sid-b", &cwd, json!({}));
    assert_eq!(
        transcripts::cost(&w.claude, "103", &mut first).unwrap(),
        0.0
    );
    first.save();
    let mut next = Places::open(&file);
    let kept: Place = next.get(&path);
    assert_eq!(
        kept.at,
        fs::metadata(&path).unwrap().len(),
        "the second run starts where the first stopped"
    );
    assert_eq!(kept.units, 50.0);
}

#[test]
fn a_session_with_no_log_says_no_reply_yet_in_grey() {
    let w = World::new("sessions-nolog");
    w.record("103", "sid-c", &w.clone.join("dev"), json!({}));
    w.answer(
        "20261031-100000-build.txt",
        "103",
        &[(
            ".source",
            r#"{"source":"claude","model":"sonnet","effort":"high","out_till":0}"#,
        )],
    );
    let table = runner_table(
        &w.t.path()
            .join("sessions/20261031-100000-build.txt")
            .to_string_lossy(),
        "claude -p # Who does what",
    );
    let got = seen(&w, &table, at("2026-10-31T00:55:00+02:00"));
    let row = &got.runner[0];
    assert_eq!(
        row.cost,
        Ok(Cost::NoReply),
        "no transcript yet: not an error"
    );
    let (_, more, _, red) = sessions::runner_words(row, at("2026-10-31T00:55:00+02:00"), &zone());
    assert!(
        !red && more.contains("no reply yet") && !more.contains("cost unknown"),
        "{more}"
    );
    assert!(got.unread().is_empty(), "{:?}", got.unread());
}

#[test]
fn a_session_no_answer_file_names_has_ended_and_leaves_every_list() {
    let w = World::new("sessions-ended");
    w.record("103", "sid-d", &w.clone.join("dev"), json!({}));
    let table = runner_table("/t/sessions/gone-build.txt", "claude -p # Who does what");
    let got = seen(&w, &table, at("2026-10-31T00:55:00+02:00"));
    assert!(
        got.runner.is_empty() && got.yours.is_empty() && got.others.is_empty(),
        "{got:?}"
    );
    assert!(got.unread().is_empty(), "{:?}", got.unread());
}

#[test]
fn a_runner_session_is_named_by_its_lane_or_job() {
    use prw_dev::runners::session_name;
    assert_eq!(session_name("", "build"), "App features build");
    assert_eq!(session_name("refactor2", "fix"), "Refactor fix");
    assert_eq!(session_name("tools", "plan"), "Tools plan");
    assert_eq!(session_name("errors", "triage"), "Errors triage");
    assert_eq!(session_name("", "docsweep"), "Docs sweep, release");
    assert_eq!(session_name("", "docsfull"), "Docs sweep, full");
    assert_eq!(session_name("sweep", "groom"), "Groom sweep");
    assert_eq!(session_name("", "groom"), "Groom");
}

#[test]
fn the_agents_logs_count_and_a_log_in_another_project_is_found() {
    let w = World::new("sessions-agents");
    let cwd = w.clone.join("dev");
    w.record("103", "sid-t", &cwd, json!({}));
    let main = w.log(&cwd, "sid-t", &[reply("m1", "claude-opus-5-5", 1_000_000)]);
    let agents = main.with_extension("").join("subagents");
    fs::create_dir_all(&agents).unwrap();
    fs::write(
        agents.join("agent-1.jsonl"),
        format!("{}\n", reply("a1", "claude-opus-5-5", 1_000_000)),
    )
    .unwrap();
    assert_eq!(
        transcripts::cost(&w.claude, "103", &mut Places::default()).unwrap(),
        10.0,
        "the transcript and its agent's log"
    );
    w.record("104", "sid-u", &w.clone.join("elsewhere"), json!({}));
    w.log(
        &w.clone.join("moved"),
        "sid-u",
        &[reply("m1", "claude-opus-5-5", 200_000)],
    );
    assert_eq!(
        transcripts::cost(&w.claude, "104", &mut Places::default()).unwrap(),
        1.0
    );
}

#[test]
fn a_line_longer_than_a_chunk_is_gone_past_and_the_reply_after_it_counts() {
    let w = World::new("sessions-long");
    let path = w.log(&w.clone.join("dev"), "sid-v", &[]);
    let text = format!(
        "{}\n{}\n",
        "x".repeat(5 * 1024 * 1024),
        reply("m1", "claude-opus-5-5", 100)
    );
    fs::write(&path, &text).unwrap();
    let mut place = Place::default();
    transcripts::read_on(&path, &mut place);
    assert_eq!((place.at, place.units), (text.len() as u64, 500.0));
}

#[test]
fn a_record_whose_pid_runs_no_claude_is_not_listed() {
    let w = World::new("sessions-nopid");
    let cwd = w.clone.join("dev");
    w.record(
        "700",
        "sid-d",
        &cwd,
        json!({"name": "mine", "nameSource": "user"}),
    );
    w.record(
        "701",
        "sid-e",
        &cwd,
        json!({"name": "other program", "nameSource": "user"}),
    );
    w.record(
        "702",
        "sid-f",
        &cwd,
        json!({"name": "later claude", "nameSource": "user", "startedAt": 100_000_u64}),
    );
    let now = Timestamp::from_second(1_000 + 120).unwrap();
    let table = "  700     1    02:00 /usr/local/bin/claude --resume\n  701     1    02:00 vim notes\n  702     1    02:00 claude\n";
    let got = seen(&w, table, now);
    let names: Vec<&str> = got
        .yours
        .iter()
        .chain(&got.others)
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["mine"],
        "701 runs vim; 702 is a later claude than its record"
    );
    assert_eq!(got.bad, Vec::<String>::new());
}

#[test]
fn a_record_not_json_is_a_red_line() {
    let w = World::new("sessions-notjson");
    w.claude_file("sessions/800.json", "{oops");
    let got = seen(
        &w,
        "  800     1    02:00 claude\n",
        Timestamp::from_second(1_100).unwrap(),
    );
    assert_eq!(got.bad.len(), 1);
    assert!(
        got.bad[0].starts_with("Sessions: ") && got.bad[0].contains("800.json"),
        "{:?}",
        got.bad
    );
    assert!(got.ps.is_none());
    assert_eq!(got.unread(), got.bad);
}

#[test]
fn a_derived_name_shows_the_first_words_of_the_first_request() {
    let w = World::new("sessions-ask");
    let cwd = w.clone.join("dev");
    w.record(
        "700",
        "sid-g",
        &cwd,
        json!({"name": "pr-watch-e0", "nameSource": "derived"}),
    );
    w.log(&cwd, "sid-g", &[
        json!({"type": "user", "isMeta": true, "message": {"content": "meta, not a request"}}),
        json!({"type": "user", "message": {"content": "<command-name>/clear</command-name>"}}),
        json!({"type": "user", "message": {"content": "Caveat: the messages below"}}),
        json!({"type": "user", "message": {"content": [{"type": "text", "text": "Fix the   board\nplease"}, {"type": "text", "text": "now"}]}}),
        json!({"type": "user", "message": {"content": "a second request"}}),
    ]);
    let got = seen(
        &w,
        "  700     1    02:00 claude\n",
        Timestamp::from_second(1_100).unwrap(),
    );
    assert_eq!(got.yours[0].name, "Fix the board please now");
    w.record(
        "701",
        "sid-h",
        &cwd,
        json!({"name": "hand", "nameSource": "user"}),
    );
    w.record(
        "702",
        "sid-i",
        &cwd,
        json!({"name": "pr-watch-x1", "nameSource": "derived"}),
    );
    w.log(
        &cwd,
        "sid-i",
        &[json!({"type": "user", "message": {"content": "w".repeat(150)}})],
    );
    let table =
        "  700     1    02:00 claude\n  701     1    02:00 claude\n  702     1    02:00 claude\n";
    let got = seen(&w, table, Timestamp::from_second(1_100).unwrap());
    let name = |pid: &str| {
        got.yours
            .iter()
            .find(|s| s.pid == pid)
            .unwrap()
            .name
            .clone()
    };
    assert_eq!(name("701"), "hand");
    assert_eq!(name("702"), format!("{}…", "w".repeat(99)));
}

#[test]
fn a_folder_under_the_clone_is_yours_and_one_outside_is_other() {
    let w = World::new("sessions-yours");
    w.record(
        "700",
        "s1",
        &w.clone.join("dev"),
        json!({"name": "a", "nameSource": "user"}),
    );
    w.record(
        "701",
        "s2",
        &w.work.join("tools"),
        json!({"name": "b", "nameSource": "user"}),
    );
    w.record(
        "702",
        "s3",
        &w.home.join("code/service-orders"),
        json!({"name": "c", "nameSource": "user"}),
    );
    let table =
        "  700     1    02:00 claude\n  701     1    02:00 claude\n  702     1    02:00 claude\n";
    let got = seen(&w, table, Timestamp::from_second(1_100).unwrap());
    let yours: Vec<&str> = got.yours.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(yours, vec!["a", "b"]);
    assert_eq!(got.others.len(), 1);
    assert_eq!(
        got.others[0].folder, "~/code/service-orders",
        "home is shown as ~"
    );
    assert_eq!(
        (got.others[0].minutes, got.others[0].state.as_str()),
        (1, "idle")
    );
}

#[test]
fn an_idle_session_named_by_hand_is_not_in_clean_up() {
    let w = World::new("sessions-cleanup");
    let cwd = w.clone.join("dev");
    w.record(
        "700",
        "s1",
        &cwd,
        json!({"name": "pr-watch-f9", "nameSource": "derived"}),
    );
    w.record(
        "701",
        "s2",
        &cwd,
        json!({"name": "mine", "nameSource": "user"}),
    );
    w.record(
        "702",
        "s3",
        &cwd,
        json!({"name": "pr-watch-dev", "nameSource": "user"}),
    );
    w.record(
        "703",
        "s4",
        &cwd,
        json!({"name": "pr-watch-g1", "nameSource": "derived", "status": "busy"}),
    );
    w.record(
        "704",
        "s5",
        &w.home,
        json!({"name": "pr-watch-h2", "nameSource": "derived"}),
    );
    let table = (700..705).fold(String::new(), |mut out, p| {
        let _ = writeln!(out, "  {p}     1    02:00 claude");
        out
    });
    let got = seen(&w, &table, Timestamp::from_second(1_100).unwrap());
    let ended: Vec<(&str, &str)> = got
        .cleanup
        .iter()
        .map(|s| (s.name.as_str(), s.pid.as_str()))
        .collect();
    assert_eq!(ended, vec![("pr-watch-f9", "700")]);
    assert_eq!(got.cleanup[0].sid, "s1");
}

#[test]
fn the_log_shows_30_lines_newest_first_cut_at_240() {
    let now: Zoned = "2026-10-31T09:00:00+02:00[Europe/Athens]".parse().unwrap();
    let mut lines: Vec<String> = (0..40)
        .map(|i| format!("2026-10-31 08:{i:02} line {i}"))
        .collect();
    lines.insert(5, "no stamp on this one".into());
    lines.push(format!("2026-10-30 23:50 {}", "x".repeat(300)));
    let got = PastLog::card(&lines, true, &now).unwrap();
    assert_eq!(got.len(), 30);
    assert_eq!(
        got[0].chars().count(),
        "yesterday 23:50 ".len() + 223,
        "the text after the stamp is cut at character 240 of the line"
    );
    assert!(got[0].starts_with("yesterday 23:50 xxx"), "{}", got[0]);
    assert_eq!(got[1], "08:39 line 39");
    assert_eq!(got[29], "08:11 line 11");
}

#[test]
fn a_gone_queue_log_is_red() {
    let now: Zoned = "2026-10-31T09:00:00+02:00[Europe/Athens]".parse().unwrap();
    let got = PastLog::card(&[], false, &now);
    assert!(got.unwrap_err().to_string().contains("queue.log"));
    assert_eq!(
        PastLog::card(&[], true, &now).unwrap(),
        Vec::<String>::new(),
        "a log with no lines is empty, not red"
    );
}

const NOW: &str = "2026-10-31T00:55:00+02:00";

#[test]
fn an_antigravity_session_says_antigravity_sonnet_high() {
    let w = World::new("sessions-agy");
    let name = "20261031-100000-build.txt";
    w.answer(name, "103", &[(".source", r#"{"source":"antigravity","model":"claude-sonnet-5-5","effort":"high","out_till":0}"#), (".tokens", "28638\n")]);
    let table = runner_table(
        &w.t.path().join("sessions").join(name).to_string_lossy(),
        "agy -p # Who does what",
    );
    let got = seen(&w, &table, at(NOW));
    let row = &got.runner[0];
    assert_eq!(
        (row.label.as_str(), row.pid.as_str(), row.minutes),
        ("build", "103", 10)
    );
    assert_eq!(row.cost, Ok(Cost::Tokens(28638)));
    let on = row.runs_on.as_ref().unwrap();
    assert_eq!(
        (on.on, on.model.as_str(), on.effort.as_str(), on.out_till),
        (On::Antigravity, "Sonnet 5.5", "high", None)
    );
    assert_eq!(on.words(at(NOW), &zone()), "Antigravity · Sonnet 5.5 high");
    let (state, more, _, red) = sessions::runner_words(row, at(NOW), &zone());
    assert_eq!(
        (state.as_str(), more.as_str(), red),
        (
            "busy 10 min",
            "Antigravity · Sonnet 5.5 high · 28.6k tokens so far",
            false
        )
    );
    w.answer(
        name,
        "103",
        &[(
            ".source",
            r#"{"source":"antigravity","model":"gemini-3.8-flash","effort":"medium","out_till":0}"#,
        )],
    );
    let on = seen(&w, &table, at(NOW)).runner[0].runs_on.clone().unwrap();
    assert_eq!(
        on.words(at(NOW), &zone()),
        "Antigravity · Gemini 3.8 Flash medium"
    );
}

#[test]
fn a_default_model_is_the_one_live_saw_and_an_antigravity_run_does_not_take_a_claude_runs() {
    let w = World::new("sessions-live-model");
    let name = "20261031-100000-build.txt";
    let table = runner_table(
        &w.t.path().join("sessions").join(name).to_string_lossy(),
        "agy -p # Who does what",
    );
    w.answer(
        name,
        "103",
        &[
            (
                ".source",
                r#"{"source":"claude","model":"","effort":"","out_till":0}"#,
            ),
            (".model", "claude-opus-5-5[1m]\n"),
            (".effort", "xhigh\n"),
            (".tokens", "junk\n"),
        ],
    );
    let on = seen(
        &w,
        &runner_table(
            &w.t.path().join("sessions").join(name).to_string_lossy(),
            "claude -p # x",
        ),
        at(NOW),
    )
    .runner[0]
        .runs_on
        .clone()
        .unwrap();
    assert_eq!(on.words(at(NOW), &zone()), "Claude · Opus 5.5 xhigh");
    w.answer(
        name,
        "103",
        &[(
            ".source",
            r#"{"source":"antigravity","model":"claude-sonnet-5-5","effort":"high","out_till":0}"#,
        )],
    );
    let row = seen(&w, &table, at(NOW)).runner[0].clone();
    assert_eq!(
        row.runs_on.unwrap().words(at(NOW), &zone()),
        "Antigravity · Sonnet 5.5 high"
    );
    assert!(
        row.cost.unwrap_err().contains("not a number"),
        "a .tokens file with junk is an error, not 0"
    );
}

#[test]
fn the_newer_answer_wins_when_a_pid_is_used_twice() {
    let w = World::new("sessions-pid-twice");
    let (old, new) = ("20261020-100000-build.txt", "20261031-100000-build.txt");
    w.answer(
        old,
        "103",
        &[
            (
                ".source",
                r#"{"source":"antigravity","model":"claude-opus-5-5","effort":"low","out_till":0}"#,
            ),
            (".tokens", "5\n"),
        ],
    );
    w.answer(new, "103", &[(".source", r#"{"source":"antigravity","model":"claude-sonnet-5-5","effort":"high","out_till":0}"#), (".tokens", "9000\n")]);
    let table = runner_table(
        &w.t.path().join("sessions").join(new).to_string_lossy(),
        "agy -p # x",
    );
    let row = seen(&w, &table, at(NOW)).runner[0].clone();
    assert_eq!(
        (row.cost, row.runs_on.unwrap().effort),
        (Ok(Cost::Tokens(9000)), "high".to_string())
    );
}

fn claude_after_refusal(name: &str, until: i64) -> (World, String) {
    let w = World::new(name);
    let cwd = w.clone.join("dev");
    w.record("103", "sid-r", &cwd, json!({}));
    w.log(&cwd, "sid-r", &[reply("m1", SONNET_5_5, 1_000_000)]);
    let file = "20261031-100000-build.txt";
    let source =
        json!({"source": "claude", "model": "sonnet", "effort": "high", "out_till": until});
    w.answer(file, "103", &[(".source", &source.to_string())]);
    let table = runner_table(
        &w.t.path().join("sessions").join(file).to_string_lossy(),
        "claude -p # Who does what",
    );
    (w, table)
}

#[test]
fn a_claude_session_after_a_refusal_says_out_till_04_41() {
    let (w, table) = claude_after_refusal(
        "sessions-out-today",
        at("2026-10-31T04:41:00+02:00").as_second(),
    );
    let got = seen(&w, &table, at(NOW));
    let on = got.runner[0].runs_on.as_ref().unwrap();
    assert_eq!(
        on.words(at(NOW), &zone()),
        "Claude · Sonnet 5.5 high (Antigravity out till 04:41)"
    );
    let (_, more, _, red) = sessions::runner_words(&got.runner[0], at(NOW), &zone());
    assert_eq!(
        (more.as_str(), red),
        (
            "Claude · Sonnet 5.5 high (Antigravity out till 04:41) · 3.00 M units so far",
            false
        )
    );
    assert_eq!(
        on.words(at("2026-10-31T05:00:00+02:00"), &zone()),
        "Claude · Sonnet 5.5 high"
    );
}

#[test]
fn one_on_another_date_says_fri_6_nov_18_41() {
    let (w, table) = claude_after_refusal(
        "sessions-out-week",
        at("2026-11-06T18:41:42+02:00").as_second(),
    );
    let got = seen(&w, &table, at(NOW));
    let on = got.runner[0].runs_on.as_ref().unwrap();
    assert_eq!(
        on.words(at(NOW), &zone()),
        "Claude · Sonnet 5.5 high (Antigravity out till Fri 6 Nov 18:41)"
    );
}

#[test]
fn the_pid_is_in_the_hover_not_the_row() {
    let (w, table) = claude_after_refusal("sessions-hover", 0);
    let got = seen(&w, &table, at(NOW));
    let (state, more, hover, red) = sessions::runner_words(&got.runner[0], at(NOW), &zone());
    assert!(
        !state.contains("103") && !more.contains("103"),
        "{state} · {more}"
    );
    assert!(hover.contains("pid 103"), "{hover}");
    assert!(!red);
}

#[test]
fn no_source_written_says_source_unknown_in_red() {
    let w = World::new("sessions-nosource");
    let cwd = w.clone.join("dev");
    w.record("103", "sid-s", &cwd, json!({}));
    w.log(&cwd, "sid-s", &[reply("m1", SONNET_5_5, 100)]);
    let name = "20261031-100000-build.txt";
    w.answer(name, "103", &[]);
    let table = runner_table(
        &w.t.path().join("sessions").join(name).to_string_lossy(),
        "claude -p # Who does what",
    );
    let got = seen(&w, &table, at(NOW));
    let row = &got.runner[0];
    assert!(
        row.runs_on
            .as_ref()
            .unwrap_err()
            .starts_with("source unknown"),
        "{:?}",
        row.runs_on
    );
    let (_, more, hover, red) = sessions::runner_words(row, at(NOW), &zone());
    assert!(red && more.starts_with("source unknown"), "{more}");
    assert!(
        hover.contains("pid 103") && hover.contains(".source"),
        "{hover}"
    );
    assert!(
        got.unread().iter().any(|l| l.contains("source unknown")),
        "{:?}",
        got.unread()
    );
    w.answer(
        name,
        "103",
        &[(
            ".source",
            r#"{"source":"mars","model":"x","effort":"low","out_till":0}"#,
        )],
    );
    assert!(seen(&w, &table, at(NOW)).runner[0].runs_on.is_err());
    let none = sessions::read_in(
        &mut Kept::default(),
        &w.dirs(),
        &Err(Error::Failed("ps: exit 1".into())),
        &[],
        &rows(),
        at(NOW),
    );
    assert_eq!(
        (none.runner.len(), none.bad.clone()),
        (0, vec!["Sessions: ps: exit 1".to_string()])
    );
    assert_eq!(none.ps.as_deref(), Some("ps: exit 1"));
}

#[test]
fn the_row_and_in_flight_say_where_the_session_runs_and_red_when_they_cannot() {
    let mut r = saved();
    r["sessions"]["runner"][0]["runs_on"] = json!({"Ok": {"on": "Antigravity", "model": "Sonnet 5.5", "effort": "high", "out_till": null}});
    let mut h = drawn_from(Board::new(r.clone()), WIDE);
    fold(&mut h, "Sessions");
    fold(&mut h, "Tools");
    h.get_by_label("Runs on");
    h.get_by_label("Antigravity · Sonnet 5.5 high");
    h.get_by_label_contains("Antigravity · Sonnet 5.5 high · 0.15 M units so far");
    r["sessions"]["runner"][0]["runs_on"] =
        json!({"Err": "source unknown: 1-build.txt.source is not there"});
    let mut h = drawn_from(Board::new(r), WIDE);
    fold(&mut h, "Sessions");
    fold(&mut h, "Tools");
    h.get_by_label("source unknown");
    h.get_by_label_contains("source unknown · 0.15 M units so far");
    assert!(h.query_by_label_contains("Sonnet 5.5").is_none());
}

#[test]
fn a_session_under_the_second_refactor_worker_is_its_own() {
    let w = World::new("sessions-rust2");
    let table = runner_table(
        &w.t.path().join("sessions/x-build.txt").to_string_lossy(),
        "claude -p # Who does what",
    );
    w.answer("x-build.txt", "103", &[]);
    let panes = [("pr-watch-refactor-2".to_string(), "101".to_string())];
    let got = sessions::read_in(
        &mut Kept::default(),
        &w.dirs(),
        &Ok(ps_lines(&table)),
        &panes,
        &rows(),
        at("2026-10-31T00:55:00+02:00"),
    );
    assert_eq!(got.runner.len(), 1, "{:?}", got.runner);
    assert_eq!(
        got.runner[0].lane, "refactor2",
        "not the feature runner's (the empty lane)"
    );
}

#[test]
fn a_session_under_the_groom_sweep_is_the_sweep() {
    let w = World::new("sessions-sweep");
    let table = runner_table(
        &w.t.path().join("sessions/x-groom.txt").to_string_lossy(),
        "claude -p # Who does what",
    );
    w.answer("x-groom.txt", "103", &[]);
    let panes = [("pr-watch-groom-sweep".to_string(), "101".to_string())];
    let got = sessions::read_in(
        &mut Kept::default(),
        &w.dirs(),
        &Ok(ps_lines(&table)),
        &panes,
        &rows(),
        at("2026-10-31T00:55:00+02:00"),
    );
    assert_eq!(got.runner.len(), 1, "{:?}", got.runner);
    assert_eq!(got.runner[0].lane, "sweep");
}

#[test]
fn a_session_is_known_by_its_pane_only_from_the_panes_given() {
    let w = World::new("sessions-panes-given");
    let table = runner_table(
        &w.t.path().join("sessions/x-groom.txt").to_string_lossy(),
        "claude -p # Who does what",
    );
    w.answer("x-groom.txt", "103", &[]);
    let lanes = |panes: &[(String, String)]| {
        sessions::read_in(
            &mut Kept::default(),
            &w.dirs(),
            &Ok(ps_lines(&table)),
            panes,
            &rows(),
            at("2026-10-31T00:55:00+02:00"),
        )
        .runner
        .into_iter()
        .map(|r| r.lane)
        .collect::<Vec<_>>()
    };
    let given = [("pr-watch-groom-sweep".to_string(), "101".to_string())];
    assert_eq!(lanes(&given), vec!["sweep".to_string()]);
    assert_eq!(
        lanes(&[]),
        vec![String::new()],
        "no pane given: the feature runner's empty lane, never one read from the machine"
    );
}

#[test]
fn runs_on_names_the_review_after_the_build() {
    let w = World::new("sessions-review");
    let name = "20261031-100000-build.txt";
    let table = runner_table(
        &w.t.path().join("sessions").join(name).to_string_lossy(),
        "claude -p # x",
    );
    let models = vec![
        ModelRow {
            alias: "fable".into(),
            version: "Fable 5.2".into(),
            line: String::new(),
        },
        ModelRow {
            alias: "opus".into(),
            version: "Opus 5.5".into(),
            line: String::new(),
        },
    ];
    let words = |source: &str| {
        w.answer(name, "103", &[(".source", source)]);
        let got = sessions::read_in(
            &mut Kept::default(),
            &w.dirs(),
            &Ok(ps_lines(&table)),
            &[],
            &models,
            at(NOW),
        );
        got.runner[0]
            .runs_on
            .clone()
            .unwrap()
            .words(at(NOW), &zone())
    };
    assert_eq!(
        words(
            r#"{"source":"claude","model":"fable","effort":"high","out_till":0,"review":{"model":"fable","effort":"high"}}"#
        ),
        "Claude · Fable 5.2 high · review Fable 5.2 high"
    );
    assert_eq!(
        words(
            r#"{"source":"claude","model":"fable","effort":"high","out_till":0,"review":{"model":"opus","effort":"high"}}"#
        ),
        "Claude · Fable 5.2 high · review Opus 5.5 high"
    );
    assert_eq!(
        words(r#"{"source":"claude","model":"fable","effort":"high","out_till":0}"#),
        "Claude · Fable 5.2 high"
    );
    let out = at("2026-10-31T04:41:00+02:00").as_second();
    assert_eq!(
        words(&format!(
            r#"{{"source":"claude","model":"opus","effort":"high","out_till":{out},"review":{{"model":"opus","effort":"high"}}}}"#
        )),
        "Claude · Opus 5.5 high · review Opus 5.5 high (Antigravity out till 04:41)"
    );
}

#[test]
fn a_features_worker_session_is_named_for_its_lane() {
    assert_eq!(
        prw_dev::runners::session_name("queue2", "build"),
        "App features build"
    );
}

#[test]
fn a_cloud_session_reads_cloud_default_model_with_its_link_and_needs_no_process() {
    let w = World::new("sessions-cloud");
    let name = "20261201-020000-build.txt";
    let link = "https://claude.ai/code/session_01AB";
    let started = at(NOW).as_second() - 600;
    w.t.file(
        &format!("sessions/{name}.source"),
        &json!({"source": "cloud", "model": "", "effort": "", "link": link}).to_string(),
    );
    w.t.file(
        &format!("sessions/{name}.how"),
        "build · opus max\ntestfix\ntestfix\n",
    );
    w.t.file(&format!("sessions/{name}.cloud"), &format!("{started}\n"));
    let got = seen(&w, "", at(NOW));
    let row = &got.runner[0];
    assert_eq!(
        (row.label.as_str(), row.lane.as_str(), row.minutes),
        ("build", "testfix", 10)
    );
    assert_eq!(row.cost, Ok(Cost::Estimate(None)));
    let on = row.runs_on.as_ref().unwrap();
    assert_eq!((on.on, on.link.as_deref()), (On::Cloud, Some(link)));
    assert_eq!(on.words(at(NOW), &zone()), "Cloud · default model");
    let (_, more, hover, red) = sessions::runner_words(row, at(NOW), &zone());
    assert!(!red && more.contains("Cloud · default model"), "{more}");
    assert!(hover.contains(link), "{hover}");
    assert!(got.unread().is_empty(), "{:?}", got.unread());
    w.t.file(&format!("sessions/{name}.cloud"), "");
    assert!(
        seen(&w, "", at(NOW)).runner.is_empty(),
        "an ended one leaves"
    );
}

#[test]
fn the_row_and_in_flight_of_a_cloud_build_say_cloud_default_model_with_the_link() {
    let mut r = saved();
    r["sessions"]["runner"][0]["runs_on"] = json!({"Ok": {"on": "Cloud", "model": "", "effort": "", "out_till": null, "link": "https://claude.ai/code/session_01AB"}});
    r["sessions"]["runner"][0]["cost"] = json!({"Ok": {"Estimate": 0.6}});
    let mut h = drawn_from(Board::new(r), WIDE);
    fold(&mut h, "Sessions");
    fold(&mut h, "Tools");
    h.get_by_label("Runs on");
    h.get_by_label("Cloud · default model");
    h.get_by_label_contains("Cloud · default model · about 0.6 M units");
    h.get_by_label("Cloud session");
}

#[test]
fn the_first_word_names_the_step_the_source_file_holds() {
    let cases = [
        (
            r#","step":"subscription""#,
            Some("subscription"),
            "Claude subscription",
        ),
        (r#","step":"api""#, Some("api"), "Claude API credit"),
        (r#","step":"antigravity""#, Some("antigravity"), "Claude"),
        (r#","step":"other""#, None, "Claude"),
        ("", None, "Claude"),
    ];
    for (n, (field, step, first)) in cases.iter().enumerate() {
        let w = World::new(&format!("sessions-step-{n}"));
        let name = "20261031-100000-build.txt";
        let source = format!(
            r#"{{"source":"claude"{field},"model":"sonnet","effort":"high","out_till":0}}"#
        );
        w.record("103", "sid-c", &w.clone.join("dev"), json!({}));
        w.answer(name, "103", &[(".source", source.as_str())]);
        let table = runner_table(
            &w.t.path().join("sessions").join(name).to_string_lossy(),
            "claude -p # Who does what",
        );
        let got = seen(&w, &table, at(NOW));
        let on = got.runner[0].runs_on.as_ref().unwrap();
        assert_eq!(on.step.as_deref(), *step, "{field}");
        assert_eq!(
            on.words(at(NOW), &zone()),
            format!("{first} · Sonnet 5.5 high"),
            "{field}"
        );
    }
}

#[test]
fn agy_runs_on_words_uses_step_short_name() {
    for (step, expected) in [
        ("antigravity-gemini-subscription", "Antigravity Gemini"),
        ("antigravity-claude-subscription", "Antigravity Claude"),
        ("antigravity-gemini-api", "Antigravity Gemini API"),
    ] {
        let w = World::new(&format!("sessions-agy-{step}"));
        let name = "20261031-100000-build.txt";
        let source = format!(
            r#"{{"source":"antigravity","step":"{step}","model":"gemini-4-neon","effort":"high","out_till":0}}"#
        );
        w.record("103", "sid-a", &w.clone.join("dev"), json!({}));
        w.answer(name, "103", &[(".source", source.as_str())]);
        let table = runner_table(
            &w.t.path().join("sessions").join(name).to_string_lossy(),
            "agy -p # Who does what",
        );
        let got = seen(&w, &table, at(NOW));
        let on = got.runner[0].runs_on.as_ref().unwrap();
        assert_eq!(
            on.words(at(NOW), &zone()),
            format!("{expected} · Gemini 4 Neon high")
        );
    }
}

#[test]
fn in_flight_card_runs_on_shows_skip_why_when_present_and_none_when_absent() {
    let why = "Claude subscription skipped: usage gate (31.3 % of the week is used, the calendar is at 11.4 %)";
    let mut r = saved();
    r["sessions"]["runner"][0]["runs_on"] = json!({
        "Ok": {
            "on": "Antigravity",
            "model": "Gemini 4 Neon",
            "effort": "high",
            "out_till": null,
            "step": "antigravity-gemini-subscription",
            "skip_why": why
        }
    });
    let mut h = drawn_from(Board::new(r.clone()), WIDE);
    fold(&mut h, "Tools");
    h.get_by_label("Runs on");
    h.get_by_label("Antigravity Gemini · Gemini 4 Neon high");
    h.get_by_label(why);

    r["sessions"]["runner"][0]["runs_on"] = json!({
        "Ok": {
            "on": "Claude",
            "model": "Opus 5.5",
            "effort": "high",
            "out_till": null,
            "step": "subscription"
        }
    });
    let mut h = drawn_from(Board::new(r), WIDE);
    fold(&mut h, "Tools");
    h.get_by_label("Runs on");
    h.get_by_label("Claude subscription · Opus 5.5 high");
    assert!(h
        .query_by_label_contains("Claude subscription skipped")
        .is_none());
}

#[test]
fn interactive_agy_in_pr_watch_appears_in_yours_while_non_interactive_and_runners_are_excluded() {
    let w = World::new("sessions-agy-yours");
    let answer = w.t.path().join("sessions/20261210-120000-build.txt");
    w.answer(
        "20261210-120000-build.txt",
        "103",
        &[
            (
                ".source",
                r#"{"source":"antigravity","model":"claude-sonnet-5-5","effort":"high","out_till":0}"#,
            ),
            (".tokens", "100\n"),
        ],
    );
    let table = format!(
        "{}  201     1    05:00 /opt/homebrew/bin/agy -i Fix the   board\n  202     1    02:00 agy\n  203     1    02:00 agy --hub\n  204     1    02:00 agy-watchdog\n  205     1    02:00 agy -p non-interactive\n  206     1    02:00 agy --name pr-watch-session\n",
        runner_table(&answer.to_string_lossy(), "agy -p # runner")
    );
    let cwd_map: std::collections::BTreeMap<String, String> = [
        ("201", w.clone.to_string_lossy().into_owned()),
        ("202", w.work.join("tools-1").to_string_lossy().into_owned()),
        ("203", w.clone.to_string_lossy().into_owned()),
        ("204", w.clone.to_string_lossy().into_owned()),
        ("205", w.clone.to_string_lossy().into_owned()),
        ("206", w.clone.to_string_lossy().into_owned()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let got = sessions::read_with_cwds(
        &mut Kept::default(),
        &w.dirs(),
        &Ok(ps_lines(&table)),
        &[],
        &rows(),
        at(NOW),
        &|_| cwd_map.clone(),
    );
    let yours: Vec<(&str, &str, i64)> = got
        .yours
        .iter()
        .map(|s| (s.pid.as_str(), s.name.as_str(), s.minutes))
        .collect();
    assert_eq!(
        yours,
        vec![("201", "Fix the board", 5), ("202", "agy (tools-1)", 2)]
    );
    assert!(got.others.is_empty(), "{:?}", got.others);
    assert!(got.cleanup.is_empty(), "{:?}", got.cleanup);
}

#[test]
fn interactive_agy_in_another_folder_appears_in_others() {
    let w = World::new("sessions-agy-others");
    let other_dir = w.home.join("code/service-orders");
    let table = "  301     1    03:00 agy\n";
    let cwd_map: std::collections::BTreeMap<String, String> =
        [("301".to_string(), other_dir.to_string_lossy().into_owned())]
            .into_iter()
            .collect();
    let got = sessions::read_with_cwds(
        &mut Kept::default(),
        &w.dirs(),
        &Ok(ps_lines(table)),
        &[],
        &rows(),
        at(NOW),
        &|_| cwd_map.clone(),
    );
    assert!(got.yours.is_empty(), "{:?}", got.yours);
    assert_eq!(got.others.len(), 1);
    assert_eq!(got.others[0].pid, "301");
    assert_eq!(got.others[0].name, "agy (service-orders)");
    assert_eq!(got.others[0].folder, "~/code/service-orders");
    assert_eq!(got.others[0].minutes, 3);
}
