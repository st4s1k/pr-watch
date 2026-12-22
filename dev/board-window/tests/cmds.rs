mod awaited;
mod chatsize;
mod devsetup;
mod limited;
mod pausehelp;
mod say;
mod sessionmux;
mod sonar;
mod sonarissues;
mod sonarscan;
mod usage;

use prw_dev::cmds;
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::session::masters::Masters;
use prw_dev::{Runner, Shell};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const NEON: &str = "gemini-4-neon";

fn tools(name: &str) -> PathBuf {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cmds-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("state")).unwrap();
    dir
}

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(std::string::ToString::to_string).collect()
}

fn press(tools: &Path, w: &[&str]) -> Result<String, String> {
    cmds::run(tools, &words(w), true)
        .expect("a moved command")
        .map_err(|why| why.to_string())
}

fn json_of(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn log(tools: &Path) -> String {
    fs::read_to_string(tools.join("state/queue.log")).unwrap_or_default()
}

#[test]
fn gate_set_writes_the_change_over_the_file() {
    let t = tools("gate");
    fs::write(t.join("state/gate.json"), r#"{"mode":"whole","keep":3}"#).unwrap();
    press(&t, &["gate-set", r#"{"mode":"calendar"}"#]).unwrap();
    assert_eq!(
        json_of(&t.join("state/gate.json")),
        json!({"mode": "calendar", "keep": 3})
    );
    assert!(
        cmds::files::names(&t.join("state"))
            .iter()
            .all(|n| Path::new(n).extension().is_none_or(|e| e != "tmp")),
        "a temp file is left in the state folder"
    );
}

#[test]
fn gate_set_refuses_an_unknown_mode() {
    let t = tools("gate-bad");
    fs::write(t.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    let why = press(&t, &["gate-set", r#"{"mode":"sometimes"}"#]).unwrap_err();
    assert!(
        why.starts_with("mode is one of whole, workdays, calendar"),
        "{why}"
    );
    assert_eq!(
        fs::read_to_string(t.join("state/gate.json")).unwrap(),
        r#"{"mode":"whole"}"#
    );
    assert!(press(&t, &["gate-set", "[1]"])
        .unwrap_err()
        .starts_with("usage:"));
}

#[test]
fn lane_mark_keeps_the_other_marks_under_the_lanes_id() {
    let t = tools("mark");
    fs::write(t.join("state/lane-app.json"), r#"{"seen":"S\n"}"#).unwrap();
    press(&t, &["lane-mark", "queue", "doneSeen", "T"]).unwrap();
    assert_eq!(
        json_of(&t.join("state/lane-app.json")),
        json!({"seen": "S\n", "doneSeen": "T\n"})
    );
    assert!(!t.join("state/lane-app.json.lock.d").exists());
    let why = press(&t, &["lane-mark", "queue", "nope", "T"]).unwrap_err();
    assert!(why.starts_with("usage:"), "{why}");
}

#[test]
fn set_setting_writes_the_lane_by_its_id_and_says_who() {
    let t = tools("setting");
    press(&t, &["set-setting", "bugs", "build.effort", "high"]).unwrap();
    press(&t, &["set-setting", "bugs", "workflows", "true"]).unwrap();
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            "subscription",
            "build",
            "XL",
            "effort",
            "max",
        ],
    )
    .unwrap();
    let said = log(&t);
    assert!(
        said.contains("setting: bugs build.effort: by-size → high, by you, on the board"),
        "{said}"
    );
    assert!(
        said.contains("setting: bugs workflows: off → on, by you, on the board"),
        "{said}"
    );
    assert!(
        said.contains(
            "setting: by size subscription build XL effort: high → max, by you, on the board"
        ),
        "{said}"
    );
    assert!(press(&t, &["set-setting", "by-size", "S", "high"])
        .unwrap_err()
        .starts_with("usage:"));
    cmds::run(&t, &words(&["set-setting", "keep-logs-days", "30"]), false)
        .unwrap()
        .unwrap();
    assert!(log(&t)
        .contains("setting: days the logs are kept: 7 → 30, by Claude, from the command line"));
    fs::write(
        t.join("state/sessions.json"),
        r#"{"testfix":{"plan":{"model":"sonnet"}},"keepLogsDays":30,"bugs":{"workflows":true}}"#,
    )
    .unwrap();
    press(&t, &["set-setting", "testfix", "build.model", "haiku"]).unwrap();
    let file = json_of(&t.join("state/sessions.json"));
    assert_eq!(file["tests"]["build"]["model"], "haiku");
    assert_eq!(file["tests"]["plan"]["model"], "sonnet");
    assert!(file.get("testfix").is_none(), "{file}");
    assert_eq!(file["keepLogsDays"], 30);
    assert_eq!(
        file["bugs"],
        json!({"workflows": true}),
        "a lane no press changed keeps its shape"
    );
    assert!(!t.join("state/sessions.json.lock").exists());
    assert!(press(&t, &["set-setting", "keep-logs-days", "3"])
        .unwrap_err()
        .starts_with("usage:"));
}

#[test]
fn set_setting_writes_each_job_and_refuses_a_model_or_source_it_does_not_know() {
    let t = tools("setting-jobs");
    press(&t, &["set-setting", "groom", "model", "sonnet"]).unwrap();
    press(&t, &["set-setting", "docsweep", "effort", "low"]).unwrap();
    press(&t, &["set-setting", "doctor", "source", "subscription"]).unwrap();
    press(&t, &["set-setting", "triage", "effort", "max"]).unwrap();
    let file = json_of(&t.join("state/sessions.json"));
    assert_eq!(file["groom"], json!({"model": "sonnet", "effort": "high"}));
    assert_eq!(
        file["docsweep"],
        json!({"model": "sonnet", "effort": "low"})
    );
    assert_eq!(
        file["doctor"],
        json!({"model": "opus", "effort": "medium", "source": "subscription"})
    );
    assert_eq!(file["triage"], json!({"model": "opus", "effort": "max"}));
    let said = log(&t);
    assert!(
        said.contains("setting: groom model: opus → sonnet, by you, on the board"),
        "{said}"
    );
    assert!(
        said.contains("setting: docsweep effort: medium → low, by you, on the board"),
        "{said}"
    );
    assert!(press(&t, &["set-setting", "groom", "model", "bad model!"])
        .unwrap_err()
        .starts_with("usage:"));
    assert!(press(&t, &["set-setting", "docsweep", "source", "cloudy"])
        .unwrap_err()
        .starts_with("usage:"));
    assert!(press(&t, &["set-setting", "doctor", "effort", "by-size"])
        .unwrap_err()
        .starts_with("usage:"));
}

#[test]
fn set_setting_when_is_refused_for_every_job() {
    let t = tools("setting-when");
    for job in ["release", "docsweep", "tests", "groom", "doctor"] {
        let said = press(&t, &["set-setting", job, "when", "30 19 * * *"]).unwrap_err();
        assert!(
            said.starts_with("usage:") && !said.contains("when"),
            "{job}: {said}"
        );
    }
    assert!(
        press(&t, &["set-setting", "release", "model", "opus"])
            .unwrap_err()
            .starts_with("usage:"),
        "a timer has no model"
    );
}

#[test]
fn set_setting_by_size_writes_both_rows() {
    let t = tools("bysize");
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            "subscription",
            "plan",
            "S",
            "effort",
            "high",
        ],
    )
    .unwrap();
    let file = json_of(&t.join("state/sessions.json"));
    let cell = |model: &str, effort: &str| json!({"model": model, "effort": effort});
    assert_eq!(
        file["bySize"]["subscription"]["plan"],
        json!({"S": cell("sonnet", "high"), "M": cell("opus", "medium"), "L": cell("opus", "high"), "XL": cell("fable", "high")})
    );
    assert_eq!(
        file["bySize"]["subscription"]["build"],
        json!({"S": cell("sonnet", "low"), "M": cell("sonnet", "medium"), "L": cell("sonnet", "high"), "XL": cell("opus", "high")})
    );
    assert_eq!(
        file["bySize"]["subscription"]["review"]["L"],
        cell("opus", "high")
    );
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            "subscription",
            "review",
            "M",
            "effort",
            "max",
        ],
    )
    .unwrap();
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            "subscription",
            "build",
            "S",
            "effort",
            "max",
        ],
    )
    .unwrap();
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            "subscription",
            "plan",
            "XL",
            "model",
            "opus",
        ],
    )
    .unwrap();
    let file = json_of(&t.join("state/sessions.json"));
    assert_eq!(
        file["bySize"]["subscription"]["review"]["M"],
        cell("opus", "max")
    );
    assert_eq!(
        file["bySize"]["subscription"]["build"]["S"]["effort"],
        "max"
    );
    assert_eq!(
        file["bySize"]["subscription"]["plan"]["XL"]["model"],
        "opus"
    );
    let old = why(
        &t,
        &[
            "set-setting",
            "by-size",
            "subscription",
            "plan",
            "S",
            "high",
        ],
    );
    assert!(matches!(old, prw_dev::Error::Usage(_)), "{old:?}");
}

