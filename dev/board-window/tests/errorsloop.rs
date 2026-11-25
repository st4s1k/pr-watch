// The errors loop (src/errors/mod.rs) on a made-up world: what a stopped loop took given back first, Stop ending it at its top,
// Pause or a red health check taking nothing, a batch said and triaged by one session whose task holds the records, READY
// settling the batch, a triage that did not finish giving it back, records with no id, a nap between looks. Then the real
// world's Pause, and the triage session's own tag and Pause. They were runner/ts/tests/errorsloop.test.mjs. The records
// themselves: tests/errorwatch.rs.
use prw_dev::errors::world::Real;
use prw_dev::errors::{ErrorsLoop, ErrorsWorld, NAP, SAID};
use prw_dev::session::world::Real as SessionWorld;
use prw_dev::session::World as _;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fs;
use std::path::Path;

/// The records as the triage reads them, as the take prints them
fn two_json() -> String {
    format!(
        r#"[{{"id": "e1", "message": "  GitHub\n  said   no "}}, {{"id": "e2", "message": "{}"}}]"#,
        "x".repeat(100)
    )
}

fn two() -> Vec<Value> {
    vec![
        json!({"id": "e1", "message": "  GitHub\n  said   no "}),
        json!({"id": "e2", "message": "x".repeat(100)}),
    ]
}

/// A made-up world: the batches the take gives one after another (none left: none), the triage's result line, Pause, the health
/// check, Stop pressed after `stop_after` naps; what it said, the calls, the sessions, the naps
struct Made {
    batches: VecDeque<Vec<Value>>,
    result: String,
    paused: bool,
    red: Option<String>,
    stopped: bool,
    stop_after: usize,
    told: Vec<String>,
    said: Vec<String>,
    calls: Vec<String>,
    sessions: Vec<(String, String)>,
    naps: Vec<u64>,
}

fn world() -> Made {
    Made {
        batches: VecDeque::from([two()]),
        result: "READY triage".into(),
        paused: false,
        red: None,
        stopped: false,
        stop_after: 1,
        told: vec![],
        said: vec![],
        calls: vec![],
        sessions: vec![],
        naps: vec![],
    }
}