#[test]
fn set_setting_by_size_changes_only_the_table_of_its_source() {
    let t = tools("bysize-per-source");
    let gemini = "antigravity-gemini-subscription";
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            gemini,
            "build",
            "L",
            "effort",
            "xhigh",
        ],
    )
    .unwrap();
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            gemini,
            "plan",
            "M",
            "model",
            "gemini-3.8-flash",
        ],
    )
    .unwrap();
    let file = json_of(&t.join("state/sessions.json"));
    let cell = |model: &str, effort: &str| json!({"model": model, "effort": effort});
    let tables = file["bySize"].as_object().unwrap();
    assert_eq!(
        tables.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "antigravity-claude-api",
            "antigravity-claude-subscription",
            "antigravity-gemini-api",
            "antigravity-gemini-subscription",
            "api",
            "subscription"
        ]
    );
    assert_eq!(
        file["bySize"][gemini]["build"]["L"],
        cell("gemini-pro-orchestrator-neon", "xhigh")
    );
    assert_eq!(
        file["bySize"][gemini]["plan"]["M"],
        cell("gemini-3.8-flash", "medium")
    );
    let claude = json!({"S": cell("sonnet", "medium"), "M": cell("opus", "medium"), "L": cell("opus", "high"), "XL": cell("fable", "high")});
    for word in ["subscription", "api"] {
        assert_eq!(file["bySize"][word]["plan"], claude, "{word}");
    }
    let agy_claude = json!({
        "S": cell("claude-sonnet-5-5", "medium"),
        "M": cell("claude-opus-5-5", "medium"),
        "L": cell("claude-opus-5-5", "high"),
        "XL": cell("claude-opus-5-5", "high")
    });
    for word in ["antigravity-claude-subscription", "antigravity-claude-api"] {
        assert_eq!(file["bySize"][word]["plan"], agy_claude, "{word}");
    }
    assert_eq!(
        file["bySize"]["antigravity-gemini-api"]["plan"],
        json!({"S": cell(NEON, "low"), "M": cell(NEON, "medium"), "L": cell(NEON, "medium"), "XL": cell(NEON, "xhigh")}),
        "the Gemini API source seeds the Claude table through the equal levels"
    );
    assert_eq!(
        file["bySize"][gemini]["build"]["S"],
        cell("gemini-4-neon", "low")
    );
    assert!(log(&t).contains(
        "setting: by size antigravity-gemini-subscription build L effort: high → xhigh, by you, on the board"
    ));
}

#[test]
fn set_setting_by_size_checks_the_model_against_the_list_of_its_source() {
    let t = tools("bysize-lists");
    let refused = |args: &[&str]| {
        let said = why(&t, args);
        assert!(
            matches!(said, prw_dev::Error::Refused(_)),
            "{args:?}: {said:?}"
        );
        said.to_string()
    };
    let said = refused(&[
        "set-setting",
        "by-size",
        "antigravity-gemini-subscription",
        "plan",
        "M",
        "model",
        "claude-opus-5-5",
    ]);
    assert!(said.contains("does not list this model"), "{said}");
    refused(&[
        "set-setting",
        "by-size",
        "antigravity-claude-subscription",
        "plan",
        "M",
        "model",
        NEON,
    ]);
    refused(&[
        "set-setting",
        "by-size",
        "antigravity-gemini-api",
        "build",
        "L",
        "model",
        "gemini-pro-orchestrator-neon",
    ]);
    assert!(
        !t.join("state/sessions.json").exists(),
        "a refused press writes nothing"
    );
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            "antigravity-claude-api",
            "plan",
            "M",
            "model",
            "claude-opus-5-5",
        ],
    )
    .unwrap();
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            "antigravity-gemini-subscription",
            "build",
            "XL",
            "model",
            "gemini-pro-orchestrator",
        ],
    )
    .unwrap();
    for bad in [
        &["set-setting", "by-size", "plan", "S", "effort", "high"][..],
        &[
            "set-setting",
            "by-size",
            "antigravity",
            "plan",
            "S",
            "effort",
            "high",
        ],
        &[
            "set-setting",
            "by-size",
            "cloud",
            "plan",
            "S",
            "effort",
            "high",
        ],
    ] {
        let said = why(&t, bad);
        assert!(
            matches!(said, prw_dev::Error::Usage(_)),
            "{bad:?}: {said:?}"
        );
    }
}

#[test]
fn set_setting_refuses_sonnet_and_haiku_for_the_review_row() {
    let t = tools("review");
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            "subscription",
            "review",
            "M",
            "effort",
            "low",
        ],
    )
    .unwrap();
    let before = fs::read_to_string(t.join("state/sessions.json")).unwrap();
    for model in ["sonnet", "haiku", "claude-haiku-5-5"] {
        assert!(
            press(
                &t,
                &[
                    "set-setting",
                    "by-size",
                    "subscription",
                    "review",
                    "L",
                    "model",
                    model
                ]
            )
            .is_err(),
            "{model}"
        );
    }
    assert!(press(
        &t,
        &[
            "set-setting",
            "by-size",
            "subscription",
            "review",
            "S",
            "model",
            "opus"
        ]
    )
    .is_err());
    assert_eq!(
        fs::read_to_string(t.join("state/sessions.json")).unwrap(),
        before
    );
    press(
        &t,
        &[
            "set-setting",
            "by-size",
            "subscription",
            "review",
            "L",
            "model",
            "opus",
        ],
    )
    .unwrap();
    assert_eq!(
        json_of(&t.join("state/sessions.json"))["bySize"]["subscription"]["review"]["L"]["model"],
        "opus"
    );
}

#[test]
fn api_credit_on_drops_used_up_and_off_keeps_the_record() {
    let t = tools("credit");
    fs::write(
        t.join("state/api-credit.json"),
        r#"{"since":"2026-10-01T00:00:00.000Z","spent":2.5,"sessions":[{"at":"a","usd":1}],"used_up_at":"b","other":1}"#,
    )
    .unwrap();
    press(&t, &["source-switch", "api", "on"]).unwrap();
    let file = json_of(&t.join("state/api-credit.json"));
    let mut keys: Vec<&String> = file.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["sessions", "since", "spent"]);
    assert_eq!(file["spent"], 2.5);
    assert_ne!(file["since"], "2026-10-01T00:00:00.000Z");
    assert!(file["since"].as_str().unwrap().ends_with('Z'));
    assert!(Masters::of(&t.join("state")).is_on(Step::Api));
    press(&t, &["source-switch", "api", "off"]).unwrap();
    assert!(!Masters::of(&t.join("state")).is_on(Step::Api));
    assert_eq!(json_of(&t.join("state/api-credit.json"))["spent"], 2.5);
    assert!(press(&t, &["source-switch", "api", "maybe"])
        .unwrap_err()
        .starts_with("usage:"));
}

#[test]
fn the_credit_used_up_keeps_its_switch_and_says_when_once() {
    let t = tools("usedup");
    let state = t.join("state");
    let now: jiff::Timestamp = "2026-10-24T17:00:00Z".parse().unwrap();
    assert!(!cmds::switches::Switches::used_up(&state, now));
    assert!(!state.join("api-credit.json").exists());
    fs::write(
        state.join("api-credit.json"),
        r#"{"since":"2026-10-01T00:00:00.000Z","spent":2.5,"sessions":[{"at":"a","usd":1.5}]}"#,
    )
    .unwrap();
    fs::write(state.join("api-key.on"), "x").unwrap();
    assert!(cmds::switches::Switches::used_up(&state, now));
    assert!(state.join("api-key.on").exists());
    let kept = json!({"since": "2026-10-01T00:00:00.000Z", "spent": 2.5, "sessions": [{"at": "a", "usd": 1.5}], "used_up_at": "2026-10-24T17:00:00.000Z"});
    assert_eq!(json_of(&state.join("api-credit.json")), kept);
    let later = now + jiff::SignedDuration::from_hours(2);
    assert!(!cmds::switches::Switches::used_up(&state, later));
    assert_eq!(
        json_of(&state.join("api-credit.json"))["used_up_at"],
        "2026-10-24T19:00:00.000Z"
    );
}