impl ErrorsWorld for Made {
    fn tools(&self) -> String {
        "/t".into()
    }
    fn repo(&self) -> String {
        "/r".into()
    }
    fn stopped(&mut self) -> bool {
        self.stopped
    }
    fn paused(&mut self) -> bool {
        self.paused
    }
    fn nap(&mut self, seconds: u64) {
        self.naps.push(seconds);
        self.stopped = self.stopped || self.naps.len() >= self.stop_after;
    }
    fn red(&mut self) -> Option<String> {
        self.red.clone()
    }
    fn take(&mut self) -> Vec<Value> {
        self.calls.push("take".into());
        self.batches.pop_front().unwrap_or_default()
    }
    fn untake(&mut self, ids: &[String]) {
        self.calls.push(
            ["untake".to_string()]
                .iter()
                .chain(ids)
                .cloned()
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    fn settle(&mut self, ids: &[String]) -> String {
        self.calls.push(format!("settle {}", ids.join(" ")));
        "1 bug queued, 1 network".into()
    }
    fn lines(&mut self, ids: &[String]) -> Vec<String> {
        self.calls.push(format!("lines {}", ids.join(" ")));
        self.told.clone()
    }
    fn tell(&mut self, line: &str) {
        self.calls.push(format!("tell {line}"));
    }
    fn session(&mut self, task: &str, label: &str) -> String {
        self.sessions.push((task.into(), label.into()));
        self.result.clone()
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.into());
    }
}

#[test]
fn a_batch_is_said_triaged_by_one_session_with_the_records_under_its_task_and_settled_after_ready()
{
    let mut w = world();
    assert!(ErrorsLoop::look(&mut w));
    assert_eq!(
        w.said,
        [
            format!("2 new: GitHub said no; {}", "x".repeat(90)),
            "1 bug queued, 1 network".to_string()
        ]
    );
    assert_eq!(w.calls, ["take", "settle e1 e2", "lines e1 e2"]);
    assert_eq!(w.sessions.len(), 1);
    assert_eq!(w.sessions[0].1, "triage");
    assert_eq!(
        w.sessions[0].0,
        ErrorsLoop::triage_prompt("/t", "/r", &two_json())
    );
    assert!(w.sessions[0]
        .0
        .ends_with(&format!("\n\nThe records (JSON):\n{}", two_json())));
}

// Node's own text for this call, kept from a run of errorsloop.ts before it went: the task is the same word for word
#[test]
fn the_triages_task_is_nodes_word_for_word() {
    let node = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/errors/triage-prompt.txt"),
    )
    .unwrap();
    assert_eq!(
        ErrorsLoop::triage_prompt("/t", "/r", r#"[{"id": "e1"}]"#),
        node
    );
}

#[test]
fn the_triages_task_names_the_runners_folders_and_asks_for_one_last_line() {
    let task = ErrorsLoop::triage_prompt("/t", "/r", "[]");
    assert!(
        task.contains("/t/queue/bugs/*.json, /t/queue/parked/bugs/*.json and /t/queue/items/*.md")
    );
    assert!(task.contains("log --grep '^done: <its title>'"));
    assert!(task.contains("run /t/board-window/target/release/prw-dev run queue-add --force --lane bugs error-<id> /t/sessions/error-<id>.item"));
    assert!(task.contains("Record each with /t/board-window/target/release/prw-dev run errorwatch --outcome <id> <kind> \"<text>\""));
    assert!(
        task.contains("End with exactly one last line: READY triage, or FAILED triage · <why>.\n")
    );
    assert!(!task.contains("*.item, ") && !task.contains("pr-watch-ctl"));
}

#[test]
fn the_triages_task_looks_for_a_fix_that_shipped_already_and_queues_one_that_came_back_through_back(
) {
    let task = ErrorsLoop::triage_prompt("/t", "/r", "[]");
    assert!(task.contains("git -C /r grep -n \"### <title>\" origin/main -- changelog/: the file is changelog/vX.Y.Z.md"));
    assert!(task.contains("its commit (the one that added its note: git -C /r log origin/main --format=%H -1 -S \"### <its title>\" -- changelog/)"));
    assert!(task.contains("run /t/board-window/target/release/prw-dev run errorwatch --back <id> /t/sessions/error-<id>.item <its vX.Y.Z> <its commit> \"<its title>\""));
    assert!(task.contains("when it says \"not back\" (the record is from before the fix), nothing is queued: record kind already or known"));
}

#[test]
fn the_triages_task_sends_a_tools_lane_record_to_queue_add_lane_tools() {
    let task = ErrorsLoop::triage_prompt("/t", "/r", "[]");
    assert!(task.contains("\"lane\": \"tools\""));
    assert!(
        task.contains("/t/queue/tools/*.json, /t/queue/parked/tools/*.json, /t/queue/items/*.md")
    );
    assert!(task.contains("run /t/board-window/target/release/prw-dev run queue-add --force --lane tools error-<id> /t/sessions/error-<id>.item"));
}

#[test]
fn a_triage_that_did_not_finish_gives_the_batch_back_with_its_result_line_or_none() {
    for (result, why) in [
        ("FAILED triage · no network", "FAILED triage · no network"),
        ("", "no result line"),
    ] {
        let mut w = Made {
            result: result.into(),
            ..world()
        };
        ErrorsLoop::look(&mut w);
        assert_eq!(w.calls, ["take", "untake e1 e2"]);
        assert_eq!(
            w.said.last().unwrap(),
            &format!("the triage did not finish ({why}): again in the next batch")
        );
    }
}

#[test]
fn paused_or_the_health_check_red_nothing_is_taken_and_no_session_starts() {
    for mut w in [
        Made {
            paused: true,
            ..world()
        },
        Made {
            red: Some("red: GitHub".into()),
            ..world()
        },
    ] {
        assert!(ErrorsLoop::look(&mut w));
        assert!(w.calls.is_empty() && w.sessions.is_empty() && w.said.is_empty());
    }
}

#[test]
fn no_new_records_or_records_with_no_id_no_session_nothing_said() {
    for found in [
        vec![],
        vec![
            json!({"message": "no id"}),
            json!({"id": ""}),
            json!({"id": 3}),
            json!("e1"),
        ],
    ] {
        let mut w = Made {
            batches: VecDeque::from([found]),
            ..world()
        };
        ErrorsLoop::look(&mut w);
        assert_eq!(w.calls, ["take"]);
        assert!(w.sessions.is_empty() && w.said.is_empty());
    }
}

#[test]
fn the_records_read_their_ids_their_messages_with_the_spaces_made_one_none_for_a_record_with_no_message(
) {
    let found = [
        json!({"id": "a", "message": " one\ttwo "}),
        json!({"id": "b"}),
        json!({"id": 3}),
    ];
    assert_eq!(
        ErrorsLoop::batch_of(&found),
        (
            vec!["a".to_string(), "b".to_string()],
            "one two; ".to_string()
        )
    );
    assert_eq!(SAID, 90);
}

#[test]
fn stop_ends_the_loop_at_its_top_first_what_a_stopped_loop_took_is_given_back() {
    let mut w = Made {
        stopped: true,
        ..world()
    };
    ErrorsLoop::run(&mut w);
    assert_eq!(w.calls, ["untake"]);
    assert_eq!(w.said, ["stopped by you"]);
    assert!(w.naps.is_empty());
}

#[test]
fn the_loop_naps_2_min_between_looks_until_stop() {
    let mut w = Made {
        batches: VecDeque::from([two(), vec![]]),
        stop_after: 2,
        ..world()
    };
    ErrorsLoop::run(&mut w);
    assert_eq!(w.naps, [NAP, NAP]);
    assert_eq!(NAP, 120);
    assert_eq!(
        w.calls,
        ["untake", "take", "settle e1 e2", "lines e1 e2", "take"]
    );
    assert_eq!(w.said.last().unwrap(), "stopped by you");
}

#[test]
fn after_ready_each_line_of_lines_is_told_once_after_failed_none() {
    let mut w = Made {
        told: vec![
            "Error: A: x. Queued: tools bug \"T\".".into(),
            "Error: B: y. Network drop, nothing queued.".into(),
        ],
        ..world()
    };
    ErrorsLoop::look(&mut w);
    assert_eq!(
        w.calls[2..],
        [
            "lines e1 e2",
            "tell Error: A: x. Queued: tools bug \"T\".",
            "tell Error: B: y. Network drop, nothing queued."
        ]
    );
    let mut failed = Made {
        result: "FAILED triage · x".into(),
        told: vec!["never".into()],
        ..world()
    };
    ErrorsLoop::look(&mut failed);
    assert_eq!(failed.calls, ["take", "untake e1 e2"]);
}

// It was waits.test.mjs's line on the errors loop: a runner's own Pause holds only that runner, never the loop or its triage
#[test]
fn only_the_top_pause_holds_the_loop_and_its_triage_session() {
    let tools = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("errorsloop-pause-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tools);
    fs::create_dir_all(tools.join("state")).unwrap();
    let paused = |tools: &Path| {
        (
            Real::at(tools).paused(),
            SessionWorld::at(tools, tools, Real::flags()).paused(),
        )
    };
    assert_eq!(paused(&tools), (false, false));
    for lane in ["app", "bugs", "tools"] {
        fs::write(
            tools.join("state/holds.json"),
            json!({"paused": {lane: "2026-10-09T21:04:00"}}).to_string(),
        )
        .unwrap();
        assert_eq!(paused(&tools), (false, false), "{lane}");
    }
    fs::write(
        tools.join("state/holds.json"),
        json!({"paused": {"all": "2026-10-09T21:04:00"}}).to_string(),
    )
    .unwrap();
    assert_eq!(paused(&tools), (true, true));
    assert_eq!(Real::flags().tag.as_deref(), Some("errors: ")); // its lines in queue.log are the loop's
}