#[test]
fn a_used_up_credit_rests_an_hour_and_a_paid_session_ends_it() {
    let t = tools("rests");
    let state = t.join("state");
    let now: jiff::Timestamp = "2026-10-24T17:00:00Z".parse().unwrap();
    let after = |s: i64| now + jiff::SignedDuration::from_secs(s);
    fs::write(state.join("api-key.on"), "x").unwrap();
    assert!(!cmds::switches::Switches::credit_rests(&state, now));
    cmds::switches::Switches::used_up(&state, now);
    assert!(cmds::switches::Switches::credit_rests(
        &state,
        after(59 * 60 + 59)
    ));
    assert!(!cmds::switches::Switches::credit_rests(&state, after(3601)));
    cmds::switches::Switches::spend(&state, 0.0, after(60));
    assert!(cmds::switches::Switches::credit_rests(&state, after(60)));
    cmds::switches::Switches::spend(&state, 0.5, after(120));
    assert!(cmds::switches::Switches::credit_rests(&state, after(120)));
    cmds::switches::Switches::spend(&state, 0.5, after(3700));
    assert!(json_of(&state.join("api-credit.json"))
        .get("used_up_at")
        .is_none());
}

#[test]
fn source_switch_changes_one_source_only() {
    let t = tools("agy");
    let state = t.join("state");
    let waits = [
        "antigravity-gemini-api-until",
        "antigravity-gemini-api-misses",
    ];
    for w in waits {
        fs::write(state.join(w), "9\n").unwrap();
    }
    fs::write(
        state.join("api-credit.json"),
        r#"{"since":"2026-10-01T00:00:00.000Z","spent":2.5,"sessions":[]}"#,
    )
    .unwrap();
    let gemini_api = Step::Agy(Pool::Gemini, Way::Api);
    let before = Masters::of(&state);
    press(&t, &["source-switch", gemini_api.word(), "on"]).unwrap();
    assert_eq!(Masters::of(&state), before.with(gemini_api, true));
    assert!(waits.iter().all(|w| state.join(w).exists()));
    for step in Step::ALL {
        press(&t, &["source-switch", step.word(), "on"]).unwrap();
    }
    assert_eq!(Masters::of(&state), Masters::ALL);
    assert_eq!(json_of(&state.join("api-credit.json"))["spent"], 2.5);
    for step in Step::ALL {
        let was = Masters::of(&state);
        press(&t, &["source-switch", step.word(), "off"]).unwrap();
        assert_eq!(
            Masters::of(&state),
            was.with(step, false),
            "{}",
            step.word()
        );
        press(&t, &["source-switch", step.word(), "on"]).unwrap();
    }
    assert!(press(&t, &["source-switch", "nope", "on"])
        .unwrap_err()
        .starts_with("usage: source-switch"));
    assert!(press(&t, &["source-switch", "api"])
        .unwrap_err()
        .starts_with("usage: source-switch"));
}

#[test]
fn source_switch_on_for_the_google_sign_in_step_drops_its_off_note() {
    let t = tools("agy-way");
    let state = t.join("state");
    fs::write(state.join("antigravity-off.json"), "{}").unwrap();
    press(&t, &["source-switch", "antigravity-gemini-api", "on"]).unwrap();
    assert!(!state.join("antigravity-off.json").exists());
    assert!(!state.join("antigravity.on").exists());
    assert_eq!(
        press(&t, &["source-switch", "antigravity-gemini-api", "key"]).unwrap_err(),
        "usage: source-switch <source word> on|off"
    );
    assert!(Masters::of(&state).is_on(Step::Agy(Pool::Gemini, Way::Api)));
}

#[test]
fn endsession_says_gone_for_a_pid_that_is_no_claude() {
    let t = tools("end");
    let me = std::process::id().to_string();
    assert_eq!(
        press(&t, &["endsession", &me, "runner"]).unwrap(),
        format!("gone {me}")
    );
    assert!(press(&t, &["endsession", &me])
        .unwrap_err()
        .starts_with("usage:"));
}

#[test]
fn a_press_runs_a_moved_command_with_no_shell() {
    let t = tools("shell");
    let shell = Shell { tools: t.clone() };
    shell
        .run(&words(&["gate-set", r#"{"mode":"calendar"}"#]))
        .unwrap();
    assert_eq!(
        json_of(&t.join("state/gate.json")),
        json!({"mode": "calendar"})
    );
}

#[test]
fn an_unknown_name_is_refused_with_no_shell() {
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "nope"])
        .env("PR_WATCH_TOOLS", tools("door"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("prw-dev run: no command nope"));
}

#[test]
fn inbox_take_is_no_command() {
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "inbox-take", "app"])
        .env("PR_WATCH_TOOLS", tools("no-inbox-take"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("prw-dev run: no command inbox-take"));
}

#[test]
fn the_door_runs_a_moved_command_and_prints_help() {
    let t = tools("door-gate");
    let run = |w: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .arg("run")
            .args(w)
            .env("PR_WATCH_TOOLS", &t)
            .output()
            .unwrap()
    };
    assert_eq!(
        run(&["gate-set", r#"{"mode":"calendar"}"#]).status.code(),
        Some(0)
    );
    assert_eq!(
        json_of(&t.join("state/gate.json")),
        json!({"mode": "calendar"})
    );
    assert_eq!(
        run(&["gate-set", "x"]).status.code(),
        Some(2),
        "a usage line is exit 2"
    );
    let help = String::from_utf8_lossy(&run(&["help"]).stdout).to_string();
    assert!(
        help.contains("gate-set <json>")
            && help.contains("endsession <pid>")
            && help.contains("overlap <"),
        "{help}"
    );
}

#[test]
fn a_pid_is_ended_only_while_it_is_still_that_session() {
    use cmds::endsession::EndSession;
    let record = json!({"sessionId": "s1", "startedAt": 1_000_000.0});
    assert!(
        EndSession::rule(&record, "s1", Some(100), 1100.0),
        "started at 1000 s, the record says 1000 s"
    );
    assert!(
        !EndSession::rule(&record, "s2", Some(100), 1100.0),
        "the record names another session"
    );
    assert!(
        !EndSession::rule(&record, "", Some(100), 1100.0),
        "no session id"
    );
    assert!(
        !EndSession::rule(&record, "s1", None, 1100.0),
        "no claude runs by the pid"
    );
    assert!(
        !EndSession::rule(&record, "s1", Some(100), 1300.0),
        "the process started at 1200 s, after the record: the pid was reused"
    );
    assert!(
        !EndSession::rule(&json!({"sessionId": "s1"}), "s1", Some(100), 1100.0),
        "a record with no start time"
    );
}

#[test]
fn is_claude_matches_bare_and_full_paths() {
    use cmds::endsession::EndSession;
    assert!(EndSession::is_claude("claude"));
    assert!(EndSession::is_claude("claude --resume abc"));
    assert!(EndSession::is_claude("/claude"));
    assert!(EndSession::is_claude(
        "/Users/dev/.local/bin/claude --session-id x"
    ));
    assert!(EndSession::is_claude("~/.local/bin/claude --session-id x"));
    assert!(EndSession::is_claude("agy"));
    assert!(EndSession::is_claude("/opt/homebrew/bin/agy"));
    assert!(EndSession::is_claude("  /opt/homebrew/bin/agy --flag  "));
}

#[test]
fn is_claude_rejects_non_cli_commands() {
    use cmds::endsession::EndSession;
    assert!(!EndSession::is_claude(""));
    assert!(!EndSession::is_claude("   "));
    assert!(!EndSession::is_claude("vim /tmp/claude"));
    assert!(!EndSession::is_claude("vim /opt/homebrew/bin/agy"));
    assert!(!EndSession::is_claude("claude-helper --flag"));
    assert!(!EndSession::is_claude("/usr/bin/my-claude"));
    assert!(!EndSession::is_claude("/usr/bin/python3 agy"));
}

#[test]
fn update_record_on_a_new_path_writes_the_closures_record_and_leaves_no_tmp() {
    let t = tools("update-record");
    let path = t.join("state/record.json");
    cmds::files::update_record(&path, |r| {
        r.insert("step".into(), json!("built"));
        r.insert("tries".into(), json!(2));
    })
    .unwrap();
    assert_eq!(json_of(&path), json!({"step": "built", "tries": 2}));
    let names = cmds::files::names(&t.join("state"));
    assert_eq!(names, vec!["record.json".to_string()]);
}

#[test]
fn put_unique_writes_the_text_and_leaves_no_tmp() {
    let t = tools("put-unique");
    let path = t.join("state/gate.json");
    cmds::files::put_unique(&path, "{}").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
    assert_eq!(
        cmds::files::names(&t.join("state")),
        vec!["gate.json".to_string()]
    );
}

#[test]
fn put_unique_that_cannot_rename_answers_the_error_and_leaves_no_tmp() {
    let t = tools("put-unique-fails");
    let path = t.join("state/gate.json");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("kept"), "x").unwrap();
    assert!(cmds::files::put_unique(&path, "{}").is_err());
    assert_eq!(
        cmds::files::names(&t.join("state")),
        vec!["gate.json".to_string()],
        "a temp file is left beside the target"
    );
}

#[test]
fn the_lock_waits_for_a_live_holder_and_takes_over_a_dead_one() {
    let t = tools("lock");
    let lock = t.join("state/x.lock.d");
    fs::create_dir_all(&lock).unwrap();
    fs::write(lock.join("pid"), "2147483000").unwrap();
    assert_eq!(cmds::files::with_lock(&lock, || 7).unwrap(), 7);
    assert!(!lock.exists(), "let go after");
    fs::create_dir_all(&lock).unwrap();
    fs::write(lock.join("pid"), std::process::id().to_string()).unwrap();
    let held = lock.clone();
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        fs::remove_dir_all(held).unwrap();
    });
    let start = std::time::Instant::now();
    cmds::files::with_lock(&lock, || ()).unwrap();
    assert!(
        start.elapsed() >= std::time::Duration::from_millis(250),
        "it did not wait"
    );
    release.join().unwrap();
}

#[test]
fn set_setting_keeps_the_keys_of_a_lane_it_does_not_know() {
    let t = tools("workers");
    fs::write(
        t.join("state/sessions.json"),
        r#"{"refactor":{"workers":1,"plan":{"model":"opus"}}}"#,
    )
    .unwrap();
    press(&t, &["set-setting", "refactor", "plan.model", "haiku"]).unwrap();
    let file = json_of(&t.join("state/sessions.json"));
    assert_eq!(file["refactor"]["workers"], 1);
    assert_eq!(file["refactor"]["plan"]["model"], "haiku");
}

#[test]
fn overlap_names_the_queued_items_that_share_files() {
    let repo =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("overlap-{}", std::process::id()));
    let _ = fs::remove_dir_all(&repo);
    let t = repo.join("dev");
    for f in ["bin/a.rs", "bin/b.rs", "dev/runner/x.mjs"] {
        fs::create_dir_all(repo.join(f).parent().unwrap()).unwrap();
        fs::write(repo.join(f), "x").unwrap();
    }
    let git = |a: &[&str]| {
        assert!(Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(a)
            .status()
            .unwrap()
            .success());
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    let item = |lane: &str, id: &str, names: &str| {
        let dir = t.join("queue").join(lane);
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(t.join("queue/items")).unwrap();
        let json = json!({"id": id, "title": format!("Title {id}"), "size": "S", "kind": "feature", "lane": lane.rsplit('/').next().unwrap(), "content": [format!("items/{id}.md")]});
        fs::write(dir.join(format!("{id}.json")), json.to_string()).unwrap();
        fs::write(t.join(format!("queue/items/{id}.md")), names).unwrap();
    };
    item("tools", "t1", "Edit runner/x.mjs.");
    item(
        "app",
        "a1",
        "Edit bin/a.rs and ./bin/b.rs, not ../bin/c.rs.",
    );
    item("app", "a2", "Edit bin/a.rs and bin/missing.rs.");
    item("bugs", "b1", "Edit README.");
    item("later/tools", "l1", "Edit bin/a.rs.");
    let run = |w: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .arg("run")
            .args(w)
            .env("PR_WATCH_TOOLS", &t)
            .env("PR_WATCH_REPO", &repo)
            .output()
            .unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).trim().to_string(),
        )
    };
    assert_eq!(
        run(&["overlap", "a1"]),
        (
            Some(0),
            "app/a2 (Title a2): bin/a.rs\ntools/l1 later (Title l1): bin/a.rs".to_string()
        )
    );
    assert_eq!(
        run(&["overlap", "t1"]),
        (Some(0), "no queued item names the same files".to_string())
    );
    assert_eq!(
        run(&["overlap", "b1"]),
        (Some(0), "b1 names no file in the repo".to_string())
    );
    assert_eq!(
        run(&["overlap", "Title a2"]).0,
        Some(0),
        "a title start names it too"
    );
    item("app", "a3", "Edit bin/b.rs.");
    fs::write(t.join("queue/app/a3.json"), json!({"id": "a3", "title": "Title a2 and more", "size": "S", "kind": "feature", "lane": "app", "content": ["items/a3.md"]}).to_string()).unwrap();
    assert_eq!(
        run(&["overlap", "Title a2"]).0,
        Some(0),
        "a whole title wins over a longer one that starts with it"
    );
    assert_eq!(
        run(&["overlap", "Title a"]).0,
        Some(1),
        "a start that names several items is refused"
    );
    fs::write(t.join("queue/app/bad.json"), "{").unwrap();
    assert_eq!(run(&["overlap", "nope"]).0, Some(1));
    assert_eq!(run(&["overlap"]).0, Some(2));
}

fn overlap_world(name: &str) -> (PathBuf, PathBuf) {
    let repo = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("overlap-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&repo);
    let t = repo.join("dev");
    fs::create_dir_all(repo.join("bin")).unwrap();
    fs::create_dir_all(t.join("queue/tools")).unwrap();
    fs::create_dir_all(t.join("queue/items")).unwrap();
    fs::write(repo.join("bin/a.rs"), "x").unwrap();
    let ok = |a: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(a)
            .status()
            .unwrap()
            .success()
    };
    assert!(ok(&["init", "-q"]));
    assert!(ok(&["add", "-A"]));
    for id in ["item-x1", "x2", "item-x2"] {
        let json = json!({"id": id, "title": format!("T {id}"), "size": "S", "kind": "feature", "lane": "tools", "content": [format!("items/{id}.md")]});
        fs::write(t.join(format!("queue/tools/{id}.json")), json.to_string()).unwrap();
        fs::write(t.join(format!("queue/items/{id}.md")), "Edit bin/a.rs.").unwrap();
    }
    (repo, t)
}

fn overlap_run(repo: &Path, t: &Path, arg: &str) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "overlap", arg])
        .env("PR_WATCH_TOOLS", t)
        .env("PR_WATCH_REPO", repo)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).trim().to_string(),
        String::from_utf8_lossy(&out.stderr).trim().to_string(),
    )
}

#[test]
fn overlap_finds_an_item_by_its_bare_id() {
    let (repo, t) = overlap_world("bare");
    let bare = overlap_run(&repo, &t, "x1");
    assert_eq!(bare.0, Some(0));
    assert_eq!(bare, overlap_run(&repo, &t, "item-x1"));
}

#[test]
fn overlap_takes_the_id_as_given_before_the_prefixed_one() {
    let (repo, t) = overlap_world("given");
    let got = overlap_run(&repo, &t, "x2");
    assert_eq!(got.0, Some(0));
    assert!(got.1.contains("tools/item-x1"), "{got:?}");
    assert!(got.1.contains("tools/item-x2"), "{got:?}");
    assert!(!got.1.contains("tools/x2 "), "{got:?}");
}

#[test]
fn overlap_says_no_item_named_when_none_matches() {
    let (repo, t) = overlap_world("none");
    let got = overlap_run(&repo, &t, "nope");
    assert_eq!(got.0, Some(1));
    assert!(got.2.contains("overlap: no item named nope"), "{got:?}");
}

#[test]
fn gate_set_says_what_changed_and_who() {
    let t = tools("gate-says");
    fs::write(
        t.join("state/gate.json"),
        r#"{"mode":"workdays","keep":10}"#,
    )
    .unwrap();
    press(&t, &["gate-set", r#"{"mode":"calendar"}"#]).unwrap();
    assert!(
        log(&t).contains("setting: usage gate: mode workdays → calendar, by you, on the board\n"),
        "{}",
        log(&t)
    );
    press(&t, &["gate-set", r#"{"mode":"calendar","keep":10}"#]).unwrap();
    assert_eq!(
        log(&t).lines().count(),
        1,
        "a call that changes nothing says nothing"
    );
    press(&t, &["gate-set", r#"{"keep":8,"budget":5}"#]).unwrap();
    assert!(
        log(&t).contains("mode calendar → calendar, budget unset → 5, keep 10 → 8, by you"),
        "{}",
        log(&t)
    );
    cmds::run(&t, &words(&["gate-set", r#"{"keep":9}"#]), false)
        .unwrap()
        .unwrap();
    assert!(
        log(&t)
            .trim_end()
            .ends_with("keep 8 → 9, by Claude, from the command line"),
        "{}",
        log(&t)
    );
}

#[test]
fn source_picks_a_runners_source_runner_is_the_feature_runners_lane_a_wrong_word_writes_nothing() {
    let t = tools("source");
    let source = |lane: &str| json_of(&t.join("state/sessions.json"))[lane]["source"].clone();
    press(&t, &["source", "runner", "api"]).unwrap();
    assert_eq!(source("app"), "api");
    press(&t, &["source", "tools", "antigravity"]).unwrap();
    assert_eq!(source("tools"), "antigravity");
    press(&t, &["source", "tools", "api"]).unwrap();
    for bad in [
        vec!["source", "x", "api"],
        vec!["source", "bugs", "x"],
        vec!["source", "bugs"],
        vec!["source"],
        vec!["source", "runner", "cloud"],
    ] {
        assert!(
            press(&t, &bad).unwrap_err().starts_with("usage:"),
            "{bad:?}"
        );
    }
    assert_eq!(
        ["app", "bugs", "tools"].map(source),
        [json!("api"), Value::Null, json!("api")],
        "nothing else written"
    );
}

#[test]
fn a_wrong_errorwatch_call_exits_1_and_says_its_usage() {
    let t = tools("errorwatch-wrong");
    for words in [
        &["run", "errorwatch"][..],
        &["run", "errorwatch", "--list"],
        &["run", "errorwatch", "--outcome", "a"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(words)
            .env("PR_WATCH_TOOLS", &t)
            .env("HOME", &t)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{words:?}");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(
            said.starts_with("errorwatch: the installed PR Watch's new error records")
                && said.contains("--take|--outcome|--back|--settle|--ack|--untake|--clear-shown"),
            "{said}"
        );
        assert_eq!(out.stdout, Vec::<u8>::new());
    }
    assert!(!t.join("state/errors.json").exists());
}

#[test]
fn a_clear_press_takes_the_decided_entries_out_with_no_node() {
    let t = tools("errorwatch-clear");
    fs::create_dir_all(t.join("state")).unwrap();
    fs::write(t.join("state/errors.json"), json!([{"id": "a", "outcome": {"kind": "network"}}, {"id": "b", "outcome": null}, {"id": "c", "outcome": {"kind": "bug"}}]).to_string()).unwrap();
    assert_eq!(
        press(&t, &["errorwatch", "--clear-shown", "a", "b"]),
        Ok("1".to_string())
    );
    let left: Vec<Value> = json_of(&t.join("state/errors.json"))
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].clone())
        .collect();
    assert_eq!(left, ["b", "c"]);
    assert!(!t.join("state/.errors-told.json.lock.d").exists());
    assert!(press(&t, &["errorwatch", "--nope"]).is_err());
}

#[test]
fn the_lock_is_let_go_when_its_holder_fails() {
    let t = tools("lock-panic");
    let lock = t.join("state/x.lock.d");
    let failed =
        std::panic::catch_unwind(|| cmds::files::with_lock(&lock, || panic!("the read failed")));
    assert!(failed.is_err());
    assert!(!lock.exists(), "the lock stayed");
    assert_eq!(cmds::files::with_lock(&lock, || 7).unwrap(), 7);
}

#[test]
fn the_board_error_keeps_its_words_and_exit_codes() {
    use prw_dev::error::IoAt;
    use prw_dev::Error;
    let missing = Err::<(), _>(std::io::Error::from(std::io::ErrorKind::NotFound))
        .at("a.json")
        .unwrap_err();
    assert_eq!(missing.to_string(), "a.json: entity not found");
    assert_eq!(missing.exit_code(), 1);
    let usage = "usage: prw-dev run source <runner> <value>";
    assert_eq!(Error::Usage(usage.into()).to_string(), usage);
    assert_eq!(
        Error::Waits("Build waits for room: 98 %".into()).to_string(),
        "Build waits for room: 98 %"
    );
    assert_eq!(
        Error::Refused("no such item".into()).to_string(),
        "no such item"
    );
    assert_eq!(Error::Failed("HTTP 500".into()).to_string(), "HTTP 500");
    assert_eq!(Error::Part("held".into()).to_string(), "held");
    assert_eq!(
        serde_json::to_string(&Error::Failed("x".into())).unwrap(),
        "\"x\""
    );
    assert_eq!(Error::Usage("u".into()).exit_code(), 2);
    assert_eq!(Error::Waits("w".into()).exit_code(), 2);
    assert_eq!(Error::Refused("r".into()).exit_code(), 1);
    assert_eq!(Error::Failed("f".into()).exit_code(), 1);
    assert_eq!(Error::Part("p".into()).exit_code(), 1);
    assert_eq!(Error::Part("usage: x".into()).exit_code(), 2);
    assert_eq!(Error::Unread("x".into()).to_string(), "x");
    assert_eq!(Error::Unread("x".into()).exit_code(), 1);
    assert_eq!(
        serde_json::to_value(Err::<u8, Error>(Error::Unread("x".into()))).unwrap(),
        serde_json::json!({"Err": "x"})
    );
    let item = Error::Item {
        rel: "queued/app/a.json".into(),
        why: "id is null".into(),
    };
    assert_eq!(item.to_string(), "queued/app/a.json: id is null");
    assert_eq!(item.exit_code(), 1);
    let lane = Error::WrongLane {
        rel: "queued/app/a.json".into(),
        lane: "bugs".into(),
        folder: "app".into(),
    };
    assert_eq!(
        lane.to_string(),
        "queued/app/a.json: lane \"bugs\" but its folder is app"
    );
    assert_eq!(lane.exit_code(), 1);
}

#[test]
fn an_error_read_again_keeps_its_variant_words_and_cause() {
    use prw_dev::error::IoAt;
    use prw_dev::Error;
    assert!(
        matches!(Error::Failed("ps: exit 1".into()).again(), Error::Failed(w) if w == "ps: exit 1")
    );
    assert!(
        matches!(Error::Unread("not JSON".into()).again(), Error::Unread(w) if w == "not JSON")
    );
    let io = Err::<(), _>(std::io::Error::from(std::io::ErrorKind::NotFound))
        .at("PRW_PS")
        .unwrap_err();
    match io.again() {
        Error::IoAt { at, source } => assert_eq!(
            (at.as_str(), source.kind()),
            ("PRW_PS", std::io::ErrorKind::NotFound)
        ),
        other => panic!("the io error lost its variant: {other}"),
    }
    let json = serde_json::from_str::<u8>("{").unwrap_err();
    let (words, again) = (json.to_string(), Error::Json(json).again());
    assert!(matches!(again, Error::Json(_)));
    assert_eq!(again.to_string(), words);
}

fn why(t: &Path, w: &[&str]) -> prw_dev::Error {
    cmds::run(t, &words(w), false)
        .expect("a moved command")
        .unwrap_err()
}

#[test]
fn set_setting_side_by_side_and_source_keep_their_exit_codes() {
    use prw_dev::Error;
    let t = tools("exitcodes");
    let wrong = why(&t, &["set-setting", "by-size", "S", "high"]);
    assert!(matches!(wrong, Error::Usage(_)), "{wrong:?}");
    assert_eq!(wrong.exit_code(), 2);
    assert!(wrong.to_string().starts_with("usage: set-setting"));
    let sonnet = why(
        &t,
        &[
            "set-setting",
            "by-size",
            "subscription",
            "review",
            "L",
            "model",
            "sonnet",
        ],
    );
    assert!(matches!(sonnet, Error::Refused(_)), "{sonnet:?}");
    assert_eq!(sonnet.exit_code(), 1);
    assert_eq!(
        sonnet.to_string(),
        "by size subscription review L model \"sonnet\": a review never runs on Sonnet or Haiku"
    );
    let bare = why(&t, &["side-by-side"]);
    assert!(matches!(bare, Error::Usage(_)), "{bare:?}");
    assert_eq!(bare.exit_code(), 2);
    let said = bare.to_string();
    assert!(said.starts_with("usage: side-by-side"), "{said}");
    assert!(
        said.contains(
            "side-by-side: error: the following arguments are required: built, mockup, --out"
        ),
        "{said}"
    );
    let cloudy = why(&t, &["source", "bugs", "cloudy"]);
    assert!(matches!(cloudy, Error::Usage(_)), "{cloudy:?}");
    assert_eq!(cloudy.exit_code(), 2);
}

#[test]
fn the_last_commands_keep_their_exit_codes() {
    use prw_dev::Error;
    let t = tools("lastcodes");
    for (call, usage) in [
        (vec!["gate-set", "nope"], "usage:"),
        (vec!["lane-mark", "x", "bad"], "usage:"),
        (vec!["endsession", "1"], "usage:"),
        (vec!["source-switch", "nope"], "usage: source-switch"),
        (vec!["overlap"], "usage:"),
        (vec!["test-sweep"], "usage:"),
    ] {
        let wrong = why(&t, &call);
        assert!(matches!(wrong, Error::Usage(_)), "{call:?}: {wrong:?}");
        assert_eq!(wrong.exit_code(), 2, "{call:?}");
        assert!(wrong.to_string().starts_with(usage), "{call:?}: {wrong}");
    }
    let mode = why(&t, &["gate-set", r#"{"mode":"x"}"#]);
    assert!(matches!(mode, Error::Refused(_)), "{mode:?}");
    assert_eq!(mode.exit_code(), 1);
    assert!(mode.to_string().starts_with("mode is one of"), "{mode}");
}

#[test]
fn groom_check_and_queuedir_keep_their_exit_codes() {
    use prw_dev::Error;
    let t = tools("exitcodes-queue");
    let wrong = why(&t, &["groom-check", "nope"]);
    assert!(matches!(wrong, Error::Usage(_)), "{wrong:?}");
    assert_eq!(wrong.exit_code(), 2);
    assert!(wrong.to_string().starts_with("usage: groom-check"));
    let refused = why(&t, &["queuedir", "no-such-verb"]);
    assert!(matches!(refused, Error::Refused(_)), "{refused:?}");
    assert_eq!(refused.exit_code(), 1);
    assert!(refused
        .to_string()
        .starts_with("queuedir: the queue as a folder"));
}

#[test]
fn target_sweep_keeps_its_exit_code() {
    use prw_dev::Error;
    let t = tools("sweep-exit");
    let wrong = why(&t, &["target-sweep", "nope"]);
    assert!(matches!(wrong, Error::Usage(_)), "{wrong:?}");
    assert_eq!(wrong.exit_code(), 2);
    assert!(wrong
        .to_string()
        .starts_with("usage: prw-dev run target-sweep"));
}

#[test]
fn a_press_that_ends_with_code_2_is_the_part_words_not_a_wrong_call() {
    use prw_dev::cmds::told::Told;
    use prw_dev::Error;
    let refusal = Told::failed(2, "\"X\" is not high".into())
        .press()
        .unwrap_err();
    assert!(matches!(refusal, Error::Part(_)), "{refusal:?}");
    assert_eq!(refusal.to_string(), "\"X\" is not high");
    assert!(matches!(
        Told::failed(1, "no".into()).press(),
        Err(Error::Part(_))
    ));
}

#[test]
fn set_setting_workers_writes_a_number_and_refuses_builders() {
    let t = tools("workers-count");
    fs::write(
        t.join("state/sessions.json"),
        r#"{"bugs":{"workflows":true}}"#,
    )
    .unwrap();
    press(&t, &["set-setting", "bugs", "workers", "3"]).unwrap();
    let file = json_of(&t.join("state/sessions.json"));
    assert_eq!(file["bugs"]["workers"], 3, "a number, not text");
    assert_eq!(
        file["bugs"]["workflows"], true,
        "the lane's other keys stay"
    );
    assert!(
        log(&t).contains("setting: bugs workers: 1 → 3"),
        "{}",
        log(&t)
    );
    assert!(press(&t, &["set-setting", "bugs", "builders", "2"])
        .unwrap_err()
        .starts_with("usage:"));
    for bad in ["0", "x"] {
        assert!(
            press(&t, &["set-setting", "bugs", "workers", bad])
                .unwrap_err()
                .starts_with("usage:"),
            "{bad}"
        );
    }
    press(&t, &["set-setting", "tools", "workers", "2"]).unwrap();
    assert_eq!(
        json_of(&t.join("state/sessions.json"))["tools"]["workers"],
        2
    );
}

#[test]
fn set_setting_auto_update_is_kept_and_read_back() {
    let t = tools("autoupdate");
    let read = |t: &Path| {
        prw_dev::reader::settings::read(
            &mut prw_dev::reader::Kept::default(),
            &t.join("state"),
            &t.join("sessions"),
            &t.join("home"),
        )
        .auto_update
    };
    assert!(read(&t), "no sessions.json: on");
    press(&t, &["set-setting", "auto-update", "off"]).unwrap();
    assert_eq!(
        json_of(&t.join("state/sessions.json"))["autoUpdate"],
        json!(false)
    );
    assert!(!read(&t));
    assert!(
        log(&t).contains("setting: auto-update: on → off"),
        "{}",
        log(&t)
    );
    press(&t, &["set-setting", "auto-update", "on"]).unwrap();
    assert!(read(&t));
    assert!(press(&t, &["set-setting", "auto-update", "maybe"])
        .unwrap_err()
        .starts_with("usage:"));
}

#[test]
fn set_order_adds_moves_changes_and_removes_steps() {
    use prw_dev::reader::sources::{Orders, Pool, Step, Way};
    let cs = Step::Agy(Pool::Claude, Way::Subscription);
    let gs = Step::Agy(Pool::Gemini, Way::Subscription);
    let ca = Step::Agy(Pool::Claude, Way::Api);
    let ga = Step::Agy(Pool::Gemini, Way::Api);
    let (sub, api) = (Step::Subscription, Step::Api);
    let t = tools("setorder");
    let state = t.join("state");
    let orders = || Orders::read(&state).0;
    let lines = || {
        log(&t)
            .lines()
            .filter(|l| l.contains("setting: ") && l.contains(" order: "))
            .count()
    };
    assert_eq!(orders().plan, [cs, gs, sub, api, ca, ga]);
    press(&t, &["set-order", "plan", "remove", "6"]).unwrap();
    assert_eq!(orders().plan, [cs, gs, sub, api, ca]);
    press(&t, &["set-order", "plan", "add", "antigravity-gemini-api"]).unwrap();
    assert_eq!(orders().plan, [cs, gs, sub, api, ca, ga]);
    press(&t, &["set-order", "plan", "up", "3"]).unwrap();
    assert_eq!(orders().plan, [cs, sub, gs, api, ca, ga]);
    press(&t, &["set-order", "plan", "down", "1"]).unwrap();
    assert_eq!(orders().plan, [sub, cs, gs, api, ca, ga]);
    press(&t, &["set-order", "plan", "remove", "6"]).unwrap();
    assert_eq!(orders().plan, [sub, cs, gs, api, ca]);
    assert_eq!(orders().build, [cs, gs, sub, api, ca, ga]);
    assert_eq!(lines(), 5);
    assert!(
        log(&t).contains("setting: plan order: added antigravity-gemini-api, by you, on the board"),
        "{}",
        log(&t)
    );
    let before = fs::read_to_string(state.join("sources.json")).unwrap();
    for bad in [
        &["set-order", "plan", "up", "1"][..],
        &["set-order", "plan", "down", "6"],
        &["set-order", "plan", "remove", "0"],
        &["set-order", "plan", "remove", "9"],
        &["set-order", "build", "add", "antigravity"],
        &["set-order", "build", "add", "antigravity gemini-4-neon"],
        &["set-order", "build", "model", "2", "gemini-3.8-flash"],
        &["set-order", "build", "source", "2", "api"],
        &["set-order", "other", "add", "api"],
        &["set-order", "build", "add", "api"],
    ] {
        assert!(press(&t, bad).is_err(), "{bad:?}");
    }
    assert_eq!(
        fs::read_to_string(state.join("sources.json")).unwrap(),
        before
    );
    assert_eq!(lines(), 5, "invalid calls write no log line");
}

#[test]
fn set_order_over_a_sources_file_that_does_not_parse_is_refused_and_writes_nothing() {
    let t = tools("setorder-broken");
    let file = t.join("state/sources.json");
    fs::write(&file, "{").unwrap();
    for pressed in [
        &["set-order", "pin", "api"][..],
        &["set-order", "gate-fallback", "on"],
        &["set-order", "plan", "remove", "6"],
        &["set-order", "build", "mirror", "off"],
    ] {
        let said = press(&t, pressed).unwrap_err();
        assert!(
            said.contains("state/sources.json: does not parse"),
            "{pressed:?}: {said}"
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), "{", "{pressed:?}");
    }
    assert!(!log(&t).contains("setting: "), "{}", log(&t));
}

#[test]
fn set_order_over_a_sources_file_with_a_bad_pin_is_refused_and_writes_nothing() {
    let t = tools("setorder-bad-pin");
    let file = t.join("state/sources.json");
    let text = r#"{"plan": ["subscription", "api"], "build": ["api"], "pinned": "nonsense"}"#;
    fs::write(&file, text).unwrap();
    let said = press(&t, &["set-order", "plan", "remove", "1"]).unwrap_err();
    assert!(said.contains("pinned"), "{said}");
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    assert!(!log(&t).contains("setting: "), "{}", log(&t));
}

#[test]
fn set_order_with_no_sources_file_writes_the_defaults_with_the_change() {
    use prw_dev::reader::sources::Orders;
    let t = tools("setorder-no-file");
    let state = t.join("state");
    press(&t, &["set-order", "gate-fallback", "on"]).unwrap();
    assert!(state.join("sources.json").exists());
    let (orders, why) = Orders::read(&state);
    assert_eq!(why, None);
    assert!(orders.gate_fallback);
    assert_eq!(orders.plan, Orders::defaults().plan);
}

#[test]
fn set_order_build_mirror_writes_the_flag_and_guards_build() {
    use prw_dev::reader::sources::Orders;
    let t = tools("setorder-mirror");
    let state = t.join("state");
    assert!(Orders::read(&state).0.mirror);
    press(&t, &["set-order", "build", "mirror", "off"]).unwrap();
    assert!(!Orders::read(&state).0.mirror);
    assert_eq!(json_of(&state.join("sources.json"))["mirror"], false);
    press(&t, &["set-order", "build", "remove", "6"]).unwrap();
    press(&t, &["set-order", "build", "mirror", "on"]).unwrap();
    assert!(Orders::read(&state).0.mirror);
    let before = fs::read_to_string(state.join("sources.json")).unwrap();
    let said = why(&t, &["set-order", "build", "add", "antigravity-gemini-api"]).to_string();
    assert!(said.contains("Mirror Plan is on"), "{said}");
    assert!(why(&t, &["set-order", "plan", "mirror", "off"])
        .to_string()
        .starts_with("usage: set-order"));
    assert!(why(&t, &["set-order", "build", "mirror", "maybe"])
        .to_string()
        .starts_with("usage: set-order"));
    assert_eq!(
        fs::read_to_string(state.join("sources.json")).unwrap(),
        before
    );
}

#[test]
fn set_order_gate_fallback_toggles_independent_of_mirror() {
    use prw_dev::reader::sources::Orders;
    let t = tools("setorder-gate-fallback");
    let state = t.join("state");
    assert!(Orders::read(&state).0.mirror);
    assert!(!Orders::read(&state).0.gate_fallback);
    press(&t, &["set-order", "gate-fallback", "on"]).unwrap();
    assert!(Orders::read(&state).0.gate_fallback);
    assert_eq!(json_of(&state.join("sources.json"))["gate_fallback"], true);
    press(&t, &["set-order", "gate-fallback", "off"]).unwrap();
    assert!(!Orders::read(&state).0.gate_fallback);
    assert_eq!(json_of(&state.join("sources.json"))["gate_fallback"], false);
    assert!(why(&t, &["set-order", "gate-fallback", "maybe"])
        .to_string()
        .starts_with("usage: set-order"));
}

#[test]
fn set_order_pin_sets_and_clears_without_touching_lists() {
    use prw_dev::reader::sources::{Orders, Step};
    let t = tools("setorder-pin");
    let state = t.join("state");
    press(&t, &["set-order", "plan", "remove", "6"]).unwrap();
    let before = Orders::read(&state).0;
    assert_eq!(before.pinned, None);

    press(&t, &["set-order", "pin", "subscription"]).unwrap();
    let pinned = Orders::read(&state).0;
    assert_eq!(pinned.pinned, Some(Step::Subscription));
    assert_eq!(pinned.plan, before.plan);
    assert_eq!(pinned.build, before.build);
    assert_eq!(
        json_of(&state.join("sources.json"))["pinned"],
        "subscription"
    );

    press(&t, &["set-order", "pin", "auto"]).unwrap();
    let cleared = Orders::read(&state).0;
    assert_eq!(cleared.pinned, None);
    assert_eq!(cleared.plan, before.plan);
    assert_eq!(cleared.build, before.build);
    assert!(json_of(&state.join("sources.json")).get("pinned").is_none());

    assert!(why(&t, &["set-order", "pin", "banana"])
        .to_string()
        .starts_with("usage: set-order"));
}

#[test]
fn set_order_add_refuses_a_source_already_in_the_order() {
    let t = tools("setorder-add-twice");
    let said = why(&t, &["set-order", "plan", "add", "api"]).to_string();
    assert_eq!(said, "set-order: the plan order already has api");
    press(&t, &["set-order", "plan", "remove", "4"]).unwrap();
    press(&t, &["set-order", "plan", "add", "api"]).unwrap();
}

#[test]
fn set_order_has_no_source_subcommand() {
    let t = tools("setorder-no-source");
    let said = why(&t, &["set-order", "plan", "source", "1", "api"]).to_string();
    assert!(said.starts_with("usage: set-order"), "{said}");
    assert!(!said.contains("source <n>"), "{said}");
}

#[test]
fn set_order_exclude_returns_usage() {
    let t = tools("setorder-no-exclude");
    for bad in [
        &["set-order", "exclude", "api", "add", "haiku"][..],
        &[
            "set-order",
            "exclude",
            "antigravity",
            "remove",
            "gemini-4-hydrogen",
        ],
    ] {
        let said = why(&t, bad).to_string();
        assert!(said.starts_with("usage: set-order"), "{bad:?}: {said}");
        assert!(!said.contains("exclude"), "{said}");
    }
}

#[test]
fn set_setting_writes_per_source_job_cells_and_refuses_unknown_source_or_unlisted_model() {
    let t = tools("setsetting-job-cells");
    let state = t.join("state");
    fs::write(
        state.join("agy-models.json"),
        json!({
            "at": 1_800_000_000,
            "err": "",
            "models": [
                {"value": "gemini-4-neon", "name": "Gemini 4 Neon", "efforts": ["low", "medium", "high", "xhigh"]},
                {"value": "claude-sonnet-5-5", "name": "Claude Sonnet 5.5", "efforts": ["low", "medium", "high"]}
            ]
        })
        .to_string(),
    )
    .unwrap();
    press(
        &t,
        &[
            "set-setting",
            "groom",
            "antigravity-gemini-subscription",
            "model",
            "gemini-4-neon",
        ],
    )
    .unwrap();
    press(
        &t,
        &[
            "set-setting",
            "groom",
            "antigravity-gemini-subscription",
            "effort",
            "high",
        ],
    )
    .unwrap();
    press(
        &t,
        &["set-setting", "retry", "subscription", "model", "sonnet"],
    )
    .unwrap();
    press(&t, &["set-setting", "queue-add", "api", "effort", "medium"]).unwrap();
    let file = json_of(&state.join("sessions.json"));
    assert_eq!(
        file["groom"]["sources"]["antigravity-gemini-subscription"],
        json!({"model": "gemini-4-neon", "effort": "high"})
    );
    assert_eq!(
        file["retry"]["sources"]["subscription"],
        json!({"model": "sonnet", "effort": "high"})
    );
    assert_eq!(
        file["queue-add"]["sources"]["api"],
        json!({"model": "sonnet", "effort": "medium"})
    );
    let bad_source = why(&t, &["set-setting", "groom", "moon", "model", "opus"]);
    assert!(
        matches!(bad_source, prw_dev::Error::Refused(_)),
        "{bad_source:?}"
    );
    let unlisted = why(
        &t,
        &[
            "set-setting",
            "groom",
            "antigravity-gemini-subscription",
            "model",
            "gemini-9-gone",
        ],
    );
    assert!(
        matches!(unlisted, prw_dev::Error::Refused(_)),
        "{unlisted:?}"
    );
    let wrong_pool = why(
        &t,
        &[
            "set-setting",
            "groom",
            "subscription",
            "model",
            "gemini-4-neon",
        ],
    );
    assert!(
        matches!(wrong_pool, prw_dev::Error::Refused(_)),
        "{wrong_pool:?}"
    );
    assert!(press(&t, &["set-setting", "retry", "source", "api"]).is_ok());
    assert!(press(&t, &["set-setting", "queue-add", "source", "api"]).is_ok());
    assert!(press(&t, &["set-setting", "retry", "source", "moon"]).is_err());
}

#[test]
fn set_order_has_no_equal_words_and_the_usage_line_is_the_answer() {
    let t = tools("setorder-no-equal");
    for bad in [
        &[
            "set-order",
            "equal",
            "add",
            "opus",
            "low",
            "gemini-4-neon",
            "low",
        ][..],
        &["set-order", "equal", "set", "1", "to-effort", "high"],
        &["set-order", "equal", "remove", "1"],
    ] {
        let said = why(&t, bad).to_string();
        assert!(said.starts_with("usage: set-order"), "{bad:?}: {said}");
        assert!(!said.contains("equal"), "{said}");
    }
}

#[test]
fn set_setting_runs_on_writes_testfix_only() {
    let t = tools("runs-on");
    press(&t, &["set-setting", "testfix", "runs_on", "cloud"]).unwrap();
    let file = json_of(&t.join("state/sessions.json"));
    assert_eq!(file["tests"]["runs_on"], "cloud");
    for other in ["tools", "bugs", "refactor", "app"] {
        assert!(file.get(other).is_none(), "{other} was written: {file}");
    }
    assert!(log(&t).contains("setting: testfix runs_on: mac → cloud, by you, on the board"));
    press(&t, &["set-setting", "testfix", "build.effort", "high"]).unwrap();
    assert_eq!(
        json_of(&t.join("state/sessions.json"))["tests"]["runs_on"],
        "cloud"
    );
    press(&t, &["set-setting", "testfix", "runs_on", "mac"]).unwrap();
    assert!(json_of(&t.join("state/sessions.json"))["tests"]
        .get("runs_on")
        .is_none());
    assert!(press(&t, &["set-setting", "testfix", "runs_on", "moon"])
        .unwrap_err()
        .starts_with("usage:"));
}

#[test]
fn gate_set_refuses_an_old_mode_word() {
    let t = tools("gate-old");
    fs::write(t.join("state/gate.json"), r#"{"mode":"whole"}"#).unwrap();
    let why = press(&t, &["gate-set", r#"{"mode":"share"}"#]).unwrap_err();
    assert!(
        why.starts_with("mode is one of whole, workdays, calendar"),
        "{why}"
    );
    assert_eq!(
        fs::read_to_string(t.join("state/gate.json")).unwrap(),
        r#"{"mode":"whole"}"#
    );
}

#[test]
fn gate_set_writes_follow_line_as_a_bool_and_refuses_other_words() {
    let t = tools("gate-follow");
    fs::write(
        t.join("state/gate.json"),
        r#"{"mode":"calendar","points":4}"#,
    )
    .unwrap();
    press(&t, &["gate-set", r#"{"follow_line":true}"#]).unwrap();
    assert_eq!(
        json_of(&t.join("state/gate.json")),
        json!({"mode": "calendar", "points": 4, "follow_line": true})
    );
    assert!(log(&t).contains("follow_line unset → true"), "{}", log(&t));
    assert_eq!(log(&t).lines().count(), 1);
    let why = press(&t, &["gate-set", r#"{"follow_line":"yes"}"#]).unwrap_err();
    assert!(why.starts_with("follow_line is true or false"), "{why}");
}

#[test]
fn limit_alert_reports_exhausted_agy_pool() {
    use jiff::Timestamp;
    use prw_dev::cmds::limitalert::LimitAlert;
    use prw_dev::reader::quota::{Limit, Quota, Span};

    let now = Timestamp::from_second(1_760_000_000).unwrap();
    let future = Timestamp::from_second(1_760_003_600).unwrap().to_string();
    let past = Timestamp::from_second(1_759_999_000).unwrap().to_string();
    let exhausted = Quota {
        at: 1_759_999_900,
        limits: vec![Limit {
            family: "Claude 4.5".into(),
            span: Span::FiveHours,
            left: Some(0.0),
            refill: future,
        }],
        error: None,
    };
    let alert = LimitAlert::check(None, "", Some(&exhausted), now).unwrap();
    assert!(alert.contains("Antigravity Claude"), "{alert}");

    let recovered = Quota {
        at: 1_759_999_900,
        limits: vec![Limit {
            family: "Claude 4.5".into(),
            span: Span::FiveHours,
            left: Some(0.0),
            refill: past,
        }],
        error: None,
    };
    assert_eq!(LimitAlert::check(None, "", Some(&recovered), now), None);

    let room = Quota {
        at: 1_759_999_900,
        limits: vec![Limit {
            family: "Claude 4.5".into(),
            span: Span::FiveHours,
            left: Some(40.0),
            refill: Timestamp::from_second(1_760_003_600).unwrap().to_string(),
        }],
        error: None,
    };
    assert_eq!(LimitAlert::check(None, "", Some(&room), now), None);

    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("limitalert-agy-on-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    prw_dev::reader::quota::write_file(&dir, &exhausted);
    assert!(LimitAlert::read_quota(&dir).is_none());
    assert_eq!(
        LimitAlert::check(None, "", LimitAlert::read_quota(&dir).as_ref(), now),
        None
    );
    std::fs::write(dir.join("antigravity.on"), "").unwrap();
    let loaded = LimitAlert::read_quota(&dir);
    assert!(loaded.is_some());
    assert!(LimitAlert::check(None, "", loaded.as_ref(), now)
        .unwrap()
        .contains("Antigravity Claude"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn set_setting_cache_ttl_writes_the_time_and_default_removes_it() {
    let t = tools("cache-ttl");
    fs::write(
        t.join("state/sessions.json"),
        r#"{"tools":{"workflows":true}}"#,
    )
    .unwrap();
    let refused = press(&t, &["set-setting", "tools", "cache-ttl", "10m"]).unwrap_err();
    assert!(
        ["5m", "1h", "default"].iter().all(|w| refused.contains(w)),
        "{refused}"
    );
    let file = || json_of(&t.join("state/sessions.json"));
    press(&t, &["set-setting", "tools", "cache-ttl", "5m"]).unwrap();
    assert_eq!(file()["tools"]["cache-ttl"], "5m");
    assert_eq!(file()["tools"]["workflows"], true);
    press(&t, &["set-setting", "tools", "cache-ttl", "default"]).unwrap();
    assert!(file()["tools"].get("cache-ttl").is_none());
}

#[test]
fn two_writers_of_one_file_each_land_their_text_whole() {
    let t = tools("two-writers");
    let path = t.join("state/shared.json");
    let texts = ["a".repeat(64 * 1024), "b".repeat(64 * 1024)];
    let writers: Vec<_> = texts
        .iter()
        .map(|mine| {
            let path = path.clone();
            let mine = mine.clone();
            let both = texts.clone();
            std::thread::spawn(move || {
                for round in 0..200 {
                    cmds::files::put_unique(&path, &mine)
                        .unwrap_or_else(|e| panic!("write {round} failed: {e}"));
                    let read = fs::read_to_string(&path).unwrap();
                    assert!(
                        both.contains(&read),
                        "write {round}: the file holds {} bytes, not one text whole",
                        read.len()
                    );
                }
            })
        })
        .collect();
    for writer in writers {
        writer.join().unwrap();
    }
    assert_eq!(
        cmds::files::names(&t.join("state")),
        vec!["shared.json".to_string()]
    );
}
