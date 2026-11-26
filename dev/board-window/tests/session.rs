// One runner session (src/session/) on a made-up world: the lane's settings to claude's arguments, its .how and its .source,
// its result and its queue.log line; a session the network, a Pause or a stopped background task cut off going on in the same
// session (at most 6 times); its stop while it waits; the login gone; the API credit gone; a READY sha made sure of; a retry
// and a job's own settings; Antigravity's pools in turn, their rest and their quota; how an end's words, a limit's reset and a
// refusal's wait are read. Ported from runner/ts/tests/session.test.mjs, limitwait.test.mjs and agy.test.mjs.
#[path = "common/sessionkit.rs"]
mod sessionkit;
use jiff::Timestamp;
use prw_dev::reader::agy::AgyCatalog;
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::Step;
use prw_dev::session::agy::{Agy, AGY_GOES_ON};
use prw_dev::session::ends::Ends;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::pool::Pool;
use prw_dev::session::quota::Quota;
use prw_dev::session::reset::Reset;
use prw_dev::session::world::Real as SessionWorld;
use prw_dev::session::{
    End, Opts, Session, Settings, Texts, BACKGROUND_PROMPT, NO_WAKEUPS, SCREEN_RULE, WORKFLOWS_NOTE,
};
use serde_json::{json, Value};
use sessionkit::{answered, both, failed, gemini, world, Call, Fake, Run, ANSWER, GUARD, MCP, NOW};
use std::collections::VecDeque;

const QUOTA: &str = "error: Individual quota reached. Resets in 2h49m28s.\nAGY_ERROR: {\"short_error\":\"RESOURCE_EXHAUSTED (code 429): Individual quota reached. Resets in 2h49m28s.\"}\n";
const READY: &str = "READY abc1234 build\n";

/// A task as claude gets it
fn ruled(task: &str) -> String {
    format!("{task}\n\n{SCREEN_RULE}")
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

fn run(w: &mut Fake, task: &str, label: &str) -> End {
    Session::run(w, task, label, Opts::default())
}

fn bins(w: &Fake) -> Vec<&str> {
    w.calls.iter().map(|call| call.bin.as_str()).collect()
}

/// The value after `flag` in a call's arguments
fn after<'a>(call: &'a Call, flag: &str) -> Option<&'a str> {
    call.args
        .iter()
        .position(|arg| arg == flag)
        .and_then(|at| call.args.get(at + 1))
        .map(String::as_str)
}

/// The model and the effort agy was started with ("gemini-4-argon high")
fn agy_ran(call: &Call) -> String {
    format!(
        "{} {}",
        after(call, "--model").unwrap_or("?"),
        after(call, "--effort").unwrap_or("?")
    )
}

fn now_s() -> i64 {
    NOW.parse::<Timestamp>().unwrap().as_second()
}

fn file(w: &Fake, name: &str) -> String {
    w.files.get(name).cloned().unwrap_or_default()
}

#[test]
fn a_session_says_its_result_its_cost_and_what_it_ran_on() {
    let mut w = Fake {
        lane: "tools",
        pauses: "tools",
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do the task.", "build");
    let task = ruled("Do the task.");
    let asked = [
        "-p",
        &task,
        "--name",
        "pr-watch-tools",
        "--model",
        "opus",
        "--permission-mode",
        "auto",
        "--effort",
        "max",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    assert_eq!(
        w.calls[0].args,
        [
            words(&asked),
            words(&[
                "--disallowedTools",
                NO_WAKEUPS,
                "--settings",
                GUARD,
                "--strict-mcp-config",
                "--mcp-config",
                MCP
            ])
        ]
        .concat()
    );
    assert_eq!(
        (w.calls[0].label.as_str(), w.calls[0].bin.as_str()),
        ("build", "claude")
    );
    assert_eq!(
        file(&w, &format!("{ANSWER}.how")),
        "build · opus · max · workflows off\ntools\ntools\n"
    ); // its Pause's name last
    assert_eq!(
        file(&w, &format!("{ANSWER}.source")),
        r#"{"source":"claude","model":"opus","effort":"max","out_till":0}"#
    );
    assert_eq!(w.begun, [ANSWER]);
    assert_eq!(
        w.said,
        ["  build session: READY abc1234 build · $0.42 of [] · opus · max · workflows off"]
    );
    let ended = End {
        result: "READY abc1234 build".into(),
        answer: ANSWER.into(),
        limited: false,
        fable_limit: false,
        offline: false,
        login: false,
        credit: false,
        limit_wait: LimitWait::none(),
        model: "opus".into(),
        stopped: false,
    };
    assert_eq!(end, ended);
    let written: Value = serde_json::to_value(&end).unwrap(); // as its caller reads it, with node's names
    assert_eq!(
        written["limitWait"],
        json!({"seconds": 1800, "again": "again in 30 min"})
    );
    assert_eq!(
        (&written["fableLimit"], &written["stopped"]),
        (&json!(false), &json!(false))
    );

    // "default" passes no --model and no --effort; the feature runner is "runner" in its .how, its Pause "queue"
    let mut plain = Fake {
        settings: "default default off",
        ..world(&[answered(READY)])
    };
    run(&mut plain, "Do it.", "fix");
    let task = ruled("Do it.");
    assert_eq!(
        plain.calls[0].args,
        words(&[
            "-p",
            &task,
            "--name",
            "pr-watch-build",
            "--permission-mode",
            "auto",
            "--output-format",
            "stream-json",
            "--verbose",
            "--disallowedTools",
            NO_WAKEUPS,
            "--settings",
            GUARD,
            "--strict-mcp-config",
            "--mcp-config",
            MCP
        ])
    );
    let fix = ANSWER.replace("build", "fix");
    assert_eq!(
        file(&plain, &format!("{fix}.how")),
        "build · default · default · workflows off\nrunner\nqueue\n"
    );
    assert_eq!(
        file(&plain, &format!("{fix}.source")),
        r#"{"source":"claude","model":"","effort":"","out_till":0}"#
    ); // the board reads it from live
    assert_eq!(Settings::of(""), Settings::default());
    let low = Settings {
        effort: "low".into(),
        ..Settings::default()
    };
    assert_eq!(
        Session::claude_args("x", "s1", &low, GUARD, "", "{}")[..4],
        words(&["-p", "x", "--resume", "s1"])
    );

    // the charter opens the prompt; workflows on: a build gets the note, no other session does; the plans and the failed builds in its .how
    let mut build = Fake {
        settings: "default default on",
        charter: "# Who does what\n\nFixing is ours.\n",
        ..world(&[answered(READY)])
    };
    let opts = Opts {
        plans: words(&["a-plan.txt", "c-plan.txt"]),
        before: words(&["b-build.txt"]),
        ..Opts::default()
    };
    Session::run(&mut build, "Build it.", "build", opts);
    assert_eq!(
        build.calls[0].args[1],
        format!(
            "# Who does what\n\nFixing is ours.\n\n{}\n\n{WORKFLOWS_NOTE}",
            ruled("Build it.")
        )
    );
    assert!(
        build.said[0].ends_with(" · default · default · workflows on"),
        "{:?}",
        build.said
    );
    assert_eq!(file(&build, &format!("{ANSWER}.how")), "build · default · default · workflows on\nrunner\nqueue\na-plan.txt c-plan.txt\nb-build.txt\n");
    let mut fix = Fake {
        settings: "default default on",
        ..world(&[answered(READY)])
    };
    run(&mut fix, "Fix it.", "fix");
    assert_eq!(fix.calls[0].args[1], ruled("Fix it."));

    // a build or fix on a model that stops early ends with its paragraphs; the model it ran on: the lane's, else what live saw
    let mut sonnet = Fake {
        settings: "sonnet low off",
        ..world(&[Run {
            answer: READY,
            model: "claude-opus-5-5",
            ..Run::default()
        }])
    };
    assert_eq!(run(&mut sonnet, "x", "build").model, "sonnet");
    assert_eq!(
        sonnet.calls[0].args[1],
        format!(
            "{}\n\n{}",
            ruled("x"),
            Settings::of("sonnet low off").model_note()
        )
    );
    assert!(Settings::of("sonnet low off")
        .model_note()
        .starts_with("Keep working until everything the user asked for is done"));
    assert_eq!(
        [
            Settings::of("opus low off").model_note(),
            Settings::of("sonnet high off").model_note()
        ],
        ["", ""]
    );
    assert!(Settings::of("sonnet max off").model_note().starts_with(
        "When the work the user asked for is done and its checks pass, stop and report."
    ));
    let mut default = Fake {
        settings: "default high off",
        ..world(&[Run {
            answer: READY,
            model: "claude-opus-5-5",
            ..Run::default()
        }])
    };
    assert_eq!(run(&mut default, "x", "build").model, "claude-opus-5-5"); // an Opus default: no retry on Opus
    let mut unknown = Fake {
        settings: "default high off",
        ..world(&[answered(READY)])
    };
    assert_eq!(run(&mut unknown, "x", "build").model, "");

    // each session is named by its job; every session starts strict with the user's servers but the SonarQube one
    let named: Vec<String> = [
        ("", "build"),
        ("", "rebase"),
        ("bugs", "fix"),
        ("tools", "build"),
        ("testfix", "build"),
        ("refactor", "fix"),
        ("", "docsweep"),
        ("", "triage"),
        ("bugs", "doctor"),
        ("refactor", "finder"),
    ]
    .iter()
    .map(|(lane, label)| Session::name(lane, label))
    .collect();
    assert_eq!(
        named,
        [
            "pr-watch-build",
            "pr-watch-build",
            "pr-watch-bugfix",
            "pr-watch-tools",
            "pr-watch-testfix",
            "pr-watch-refactor",
            "pr-watch-docs",
            "pr-watch-triage",
            "pr-watch-doctor",
            "pr-watch-finder"
        ]
    );
    assert_eq!(
        Session::mcp_without(Some(&json!({"idea": {"a": 1}, "sonarqube": {"b": 2}}))),
        r#"{"mcpServers":{"idea":{"a":1}}}"#
    );
    assert_eq!(Session::mcp_without(None), r#"{"mcpServers":{}}"#);
    assert_eq!(
        Texts::guard_settings("/t's"),
        r#"{"hooks":{"PreToolUse":[{"matcher":"Bash|Monitor","hooks":[{"type":"command","command":"'/t'\\''s/board-window/target/release/prw-dev' run screenguard"}]}]}}"#
    );
}

#[test]
fn cut_off_by_the_network_it_goes_on_in_the_same_session_after_a_minute() {
    let mut w = Fake {
        lane: "bugs",
        charter: "# Who",
        ..world(&[
            failed("API Error: ECONNRESET\n", "s1\n"),
            answered("READY abc build\n"),
        ])
    };
    let end = run(&mut w, "Do the task.", "build");
    assert_eq!(w.calls.len(), 2);
    assert_eq!(
        w.calls[1].args[..4],
        words(&["-p", &Texts::cut_off(false), "--resume", "s1"])
    ); // not told the charter again
    assert!(Texts::cut_off(false).starts_with(
        "You were cut off mid-work (the network or Claude's servers dropped); it is back now."
    ));
    assert_eq!(w.slept, [60]);
    assert_eq!(w.said[0], "  build session cut off (the network or the API): it goes on in the same session when it is green");
    assert_eq!(end.result, "READY abc build");
    for call in &w.calls {
        assert_eq!(after(call, "--name"), Some("pr-watch-bugfix")); // one cut off keeps its name, its guard and no wakeups
        assert_eq!(
            (after(call, "--settings"), after(call, "--disallowedTools")),
            (Some(GUARD), Some("ScheduleWakeup,CronCreate,CronDelete"))
        );
    }
    assert_eq!(
        w.said[1],
        "  build session: READY abc build · $0.42 of [s1] · opus · max · workflows off"
    ); // the cost: its sessions' own
}

#[test]
fn cut_off_by_a_pause_it_goes_on_at_resume() {
    // free at the start; paused at the cut and at the next look; then Resume
    let mut w = Fake {
        looks: [false, true, true].into(),
        ..world(&[failed("", "s9"), answered("WAITING for the maintainer\n")])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        w.calls[1].args[..4],
        words(&["-p", &Texts::cut_off(true), "--resume", "s9"])
    );
    assert!(Texts::cut_off(true).contains("(the maintainer paused the runners)"));
    assert_eq!(w.said[..3], ["  build session cut off (paused by you): it goes on in the same session when it is green", "paused by you: no Claude session starts until Resume", "resumed: nothing paused, the health check is green"]);
    assert_eq!(w.slept, [30]); // ready's look, no minute after a Pause
    assert_eq!(end.result, "WAITING for the maintainer");
}

// claude -p's words as it stopped a build's review agent (2026-10-09), and an older release's
const BG_STOPPED: &str = "Background tasks still running 10m after the last turn (subagent \"Review part 5 diff\"); stopping them. Set CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=0 to wait indefinitely.\n";
const BG_TERMINATED: &str = "Background tasks still running after 600s; terminating. Set CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=0 to wait indefinitely.\n";

#[test]
fn a_background_task_stopped_goes_on_at_once() {
    let waits = Run {
        answer: "The reviewer is still running; I'll act on its findings when it reports.\n",
        err: BG_STOPPED,
        sid: "s7\n",
        ..Run::default()
    };
    let mut w = world(&[waits, answered("READY abc build\n")]);
    let end = run(&mut w, "Do the task.", "build");
    assert_eq!(w.calls.len(), 2);
    assert_eq!(
        w.calls[1].args[..4],
        words(&["-p", BACKGROUND_PROMPT, "--resume", "s7"])
    );
    assert!(BACKGROUND_PROMPT.contains("Run it again, in the foreground (run_in_background false)"));
    assert!(w.slept.is_empty()); // no minute: nothing dropped
    assert_eq!(w.said[0], "  build session ended while its background task ran (claude -p stopped it): it goes on in the same session when it is green");
    assert_eq!(end.result, "READY abc build");

    // a result line wins over a background task stopped after it; a network word does not hide the stop
    let mut done = world(&[Run {
        answer: "READY abc build\n",
        err: BG_STOPPED,
        sid: "s7",
        ..Run::default()
    }]);
    assert_eq!(run(&mut done, "x", "build").result, "READY abc build");
    assert_eq!(done.calls.len(), 1);
    let mut both = world(&[
        Run {
            answer: "Waiting on the network check.\n",
            err: BG_STOPPED,
            sid: "s7",
            ..Run::default()
        },
        answered("READY abc build\n"),
    ]);
    run(&mut both, "x", "build");
    assert_eq!(both.calls[1].args[1], BACKGROUND_PROMPT);
    assert!(both.slept.is_empty());
}

#[test]
fn at_most_six_times_on_and_never_with_no_session_id() {
    let cut = Run {
        answer: "Error: overloaded\n",
        sid: "s1",
        ..Run::default()
    };
    let mut w = world(&vec![cut; 9]);
    let end = run(&mut w, "x", "build");
    assert_eq!(w.calls.len(), 7);
    assert_eq!(
        (
            end.result.as_str(),
            end.offline,
            end.limited,
            end.login,
            end.stopped
        ),
        ("", true, false, false, false)
    );
    assert!(
        w.said.last().unwrap().starts_with(&format!(
            "  build session: no result line (see {ANSWER}) · "
        )),
        "{:?}",
        w.said
    );
    let mut no_sid = world(&[failed("getaddrinfo ENOTFOUND api.anthropic.com", "")]);
    run(&mut no_sid, "x", "build");
    assert_eq!(no_sid.calls.len(), 1);
    let mut quiet = world(&[Run {
        answer: "I stopped.\n",
        sid: "s1",
        ..Run::default()
    }]); // not cut off by the network or a Pause
    run(&mut quiet, "x", "build");
    assert_eq!(quiet.calls.len(), 1);
}

#[test]
fn its_stop_while_it_waits_ends_it_and_a_stop_already_there_holds_no_start() {
    // cut off by a Pause, then its stop comes while it waits for Resume: not started again, said so in its end
    let mut w = Fake {
        looks: [false, true, true].into(),
        paused: true,
        came: |stop, slept| stop == "app" && slept > 0,
        ..world(&[failed("", "s9")])
    };
    let end = Session::run(
        &mut w,
        "Do it.",
        "build",
        Opts {
            ends: "app".into(),
            ..Opts::default()
        },
    );
    assert_eq!(
        (end.stopped, end.result.as_str(), w.calls.len()),
        (true, "", 1)
    );
    assert_eq!(w.slept, [30]);
    assert_eq!(
        w.said.last().unwrap(),
        "  build session: not started again, the runner's STOP came while it waited"
    );
    assert_eq!(serde_json::to_value(&end).unwrap()["stopped"], json!(true));

    // a stop already there does not hold back a session that starts at once
    let mut there = Fake {
        came: |stop, _| !stop.is_empty(),
        ..world(&[answered(READY)])
    };
    let end = Session::run(
        &mut there,
        "Do it.",
        "fix",
        Opts {
            ends: "app".into(),
            ..Opts::default()
        },
    );
    assert_eq!(
        (end.stopped, end.result.as_str(), there.calls.len()),
        (false, "READY abc1234 build", 1)
    );

    // its item ended while it waited: not started, and no session id asked for
    let mut over = || true;
    let mut gone = world(&[answered(READY)]);
    let end = Session::run(
        &mut gone,
        "Do it.",
        "fix",
        Opts {
            over: Some(&mut over),
            ..Opts::default()
        },
    );
    assert_eq!((end.stopped, gone.calls.len()), (true, 0));
    assert_eq!(
        gone.said,
        ["  fix session: not started, its item ended while it waited"]
    );
}

#[test]
fn the_login_gone_writes_login_failed_and_a_result_line_wins() {
    let said = "Your organization has disabled Claude subscription access for Claude Code\n";
    let mut w = world(&[
        Run {
            answer: said,
            sid: "s1",
            ..Run::default()
        },
        answered(READY),
    ]);
    let end = run(&mut w, "x", "build");
    assert_eq!(w.calls.len(), 1); // no go on, though it has a session id
    assert_eq!(
        (end.result.as_str(), end.login, end.offline, end.limited),
        ("", true, false, false)
    );
    assert_eq!(w.login, "17:32\n1000\n");
    let mut done = world(&[answered("Invalid API key\nREADY abc1234 build\n")]);
    assert!(!run(&mut done, "x", "build").login);
    assert_eq!(done.login, "");
}

#[test]
fn the_credit_gone_goes_on_at_once_once_with_no_cut_counted() {
    let mut w = Fake {
        pick: Some(Source::Api),
        api_ready: true,
        ..world(&[
            Run {
                answer: "Credit balance is too low\n",
                sid: "sid-1\n",
                ..Run::default()
            },
            answered(READY),
        ])
    };
    let end = run(&mut w, "do it", "build");
    assert_eq!(
        (end.result.as_str(), w.calls.len()),
        ("READY abc1234 build", 2)
    );
    assert_eq!(after(&w.calls[1], "--resume"), Some("sid-1"));
    assert_eq!(
        w.said[..2],
        [
            "credit flag off",
            "  build session: the API credit ran out: it goes on at once on the subscription"
        ]
    );
    assert!(w.slept.is_empty());

    // with no session id the item is built afresh, once only
    let mut afresh = Fake {
        pick: Some(Source::Api),
        api_ready: true,
        ..world(&[
            failed(
                "Your credit balance is too low to access the Anthropic API.\n",
                "",
            ),
            answered("Credit balance is too low\n"),
        ])
    };
    let end = run(&mut afresh, "do it", "build");
    assert_eq!(afresh.calls.len(), 2);
    assert_eq!(after(&afresh.calls[1], "--resume"), None);
    assert_eq!(afresh.calls[1].args[1], ruled("do it"));
    assert!(end.credit); // still refused on the subscription: not a third go
    assert_eq!(
        afresh
            .said
            .iter()
            .filter(|line| *line == "credit flag off")
            .count(),
        1
    );
}

#[test]
fn a_ready_sha_that_is_no_commit_fails_and_heads_start_is_head() {
    let answer = "READY a79d72d2e5f3aaaa item title\n";
    let mut bad = Fake {
        commit: |_| String::new(),
        ..world(&[answered(answer)])
    };
    assert_eq!(
        run(&mut bad, "Do it.", "build").result,
        "FAILED build · the READY sha a79d72d2e5f3aaaa is not a commit"
    );
    let mut head = Fake {
        commit: |_| "a79d72d2effd0000".into(),
        ..world(&[answered(answer)])
    };
    assert_eq!(
        run(&mut head, "Do it.", "build").result,
        "READY a79d72d2effd0000 item title"
    );
    assert!(
        head.said[0].contains("not a commit, its folder's HEAD a79d72d2effd0000 starts the same"),
        "{:?}",
        head.said
    );
    // a word or a path (plan, groom, triage, a doctor's "-") is not checked as a sha
    for (answer, label) in [
        ("READY - doctor · nothing", "doctor"),
        ("READY groom", "groom"),
        ("READY triage", "triage"),
        ("READY /a/path/plan.md", "plan"),
    ] {
        let text: &'static str = Box::leak(format!("{answer}\n").into_boxed_str());
        let mut w = Fake {
            commit: |_| String::new(),
            ..world(&[answered(text)])
        };
        assert_eq!(run(&mut w, "Do it.", label).result, answer);
    }
}

#[test]
fn agy_args_pass_the_model_whole_and_its_effort_apart() {
    let s = |model: &str, effort: &str| Settings {
        model: model.into(),
        effort: effort.into(),
        flows: String::new(),
    };
    let listed = AgyCatalog::fallback("a test");
    let ends = |model: &str, step: &str| {
        Agy::args("Do it.", "", step, &s(model, "low"), &listed)[8..].join(" ")
    };
    assert_eq!(
        ends("gemini-3.8-flash", "gemini-3.8-flash"),
        "--model gemini-3.8-flash --effort low"
    );
    let bare = prw_dev::reader::agy::cached(Some(
        r#"{"at":1,"err":"","models":[{"value":"gemini-4-hydrogen","name":"Gemini 4 Hydrogen","efforts":[]}]}"#,
    ));
    assert_eq!(
        Agy::args(
            "Do it.",
            "",
            "gemini-4-hydrogen",
            &s("sonnet", "low"),
            &bare
        )[8..]
            .join(" "),
        "--model gemini-4-hydrogen",
        "the list gives it no efforts: no --effort"
    );
}

#[test]
fn agy_args_pick_the_gemini_api_provider_for_the_call_alone() {
    let s = Settings {
        model: "sonnet".into(),
        effort: "medium".into(),
        flows: String::new(),
    };
    let listed = AgyCatalog::fallback("a test");
    let first = [
        "-p",
        "Do it.",
        "--dangerously-skip-permissions",
        "--disable-slash-commands",
        "--output-format",
        "stream-json",
        "--settings",
        r#"{"modelProvider":"gemini"}"#,
        "--model",
        "gemini-4-neon",
        "--effort",
        "medium",
    ];
    assert_eq!(
        Agy::args("Do it.", "", "gemini-4-neon", &s, &listed),
        words(&first)
    );
    let on = Agy::args("Go on.", "c-1", "gemini-4-neon", &s, &listed);
    assert_eq!(
        on,
        [
            words(&["-p", "Go on.", "--conversation", "c-1"]),
            words(&first[2..])
        ]
        .concat()
    );
}

#[test]
fn a_retry_runs_on_opus_high_and_a_job_on_its_own_key() {
    let mut w = Fake {
        settings: "sonnet medium on",
        ..world(&[answered(READY)])
    };
    let end = Session::run(
        &mut w,
        "Build it again.",
        "build",
        Opts {
            retry: true,
            size: "M".into(),
            ..Opts::default()
        },
    );
    assert_eq!(w.asked, [("review".to_string(), "M".to_string())]); // a retry does not ask for the lane's settings, only for its review's
    assert_eq!(
        (
            after(&w.calls[0], "--model"),
            after(&w.calls[0], "--effort")
        ),
        (Some("opus"), Some("high"))
    );
    assert_eq!(
        file(&w, &format!("{ANSWER}.how")),
        "retry · opus · high · workflows off\nrunner\nqueue\n"
    );
    assert!(
        w.said[0].starts_with("  build session: READY abc1234 build · ")
            && w.said[0].ends_with(" · retry · opus · high · workflows off"),
        "{:?}",
        w.said
    );
    assert!(!w.calls[0].args[1].contains("WORKFLOWS ON")); // a retry reviews as the prompt says
    assert_eq!(end.model.as_str(), "opus");

    // the stage of a label picks the settings: each job its own key, plan the plan line, the rest the build line; the size goes with it
    assert_eq!(
        ["plan", "doctor", "triage", "groom", "build", "fix", "rebase", "docsweep"]
            .map(Session::stage_of),
        ["plan", "doctor", "triage", "groom", "build", "build", "build", "docsweep"]
    );
    let mut jobs = Fake {
        settings: "sonnet high off",
        ..world(&[answered(READY), answered(READY), answered("READY groom\n")])
    };
    Session::run(
        &mut jobs,
        "Plan it.",
        "plan",
        Opts {
            size: "M".into(),
            ..Opts::default()
        },
    );
    run(&mut jobs, "Fix it.", "fix");
    run(&mut jobs, "Groom.", "groom");
    assert_eq!(
        jobs.asked,
        [
            ("plan".to_string(), "M".to_string()),
            ("build".into(), String::new()),
            ("groom".into(), String::new())
        ]
    );
    assert_eq!(
        file(&jobs, &format!("{}.how", ANSWER.replace("build", "plan"))),
        "plan · sonnet · high · workflows off\nrunner\nqueue\n"
    );
    assert_eq!(
        jobs.said[0],
        "  plan session: READY abc1234 build · $0.42 of [] · sonnet · high · workflows off"
    ); // its label is its stage

    // its own settings, not the lane's (queue-add's fold question)
    let mut own = world(&[answered("READY x\n")]);
    let settings = Some(Settings {
        model: "sonnet".into(),
        effort: "low".into(),
        flows: String::new(),
    });
    Session::run(
        &mut own,
        "Fold?",
        "queue-add",
        Opts {
            settings,
            ..Opts::default()
        },
    );
    assert!(own.asked.is_empty());
    assert_eq!(
        (
            after(&own.calls[0], "--model"),
            after(&own.calls[0], "--effort")
        ),
        (Some("sonnet"), Some("low"))
    );
}

#[test]
fn a_run_on_the_google_sign_in_rests_no_pool_and_goes_on_as_claude() {
    let mut w = Fake {
        source: both,
        settings: "opus medium off",
        signed_in: VecDeque::from([true]),
        ..world(&[failed(QUOTA, ""), answered("READY x\n")])
    };
    run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["agy", "claude"]);
    assert!(w.refusals.is_empty(), "{:?}", w.refusals);
}

#[test]
fn a_build_goes_neon_then_claude_code() {
    for label in ["build", "fix"] {
        let mut w = Fake {
            source: both,
            settings: "opus medium off",
            ..world(&[failed(QUOTA, ""), answered("READY x\n")])
        };
        let end = run(&mut w, "Do it.", label);
        assert_eq!(bins(&w), ["agy", "claude"], "{label}");
        assert_eq!(agy_ran(&w.calls[0]), "gemini-4-neon medium");
        assert_eq!(
            w.calls[0].args[1],
            format!("{}\n\nAGY NOTE", ruled("Do it."))
        ); // the agy note after the task
        assert_eq!(
            after(&w.calls[0], "--settings"),
            Some(r#"{"modelProvider":"gemini"}"#)
        );
        assert_eq!(
            w.calls[1].args[1],
            format!("{AGY_GOES_ON}\n\n{}", ruled("Do it."))
        ); // the task again, as Claude
        assert_eq!(after(&w.calls[1], "--resume"), None);
        // the wait is written once, with no sleep and no cut
        let until = now_s() + 2 * 3600 + 49 * 60 + 28;
        assert_eq!(
            w.refusals.iter().map(|r| (r.1, r.2)).collect::<Vec<_>>(),
            [(until, Pool::Gemini)]
        );
        assert!(
            w.refusals[0].0.starts_with("AGY_ERROR: ")
                && w.refusals[0].0.contains("Resets in 2h49m28s")
        );
        assert!(
            w.slept.is_empty() && w.oks == 0 && !w.said.iter().any(|line| line.contains("cut off"))
        );
        let partway: Vec<&String> = w
            .said
            .iter()
            .filter(|line| line.contains("stopped partway"))
            .collect();
        assert_eq!(partway, [&format!("  {label} session: Antigravity stopped partway: it goes on at once as a Claude Code session")]);
        assert_eq!(end.result, "READY x");
        // each run writes where it runs: the Claude run after a refusal its out-till
        assert_eq!(
            file(&w, &format!("{}.source", ANSWER.replace("build", label))),
            format!(r#"{{"source":"claude","model":"opus","effort":"medium","out_till":{until}}}"#)
        );
    }

    // Neon answers: the session line names it, the Claude Code run does not happen
    let mut neon_answers = Fake {
        source: both,
        ..world(&[Run {
            answer: READY,
            tokens: 5,
            ..Run::default()
        }])
    };
    run(&mut neon_answers, "Do it.", "build");
    assert_eq!((bins(&neon_answers), neon_answers.oks), (vec!["agy"], 1));
    assert_eq!(neon_answers.said.last().unwrap(), "  build session: READY abc1234 build · Antigravity 5 tokens · gemini-4-neon · high · workflows off");
    assert_eq!(
        file(&neon_answers, &format!("{ANSWER}.source")),
        r#"{"source":"antigravity","model":"gemini-4-neon","effort":"high","out_till":0}"#
    ); // Opus max maps to Neon high

    // a session on Antigravity says its tokens; a plan has no Antigravity step
    let mut agy = Fake {
        source: gemini,
        ..world(&[Run {
            answer: READY,
            sid: "conv-1\n",
            tokens: 8562,
            ..Run::default()
        }])
    };
    run(&mut agy, "Do the task.", "build");
    assert_eq!(agy.said, ["  build session: READY abc1234 build · Antigravity 8.6k tokens · gemini-4-neon · high · workflows off"]);
    let mut plan = Fake {
        source: both,
        ..world(&[answered("READY x\n")])
    };
    run(&mut plan, "Plan.", "plan");
    assert_eq!(bins(&plan), ["claude"]);

    // a Pause or a dropped network cuts an Antigravity session: it goes on in the same conversation, which has the note already
    let mut cut = Fake {
        source: gemini,
        looks: [false, true, false].into(),
        ..world(&[failed("", "conv-1\n"), answered(READY)])
    };
    run(&mut cut, "Do it.", "build");
    assert_eq!(
        (bins(&cut), after(&cut.calls[1], "--conversation")),
        (vec!["agy", "agy"], Some("conv-1"))
    );
    assert_eq!(cut.calls[1].args[1], Texts::cut_off(true));
    let mut net = Fake {
        source: gemini,
        ..world(&[failed("getaddrinfo ENOTFOUND x\n", "c2\n"), answered(READY)])
    };
    run(&mut net, "Do it.", "build");
    assert_eq!(
        (bins(&net), net.refusals.len(), net.slept.clone()),
        (vec!["agy", "agy"], 0, vec![60])
    );

    // Claude's own end words are not read from an Antigravity run: its credit words go on as Claude
    let mut credit = Fake {
        source: gemini,
        ..world(&[
            Run {
                answer: "Credit balance is too low\n",
                sid: "c\n",
                ..Run::default()
            },
            answered(READY),
        ])
    };
    run(&mut credit, "Do it.", "build");
    assert_eq!(
        (
            bins(&credit),
            credit.said.iter().any(|line| line == "credit flag off")
        ),
        (vec!["agy", "claude"], false)
    );

    // a docs sweep or triage whose setting is a Gemini model runs it on the Gemini pool; refused, it goes on with no Gemini model
    for (label, effort, id) in [("docsweep", "medium", "medium"), ("triage", "max", "high")] {
        let settings: &'static str =
            Box::leak(format!("gemini-3.8-flash {effort} off").into_boxed_str());
        let mut w = Fake {
            source: gemini,
            settings,
            ..world(&[Run {
                answer: "READY x\n",
                tokens: 7,
                ..Run::default()
            }])
        };
        run(&mut w, "Sweep.", label);
        assert_eq!(
            (bins(&w), agy_ran(&w.calls[0])),
            (vec!["agy"], format!("gemini-3.8-flash {id}")),
            "{label}"
        );
        assert!(
            w.said
                .last()
                .unwrap()
                .ends_with(&format!("gemini-3.8-flash · {effort} · workflows off")),
            "{:?}",
            w.said
        );
        assert_eq!(
            file(&w, &format!("{}.source", ANSWER.replace("build", label))),
            format!(
                r#"{{"source":"antigravity","model":"gemini-3.8-flash","effort":"{id}","out_till":0}}"#
            )
        );
    }
    let mut refused_flash = Fake {
        source: gemini,
        settings: "gemini-3.8-flash high off",
        ..world(&[failed(QUOTA, ""), answered("READY x\n")])
    };
    run(&mut refused_flash, "Sweep.", "docsweep");
    assert_eq!(
        (
            bins(&refused_flash),
            after(&refused_flash.calls[1], "--model")
        ),
        (vec!["agy", "claude"], Some("sonnet"))
    ); // the docs sweep's Claude model, no wait
    assert!(refused_flash.slept.is_empty());
    let mut refused_triage = Fake {
        source: gemini,
        settings: "gemini-3.8-flash high off",
        ..world(&[failed(QUOTA, ""), answered("READY x\n")])
    };
    run(&mut refused_triage, "Triage.", "triage");
    assert_eq!(
        (
            bins(&refused_triage),
            after(&refused_triage.calls[1], "--model")
        ),
        (vec!["agy", "claude"], Some("opus"))
    );
    assert_eq!(refused_flash.refusals[0].2, Pool::Gemini);
    assert!(
        refused_flash
            .said
            .last()
            .unwrap()
            .ends_with("sonnet · high · workflows off"),
        "{:?}",
        refused_flash.said
    );
    let mut groom = Fake {
        source: both,
        settings: "gemini-3.8-flash high off",
        ..world(&[answered("READY x\n")])
    };
    run(&mut groom, "Groom.", "groom"); // a groom with a Gemini setting has no Antigravity step: Claude Code takes it
    assert_eq!(
        (bins(&groom), after(&groom.calls[0], "--model")),
        (vec!["claude"], Some("opus"))
    );
}

#[test]
fn two_ends_with_no_result_rest_the_pool() {
    // Antigravity ending with no result and no refusal goes on as Claude at once, with no wait written
    let mut once = Fake {
        source: gemini,
        ..world(&[
            Run {
                answer: "I did some work\n",
                sid: "conv-1\n",
                ..Run::default()
            },
            answered(READY),
        ])
    };
    let end = run(&mut once, "Do the task.", "build");
    assert_eq!(
        (
            end.result.as_str(),
            bins(&once),
            once.refusals.len(),
            once.slept.len()
        ),
        ("READY abc1234 build", vec!["agy", "claude"], 0, 0)
    );
    // two in a row count as a refusal: five hours of rest
    let mut twice = Fake {
        source: gemini,
        misses: 1,
        ..world(&[answered("half\n"), answered(READY)])
    };
    run(&mut twice, "Do the task.", "build");
    assert_eq!(
        twice.refusals,
        [(
            "two sessions in a row ended with no result".to_string(),
            now_s() + 5 * 3600,
            Pool::Gemini
        )]
    );
}

#[test]
fn a_pool_at_zero_percent_is_skipped_and_fable_high_runs_on_neon_xhigh() {
    let left = |percent: u8| {
        Some(Quota {
            percent,
            of: "the week".into(),
            until: 1793000000,
        })
    };
    let mut low = Fake {
        source: gemini,
        quota: |pool| {
            if pool == Pool::Gemini {
                Some(Quota {
                    percent: 0,
                    of: "the week".into(),
                    until: 1793000000,
                })
            } else {
                None
            }
        },
        ..world(&[answered("READY x\n")])
    };
    run(&mut low, "Do it.", "build");
    assert_eq!(
        (low.skipped.clone(), bins(&low)),
        (vec![(Pool::Gemini, 0)], vec!["claude"])
    );
    let mut both_low = Fake {
        source: both,
        quota: |_| {
            Some(Quota {
                percent: 0,
                of: "the week".into(),
                until: 1793000000,
            })
        },
        ..world(&[answered("READY x\n")])
    };
    run(&mut both_low, "Do it.", "build");
    assert_eq!(
        (both_low.skipped.clone(), bins(&both_low)),
        (vec![(Pool::Gemini, 0)], vec!["claude"]),
        "only the pool of a step in the chain is looked at"
    );
    let mut ok = Fake {
        source: gemini,
        quota: |pool| {
            if pool == Pool::Gemini {
                Some(Quota {
                    percent: 1,
                    of: "the week".into(),
                    until: 1793000000,
                })
            } else {
                None
            }
        },
        ..world(&[Run {
            answer: "READY x\n",
            tokens: 1,
            ..Run::default()
        }])
    };
    run(&mut ok, "Do it.", "build");
    assert_eq!(
        (ok.skipped.len(), agy_ran(&ok.calls[0]).as_str()),
        (0, "gemini-4-neon high")
    );
    assert_eq!(left(1).unwrap().percent, 1);
    // Claude nearly spent does not skip Gemini: each quota group checks its own family
    let mut sweep = Fake {
        source: gemini,
        settings: "gemini-3.8-flash high off",
        quota: |pool| {
            Some(Quota {
                percent: if pool == Pool::Gemini { 98 } else { 1 },
                of: "the week".into(),
                until: 1793000000,
            })
        },
        ..world(&[Run {
            answer: "READY x\n",
            tokens: 1,
            ..Run::default()
        }])
    };
    run(&mut sweep, "Sweep.", "docsweep");
    assert_eq!(
        (sweep.skipped.len(), agy_ran(&sweep.calls[0]).as_str()),
        (0, "gemini-3.8-flash high")
    );

    // a Fable stage on Antigravity runs on Neon at the effort its row says
    let xhigh = prw_dev::reader::agy::cached(Some(
        r#"{"at":1,"err":"","models":[{"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high","xhigh"]}]}"#,
    ));
    let mut fable = Fake {
        source: gemini,
        settings: "fable high off",
        catalog: Some(xhigh),
        ..world(&[Run {
            answer: READY,
            tokens: 1,
            ..Run::default()
        }])
    };
    run(&mut fable, "Do the task.", "build");
    assert_eq!(agy_ran(&fable.calls[0]), "gemini-4-neon xhigh");
}

#[test]
fn fables_own_limit_starts_the_session_again_at_once_on_opus_at_the_old_effort() {
    let mut w = Fake {
        settings: "fable high off",
        ..world(&[
            answered("You've reached your Fable limit\n"),
            answered(READY),
        ])
    };
    let end = Session::run(
        &mut w,
        "do it",
        "plan",
        Opts {
            size: "XL".into(),
            ..Opts::default()
        },
    );
    assert_eq!(
        (end.result.as_str(), w.calls.len()),
        ("READY abc1234 build", 2)
    );
    assert_eq!(
        (
            after(&w.calls[0], "--model"),
            after(&w.calls[0], "--effort")
        ),
        (Some("fable"), Some("high"))
    );
    assert_eq!(
        (
            after(&w.calls[1], "--model"),
            after(&w.calls[1], "--effort")
        ),
        (Some("opus"), Some("max"))
    );
    assert!(w.said.iter().any(|line| line.contains(
        "Fable's limit (claude-fable-5-2) is reached: it starts again at once on Opus at max"
    )));
    assert!(w.slept.is_empty());
    // a normal end does not
    let mut plain = Fake {
        settings: "fable high off",
        ..world(&[answered(READY)])
    };
    Session::run(
        &mut plain,
        "do it",
        "plan",
        Opts {
            size: "L".into(),
            ..Opts::default()
        },
    );
    assert_eq!(plain.calls.len(), 1);
}

#[test]
fn the_ends_words_are_read() {
    let resets = "You've hit your session limit · resets 3pm (Europe/Athens)";
    // (its answer, its stderr): limited, Fable's limit, offline, the login, the credit
    let table: [(&str, &str, [bool; 5]); 16] = [
        (
            "Claude AI usage limit reached|1759845600\n",
            "",
            [true, false, false, false, false],
        ),
        (
            "",
            "You've hit your weekly limit · resets Oct 9\n",
            [true, false, false, false, false],
        ),
        (
            "",
            "API Error: Rate limit\n",
            [true, false, false, false, false],
        ),
        (
            "",
            "You've reached your Fable limit\n",
            [true, true, false, false, false],
        ),
        ("usage limit\n1\n2\n3\n4\n5\n", "", [false; 5]), // too far up
        ("READY abc build\n", "nothing\n", [false; 5]),
        (
            "",
            "API Error: Can't reach the API\n",
            [false, false, true, false, false],
        ),
        ("Overloaded", "", [false, false, true, false, false]),
        ("a network error", "", [false, false, true, false, false]),
        ("ECONNRESET\n1\n2\n3\n", "", [false; 5]),
        (
            "Failed to authenticate: OAuth session expired and could not be refreshed\n",
            "",
            [false, false, false, true, false],
        ),
        (
            "",
            "Failed to authenticate: API Error: 401\n",
            [false, false, false, true, false],
        ), // the login, not the network
        (
            "Not logged in · Please run /login",
            "",
            [false, false, false, true, false],
        ),
        ("Invalid API key\n1\n2\n3\n", "", [false; 5]),
        (
            "Credit balance is too low",
            "",
            [false, false, false, false, true],
        ),
        (
            "You hit your usage limit",
            "error: billing_error",
            [true, false, false, false, true],
        ),
    ];
    for (answer, err, expected) in table {
        assert_eq!(
            [
                Ends::limited(answer, err),
                Ends::fable_limited(answer, err),
                Ends::offline(answer, err),
                Ends::login_end(answer, err),
                Ends::credit_gone(answer, err)
            ],
            expected,
            "{answer:?} {err:?}"
        );
    }
    for said in ["Your organization has disabled Claude subscription access for Claude Code · Use an Anthropic API key instead", "Please run /login", "OAuth token has expired", "ENOTFOUND", "ETIMEDOUT"] {
        assert!(Ends::login_end(said, "") != Ends::offline(said, ""), "{said}");
    }
    // the limit's line: the one that says when it resets, else the first; "" when none
    assert_eq!(
        Ends::limit_line("API Error: Rate limit\n", &format!("{resets}\n")),
        resets
    );
    assert_eq!(
        Ends::limit_line("API Error: Rate limit\nusage limit\n", ""),
        "API Error: Rate limit"
    );
    assert_eq!(
        Ends::limit_line(&format!("{resets}\n1\n2\n3\n4\n5\n"), ""),
        ""
    );
    // a background task stopped: the last 3 lines of its stderr, in claude's words then and now
    assert!(Ends::background_stopped(BG_STOPPED) && Ends::background_stopped(BG_TERMINATED));
    assert!(
        !Ends::background_stopped(&format!("{BG_STOPPED}1\n2\n3\n"))
            && !Ends::background_stopped("Background tasks: 1 running\n")
    );
    // the result line: the last READY, WAITING, FAILED or PARKED line, in backticks or bold too
    assert_eq!(
        Session::result_of("READY a build\nnotes\nFAILED build · tests fail\nREADYish\n"),
        "FAILED build · tests fail"
    );
    assert_eq!(
        Session::result_of("PARKED the look is not settled"),
        "PARKED the look is not settled"
    );
    assert_eq!(Session::result_of("All done.\n"), "");
    assert_eq!(
        Session::result_of("notes\n`READY abc1234 build`\n"),
        "READY abc1234 build"
    );
    assert_eq!(
        Session::result_of("**PARKED the look is not settled**"),
        "PARKED the look is not settled"
    );

    // a session the usage limit stopped ends with the wait until it resets (at 13:41 in Athens)
    let mut w = world(&[answered(
        "You've hit your session limit · resets 3pm (Europe/Athens)\n",
    )]);
    let end = run(&mut w, "x", "build");
    assert!(end.limited);
    assert_eq!(
        end.limit_wait,
        LimitWait {
            seconds: 80 * 60,
            again: "again at 15:01 (the limit resets 15:00)".into()
        }
    );
}

fn at(stamp: &str) -> Timestamp {
    stamp.parse().unwrap()
}

/// That time on this Mac's clock
fn here(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> Timestamp {
    jiff::civil::date(year, month, day)
        .at(hour, minute, 0, 0)
        .to_zoned(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp()
}

fn wait(seconds: u64, again: &str) -> LimitWait {
    LimitWait {
        seconds,
        again: again.into(),
    }
}

#[test]
fn the_limit_names_its_reset() {
    let limit = "You've hit your session limit · resets 8:50pm (Europe/Athens)";
    let now = at("2026-10-08T17:26:00Z"); // 20:26 in Athens (EEST, +3)
    let table = [
        (
            limit,
            now,
            wait(25 * 60, "again at 20:51 (the limit resets 20:50)"),
        ),
        // a reset past midnight is the next day (23:40 in Athens)
        (
            "You've hit your limit · resets 12:30am (Europe/Athens)",
            at("2026-10-08T20:40:00Z"),
            wait(51 * 60, "again at 00:31 (the limit resets 00:30)"),
        ),
        // a reset after the clocks went back (02:00 in Athens on 25 October) or forward (01:30 on 28 March) counts the hour
        (
            "You've hit your limit · resets 4:30am (Europe/Athens)",
            at("2026-10-24T23:00:00Z"),
            wait(
                3 * 3600 + 31 * 60,
                "again at 04:31 (the limit resets 04:30)",
            ),
        ),
        (
            "You've hit your limit · resets 4:30am (Europe/Athens)",
            at("2027-03-27T23:30:00Z"),
            wait(2 * 3600 + 60, "again at 04:31 (the limit resets 04:30)"),
        ),
        // no time in the message waits 30 min
        ("", now, LimitWait::none()),
        ("API Error: Rate limit", now, LimitWait::none()),
        (
            "You've hit your weekly limit · resets Oct 9",
            now,
            LimitWait::none(),
        ),
        ("Claude usage limit reached", now, LimitWait::none()),
        // a reset more than 5 h away, a zone nobody knows or a time that is no time: 30 min
        (
            "You've hit your limit · resets 8:20pm (Europe/Athens)",
            now,
            LimitWait::none(),
        ), // tomorrow
        (
            "You've hit your limit · resets 2am (Europe/Athens)",
            now,
            LimitWait::none(),
        ), // 5 h 34 min
        (
            "You've hit your limit · resets 8:50pm (Mars/Olympus)",
            now,
            LimitWait::none(),
        ),
        (
            "You've hit your limit · resets 13pm",
            now,
            LimitWait::none(),
        ),
        (
            "You've hit your limit · resets 8:75pm",
            now,
            LimitWait::none(),
        ),
        // "will reset at 3pm" reads the same
        (
            "Claude usage limit reached. Your limit will reset at 9pm (Europe/Athens).",
            now,
            wait(35 * 60, "again at 21:01 (the limit resets 21:00)"),
        ),
        // no zone: the Mac's clock; a 24 h time; an hour alone
        (
            "You've hit your limit · resets 8:50pm",
            here(2026, 10, 8, 20, 26),
            wait(25 * 60, "again at 20:51 (the limit resets 20:50)"),
        ),
        (
            "You've hit your limit · resets 20:50",
            here(2026, 10, 8, 20, 26),
            wait(25 * 60, "again at 20:51 (the limit resets 20:50)"),
        ),
        (
            "You've hit your limit · resets 10pm",
            here(2026, 10, 8, 20, 26),
            wait(95 * 60, "again at 22:01 (the limit resets 22:00)"),
        ),
        // the older time stamp, once it is past
        (
            "Claude AI usage limit reached|1759845600",
            at("2025-10-07T14:00:01Z"),
            LimitWait::none(),
        ),
    ];
    for (line, now, expected) in table {
        assert_eq!(LimitWait::after(line, now), expected, "{line}");
    }
    assert_eq!(
        LimitWait::after(limit, at("2026-10-08T17:26:40Z")).seconds,
        24 * 60 + 20
    ); // whole seconds
    assert_eq!(
        LimitWait::after("You've hit your limit · resets 1:26am (Europe/Athens)", now).seconds,
        5 * 3600 + 60
    ); // 5 h
    assert_eq!(
        (LimitWait::none().seconds, LimitWait::none().again.as_str()),
        (1800, "again in 30 min")
    );
    // the older "usage limit reached|<time stamp>" waits until a minute after that time
    assert_eq!(
        LimitWait::after(
            "Claude AI usage limit reached|1759845600",
            at("2025-10-07T13:00:00Z")
        )
        .seconds,
        3660
    );
    // the reset and its zone, as read from the line
    let reset = Reset::of(limit, now).unwrap();
    assert_eq!(
        (reset.at, reset.zone.as_str()),
        (at("2026-10-08T17:50:00Z"), "Europe/Athens")
    );
    assert_eq!(
        Reset::of("You've hit your limit · RESETS 12PM (Europe/Athens)", now)
            .unwrap()
            .at,
        at("2026-10-09T09:00:00Z")
    );
    assert_eq!(Reset::of("no reset here", now), None);
}

#[test]
fn a_refusal_names_its_wait() {
    let now = at("2026-10-30T18:00:00Z");
    let after = |seconds: i64| now.as_second() + seconds;
    let real = include_str!("../fixtures/agy-refused-stderr.txt"); // a real refusal's words (2026-10-30)
    let table = [
        (
            "Individual quota reached. Resets in 2h49m28s.",
            after(2 * 3600 + 49 * 60 + 28),
        ),
        ("quota reached, retry in 2h 30m", after(2 * 3600 + 30 * 60)),
        ("try again after 3h58m", after(3 * 3600 + 58 * 60)),
        ("AGY_ERROR: {\"status\":\"UNKNOWN\"}", after(5 * 3600)),
        ("retry in 500ms", after(5 * 3600)), // milliseconds are no minutes
    ];
    for (line, until) in table {
        assert_eq!(Agy::refusal_until(line, now), until, "{line}");
    }
    assert_eq!(
        Agy::refusal_until(&Agy::refusal_line(real), now),
        after(2 * 3600 + 49 * 60 + 28)
    );
    let clock =
        Timestamp::from_second(Agy::refusal_until("quota reached, resets 21:40", now)).unwrap(); // the next 21:40 on this Mac's clock
    assert_eq!(
        clock
            .to_zoned(jiff::tz::TimeZone::system())
            .strftime("%H:%M")
            .to_string(),
        "21:40"
    );
    assert!(clock > now && clock.as_second() - now.as_second() <= 24 * 3600);

    // a refusal is an AGY_ERROR line or a sign-in line, among the last 5 lines of its stderr
    assert!(Agy::refused(real) && Agy::refusal_line(real).starts_with("AGY_ERROR:"));
    assert!(
        Agy::refused("some noise\nAGY_ERROR: {\"status\":\"UNAVAILABLE\"}\n")
            && Agy::refused("Please sign in to Antigravity first\n")
    );
    for none in [
        "getaddrinfo ENOTFOUND api.example.com\n",
        "You've hit your usage limit · resets 9pm\n",
        "READY abc1234 build\n",
        "redesigning the cache\nauthentication cached\nblog in progress\n",
        "AGY_ERROR: {\"x\":1}\na\nb\nc\nd\ne\n",
    ] {
        assert!(!Agy::refused(none), "{none}");
    }

    // the model id, the arguments, the tokens
    let s = |model: &str, effort: &str| Settings {
        model: model.into(),
        effort: effort.into(),
        flows: String::new(),
    };
    let listed = AgyCatalog::fallback("a test");
    let ends = |model: &str, effort: &str, step: &str| {
        Agy::args("Do it.", "", step, &s(model, effort), &listed)[9..].join(" ")
    };
    for (effort, level) in [
        ("low", "low"),
        ("medium", "medium"),
        ("high", "high"),
        ("xhigh", "high"),
        ("max", "high"),
        ("", "high"),
    ] {
        assert_eq!(
            ends("sonnet", effort, "gemini-4-neon"),
            format!("gemini-4-neon --effort {level}")
        );
    }
    assert_eq!(
        [
            ends("gemini-3.8-flash", "max", "gemini-3.8-flash"),
            ends("gemini-3.8-flash", "max", "gemini-4-argon")
        ],
        [
            "gemini-3.8-flash --effort high",
            "gemini-4-argon --effort high"
        ]
    );
    assert_eq!(
        [
            Agy::tokens_line(8562),
            Agy::tokens_line(950),
            Agy::tokens_line(1250)
        ],
        [
            "Antigravity 8.6k tokens",
            "Antigravity 950 tokens",
            "Antigravity 1.3k tokens"
        ]
    );

    // the last quota read: the pool's limit with the least left; disabled, old or none reads give none (2026-11-04)
    let out = "Claude and GPT models\tWeekly Limit Remaining\t0%\t2026-11-06T16:41:42Z\nClaude and GPT models\tFive Hour Limit Remaining\tdisabled\t\nGemini Models\tWeekly Limit Remaining\t5%\t2026-11-11T00:17:49Z\nGemini Models\tFive Hour Limit Remaining\t99%\t2026-11-04T08:00:00Z\n";
    let read = |stamp: &str, out: &str| {
        json!({"at": at(stamp).as_second(), "ok": true, "out": out}).to_string()
    };
    let now = at("2026-11-04T03:45:00Z");
    assert_eq!(
        Quota::of(&read("2026-11-04T03:43:00Z", out), Pool::Gemini, now),
        Some(Quota {
            percent: 5,
            of: "the week".into(),
            until: at("2026-11-11T00:17:49Z").as_second()
        })
    );
    assert_eq!(
        Quota::of(&read("2026-11-04T03:43:00Z", out), Pool::Claude, now).map(|q| q.percent),
        Some(0)
    );
    assert_eq!(
        Quota::of(&read("2026-11-04T03:25:00Z", out), Pool::Gemini, now),
        None
    ); // 20 minutes old
    assert_eq!(
        Quota::of(
            &read(
                "2026-11-04T03:43:00Z",
                "Gemini Models\tWeekly Limit Remaining\tdisabled\t\n"
            ),
            Pool::Gemini,
            now
        ),
        None
    );
    assert_eq!(Quota::of("", Pool::Gemini, now), None);
    // Argon's own line is read for Argon, not for Gemini (2026-11-22)
    let argon = "Gemini Models\tWeekly Limit Remaining\t9%\t2026-11-11T00:17:49Z\nGemini 4 Argon\tGemini 4 Argon Weekly Limit\t100%\t2026-11-14T00:54:15Z\n";
    assert_eq!(
        Quota::of(&read("2026-11-04T03:43:00Z", argon), Pool::Argon, now).map(|q| q.percent),
        Some(100)
    );
    assert_eq!(
        Quota::of(&read("2026-11-04T03:43:00Z", argon), Pool::Gemini, now).map(|q| q.percent),
        Some(9)
    );
    assert_eq!(
        Quota::of(
            &read(
                "2026-11-04T03:43:00Z",
                "Gemini Models\tWeekly Limit Remaining\t9%\t2026-11-11T00:17:49Z\n"
            ),
            Pool::Argon,
            now
        ),
        None
    );
}

#[test]
fn the_prompt_gets_its_tools_state_and_work_folders() {
    use std::path::Path;
    let text = "Run {TOOLS}/board-window/target/release/prw-dev run and {TOOLS}/x; read {STATE_DIR}/skills; build in ../pr-watch-work/dev, fix in ../pr-watch-work/fix.";
    let (tools, repo, state) = (
        Path::new("/c/pr-watch/dev"),
        Path::new("/c/pr-watch"),
        Path::new("/h/.pr-watch"),
    );
    let beside = Texts::fill(text, tools, state, Path::new("/c/pr-watch-work"), repo);
    assert_eq!(beside, "Run /c/pr-watch/dev/board-window/target/release/prw-dev run and /c/pr-watch/dev/x; read /h/.pr-watch/skills; build in ../pr-watch-work/dev, fix in ../pr-watch-work/fix.");
    // the work folders somewhere else (setup's link to pr-watch-work.noindex, PR_WATCH_WORK): their full path
    let linked = Texts::fill(
        text,
        tools,
        state,
        Path::new("/c/pr-watch-work.noindex"),
        repo,
    );
    assert!(
        linked.ends_with(
            "build in /c/pr-watch-work.noindex/dev, fix in /c/pr-watch-work.noindex/fix."
        ),
        "{linked}"
    );

    // PR Watch's state folder: the one its settings name (~ is the home), else the app's own
    let home =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("session-home-{}", std::process::id()));
    let app = home.join("Library/Application Support/PR Watch");
    std::fs::create_dir_all(&app).unwrap();
    assert_eq!(SessionWorld::app_state_dir(&home), app.join("state"));
    std::fs::write(app.join("config.json"), r#"{"state_dir": "~/.pr-watch"}"#).unwrap();
    assert_eq!(SessionWorld::app_state_dir(&home), home.join(".pr-watch"));
    std::fs::write(app.join("config.json"), r#"{"state_dir": "/elsewhere/~"}"#).unwrap();
    assert_eq!(
        SessionWorld::app_state_dir(&home),
        Path::new("/elsewhere/~")
    );
    std::fs::write(app.join("config.json"), r#"{"state_dir": ""}"#).unwrap();
    assert_eq!(SessionWorld::app_state_dir(&home), app.join("state"));
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_review_on_fables_limit_starts_again_on_opus_high() {
    let mut w = Fake {
        settings: "fable high off",
        ..world(&[
            answered("You've reached your Fable limit\n"),
            answered("READY 0 finds\n"),
        ])
    };
    let end = Session::run(
        &mut w,
        "review it",
        "review",
        Opts {
            size: "XL".into(),
            ..Opts::default()
        },
    );
    assert_eq!((end.result.as_str(), w.calls.len()), ("READY 0 finds", 2));
    assert_eq!(
        (
            after(&w.calls[0], "--model"),
            after(&w.calls[0], "--effort")
        ),
        (Some("fable"), Some("high"))
    );
    assert_eq!(
        (
            after(&w.calls[1], "--model"),
            after(&w.calls[1], "--effort")
        ),
        (Some("opus"), Some("high"))
    ); // not max: a review is high
    assert!(w.asked.contains(&("review".to_string(), "XL".to_string())));
}

#[test]
fn a_groom_on_fables_limit_starts_again_on_opus_high() {
    let mut w = Fake {
        settings: "fable high off",
        ..world(&[
            answered("You've reached your Fable limit\n"),
            answered("READY groom\n"),
        ])
    };
    let end = Session::run(&mut w, "groom it", "groom", Opts::default());
    assert_eq!((end.result.as_str(), w.calls.len()), ("READY groom", 2));
    assert_eq!(
        (
            after(&w.calls[0], "--model"),
            after(&w.calls[0], "--effort")
        ),
        (Some("fable"), Some("high"))
    );
    assert_eq!(
        (
            after(&w.calls[1], "--model"),
            after(&w.calls[1], "--effort")
        ),
        (Some("opus"), Some("high"))
    );
    assert!(
        w.said
            .iter()
            .any(|s| s.contains("groom session: Fable's limit") && s.ends_with("on Opus at high")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_fable_review_on_an_antigravity_runner_starts_on_claude() {
    let mut w = Fake {
        source: gemini,
        settings: "fable high off",
        ..world(&[answered("READY 0 finds\n")])
    };
    Session::run(
        &mut w,
        "review it",
        "review",
        Opts {
            size: "L".into(),
            ..Opts::default()
        },
    );
    assert_eq!(
        bins(&w),
        ["claude"],
        "the Plan order has no Antigravity step"
    );
}

#[test]
fn a_build_source_names_its_review_and_an_s_build_none() {
    let mut l = Fake {
        settings: "fable high off",
        ..world(&[answered(READY)])
    };
    Session::run(
        &mut l,
        "build it",
        "build",
        Opts {
            size: "L".into(),
            ..Opts::default()
        },
    );
    assert_eq!(
        file(&l, &format!("{ANSWER}.source")),
        r#"{"source":"claude","model":"fable","effort":"high","out_till":0,"review":{"model":"fable","effort":"high"}}"#
    );
    assert!(l.asked.contains(&("review".to_string(), "L".to_string())));
    let mut s = Fake {
        settings: "fable high off",
        ..world(&[answered(READY)])
    };
    Session::run(
        &mut s,
        "build it",
        "build",
        Opts {
            size: "S".into(),
            ..Opts::default()
        },
    );
    assert_eq!(
        file(&s, &format!("{ANSWER}.source")),
        r#"{"source":"claude","model":"fable","effort":"high","out_till":0}"#
    );
    assert!(s.asked.iter().all(|(stage, _)| stage != "review"));
}

#[test]
fn an_order_session_runs_api_then_agy_then_the_subscription() {
    // a resting credit is passed over: the build starts on Antigravity's Neon
    let mut rests = Fake {
        pick: Some(Source::Order),
        source: gemini,
        ..world(&[answered(READY)])
    };
    run(&mut rests, "Do it.", "build");
    assert_eq!(bins(&rests), ["agy"]);
    // the credit runs out in a session: it goes on at once on Antigravity's Neon, told to look at the folder, and says so once
    let gone = Run {
        answer: "Credit balance is too low\n",
        sid: "sid-1\n",
        ..Run::default()
    };
    let mut w = Fake {
        pick: Some(Source::Order),
        api_ready: true,
        source: gemini,
        ..world(&[
            gone,
            Run {
                answer: READY,
                tokens: 3,
                ..Run::default()
            },
        ])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["api", "agy"])
    );
    assert!(w.calls[1].args[1].starts_with(AGY_GOES_ON));
    assert_eq!(
        w.said
            .iter()
            .filter(|line| *line == "credit flag off")
            .count(),
        1
    );
    assert!(
        w.said.iter().any(|line| line.ends_with(
            "the API credit ran out: it goes on at once on Antigravity's Gemini models"
        )),
        "{:?}",
        w.said
    );
    assert!(w.slept.is_empty());
}

#[test]
fn the_credit_running_out_names_the_step_that_runs_not_a_resting_pool() {
    let gone = Run {
        answer: "Credit balance is too low\n",
        sid: "sid-1\n",
        ..Run::default()
    };
    let mut w = Fake {
        pick: Some(Source::Order),
        api_ready: true,
        source: |_| "subscription",
        ..world(&[gone, answered(READY)])
    };
    run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["api", "claude"]);
    assert!(
        w.said
            .iter()
            .any(|line| line
                .ends_with("the API credit ran out: it goes on at once on the subscription")),
        "{:?}",
        w.said
    );
}

#[test]
fn the_credit_running_out_names_the_step_that_runs_not_a_pool_under_ten_percent() {
    let gone = Run {
        answer: "Credit balance is too low\n",
        sid: "sid-1\n",
        ..Run::default()
    };
    let low = |pool: Pool| {
        if pool == Pool::Gemini {
            Some(Quota {
                percent: 0,
                of: "the week".into(),
                until: 1793000000,
            })
        } else {
            None
        }
    };
    let mut w = Fake {
        pick: Some(Source::Order),
        api_ready: true,
        source: gemini,
        quota: low,
        ..world(&[gone, answered(READY)])
    };
    run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["api", "claude"]);
    assert!(
        w.said
            .iter()
            .any(|line| line
                .ends_with("the API credit ran out: it goes on at once on the subscription")),
        "{:?}",
        w.said
    );
}

/// Neon's pool (the Gemini Models family) at 0 % of its five hours; the refill is `until`
fn neon_low(pool: Pool) -> Option<Quota> {
    (pool == Pool::Gemini).then(|| Quota {
        percent: 0,
        of: "the five hours".into(),
        until: 1793000000,
    })
}

#[test]
fn with_no_room_in_the_claude_week_a_session_waits_for_neon_and_never_takes_the_subscription() {
    // Neon is at 0 % and the gate is closed: it waits (said once, with the refill), then starts on Neon when its pool is back
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        source: gemini,
        quota: neon_low,
        no_room: true,
        refill: 3,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy"])
    );
    assert_eq!(after(&w.calls[0], "--model"), Some("gemini-4-neon"));
    assert_eq!(w.slept.len(), 3, "it looked again until the pool was back");
    assert_eq!(
        w.room_waits,
        [Some(1793000000)],
        "said once, with the refill"
    );
}

#[test]
fn neon_refusing_midway_with_no_room_waits_and_goes_on_on_neon() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        source: gemini,
        no_room: true,
        refill: 2,
        ..world(&[failed(QUOTA, ""), answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy", "agy"])
    );
    assert_eq!(w.refusals[0].2, Pool::Gemini);
    assert_eq!(w.room_waits.len(), 1);
    assert!(
        w.said
            .iter()
            .all(|line| !line.contains("as a Claude Code session")),
        "{:?}",
        w.said
    );
    assert!(
        w.calls[1].args[1].starts_with(AGY_GOES_ON),
        "it goes on with the task again"
    );
}

#[test]
fn a_session_that_stops_partway_goes_on_where_the_walk_from_the_top_finds_a_source() {
    let argon_order = vec![
        Step::Agy("gemini-4-neon".into()),
        Step::Agy("gemini-4-argon".into()),
        Step::Subscription,
    ];
    // Neon refuses midway, the Claude week has no room, Argon runs: it goes on on Argon, never waits, never takes the subscription
    let mut argon = Fake {
        pick: Some(Source::Order),
        order: Some(argon_order),
        source: both,
        excluded: Some(Default::default()),
        no_room: true,
        ..world(&[failed(QUOTA, ""), answered(READY)])
    };
    let end = run(&mut argon, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&argon)),
        ("READY abc1234 build", vec!["agy", "agy"])
    );
    assert_eq!(
        [
            agy_ran(&argon.calls[0]).as_str(),
            after(&argon.calls[1], "--model").unwrap()
        ],
        ["gemini-4-neon high", "gemini-4-argon"]
    );
    assert!(
        argon.calls[1].args[1].starts_with(AGY_GOES_ON),
        "it goes on with the task again"
    );
    assert!(argon.slept.is_empty() && argon.room_waits.is_empty());

    // the credit was off when the session began and runs when Neon refuses: it comes before the subscription in the order, so it goes on there
    let opens = Run {
        err: QUOTA,
        opens_api: true,
        ..Run::default()
    };
    let mut api = Fake {
        pick: Some(Source::Order),
        order: Some(vec![
            Step::Api,
            Step::Agy("gemini-4-neon".into()),
            Step::Subscription,
        ]),
        source: gemini,
        no_room: false,
        ..world(&[opens, answered(READY)])
    };
    let end = run(&mut api, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&api)),
        ("READY abc1234 build", vec!["agy", "api"])
    );
    assert!(
        api.calls[1].args[1].starts_with(AGY_GOES_ON),
        "it goes on with the task again"
    );
}

#[test]
fn a_session_on_the_credit_that_runs_out_with_no_room_waits_for_a_source_and_never_takes_the_subscription(
) {
    let gone = Run {
        answer: "Credit balance is too low\n",
        sid: "sid-1\n",
        ..Run::default()
    };
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Api, Step::Subscription]),
        api_ready: true,
        api_back: 3,
        no_room: true,
        ..world(&[gone, answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["api", "api"]),
        "the subscription is not taken"
    );
    assert_eq!(
        (w.slept.len(), w.room_waits.len()),
        (3, 1),
        "it waited until the credit was back, and said so once"
    );
}

#[test]
fn with_room_in_the_claude_week_neon_under_ten_percent_goes_to_the_subscription_as_before() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        source: gemini,
        quota: neon_low,
        no_room: false,
        ..world(&[answered(READY)])
    };
    run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["claude"]);
    assert!(w.slept.is_empty() && w.room_waits.is_empty());
    // a row on the subscription alone never waits, whatever the gate says
    let mut sub = Fake {
        pick: Some(Source::Subscription),
        no_room: true,
        ..world(&[answered(READY)])
    };
    run(&mut sub, "Do it.", "build");
    assert_eq!(bins(&sub), ["claude"]);
    assert!(sub.slept.is_empty() && sub.room_waits.is_empty());
}

#[test]
fn an_excluded_step_logs_a_skip_line_and_falls_through() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![
            Step::Agy("gemini-4-hydrogen".into()),
            Step::Agy("gemini-4-neon".into()),
            Step::Subscription,
        ]),
        source: gemini,
        ..world(&[Run {
            answer: READY,
            tokens: 2,
            ..Run::default()
        }])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w), agy_ran(&w.calls[0]).as_str()),
        ("READY abc1234 build", vec!["agy"], "gemini-4-neon high")
    );
    assert!(
        w.said.iter().any(|line| line
            .contains("build session: skipped Antigravity gemini-4-hydrogen")
            && line.contains("excluded")),
        "{:?}",
        w.said
    );
    // a docsweep held to excluded gemini-4-hydrogen logs its skip and runs the next step
    let mut sweep = Fake {
        pick: Some(Source::Antigravity),
        settings: "gemini-4-hydrogen high off",
        source: both,
        ..world(&[Run {
            answer: "READY x\n",
            tokens: 1,
            ..Run::default()
        }])
    };
    run(&mut sweep, "Sweep.", "docsweep");
    assert_eq!(
        (bins(&sweep), agy_ran(&sweep.calls[0]).as_str()),
        (vec!["agy"], "gemini-4-neon high")
    );
    assert!(
        sweep.said.iter().any(|line| line
            .contains("docsweep session: skipped Antigravity gemini-4-hydrogen")
            && line.contains("excluded")),
        "{:?}",
        sweep.said
    );
}

#[test]
fn a_claude_or_orchestrator_step_of_an_old_file_never_starts_agy() {
    for model in [
        "claude",
        "claude-opus-5-5",
        "gpt-oss-120b-medium",
        "gemini-pro-orchestrator-g1-pro",
    ] {
        let mut w = Fake {
            pick: Some(Source::Order),
            order: Some(vec![Step::Agy(model.into()), Step::Subscription]),
            source: both,
            no_room: true,
            ..world(&[answered(READY)])
        };
        let end = run(&mut w, "Do it.", "build");
        assert_eq!(
            (end.result.as_str(), bins(&w)),
            ("READY abc1234 build", vec!["claude"]),
            "{model}"
        );
        assert!(w.slept.is_empty() && w.room_waits.is_empty(), "{model}");
    }
}

/// Quota lines by pool: the Gemini week at 9 %, Claude's at 50 %, and Argon's `argon` percent
fn argon_at(argon: u8) -> impl Fn(Pool) -> Option<Quota> {
    move |pool| {
        let percent = match pool {
            Pool::Gemini => 9,
            Pool::Claude => 50,
            Pool::Argon => argon,
        };
        Some(Quota {
            percent,
            of: "the week".into(),
            until: 1793000000,
        })
    }
}

#[test]
fn an_argon_step_is_judged_by_its_own_week_and_refusal() {
    let order = || {
        Some(vec![
            Step::Agy("gemini-4-argon".into()),
            Step::Agy("gemini-4-neon".into()),
            Step::Subscription,
        ])
    };
    // the Gemini week at 9 % does not hold Argon back: its own week is at 100 %
    let mut ok = Fake {
        pick: Some(Source::Order),
        order: order(),
        source: both,
        excluded: Some(Default::default()),
        quota: |p| argon_at(100)(p),
        ..world(&[Run {
            answer: READY,
            tokens: 3,
            ..Run::default()
        }])
    };
    run(&mut ok, "Do it.", "build");
    assert_eq!(
        (
            bins(&ok),
            agy_ran(&ok.calls[0]).as_str(),
            ok.skipped.clone()
        ),
        (vec!["agy"], "gemini-4-argon high", vec![])
    );
    // Argon's own week at 0 %: the step is skipped, and the session goes on to the next step
    let mut low = Fake {
        pick: Some(Source::Order),
        order: order(),
        source: both,
        excluded: Some(Default::default()),
        quota: |p| argon_at(0)(p),
        ..world(&[answered(READY)])
    };
    run(&mut low, "Do it.", "build");
    assert!(low.skipped.contains(&(Pool::Argon, 0)), "{:?}", low.skipped);
    assert!(
        low.calls
            .iter()
            .all(|call| !call.args.contains(&"gemini-4-argon".to_string())),
        "Argon must not start"
    );
    // a refusal of Argon rests Argon, not the Claude or Gemini pool
    let mut refused = Fake {
        pick: Some(Source::Order),
        order: order(),
        source: both,
        excluded: Some(Default::default()),
        ..world(&[failed(QUOTA, ""), answered(READY)])
    };
    run(&mut refused, "Do it.", "build");
    assert_eq!(
        refused.refusals.iter().map(|r| r.2).collect::<Vec<_>>(),
        [Pool::Argon]
    );
}

#[test]
fn an_excluded_subscription_is_skipped_and_never_runs() {
    let sub_ex = std::collections::BTreeMap::from([(
        "subscription".to_string(),
        vec!["sonnet".to_string()],
    )]);
    let mut held = Fake {
        pick: Some(Source::Subscription),
        settings: "sonnet high off",
        excluded: Some(sub_ex.clone()),
        ..world(&[answered(READY)])
    };
    let end = run(&mut held, "Do it.", "build");
    assert!(held.calls.is_empty(), "excluded Subscription must not run");
    assert!(end.result.starts_with("FAILED "), "{end:?}");
    assert!(
        held.said
            .iter()
            .any(|line| line.contains("skipped Subscription sonnet, it is excluded")),
        "{:?}",
        held.said
    );

    // API credit runs out and Subscription is excluded: stops instead of running excluded Subscription
    let gone = Run {
        answer: "Credit balance is too low\n",
        sid: "sid-1\n",
        ..Run::default()
    };
    let mut after_api = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Api, Step::Subscription]),
        api_ready: true,
        settings: "sonnet high off",
        excluded: Some(sub_ex),
        ..world(&[gone, answered(READY)])
    };
    let end = run(&mut after_api, "Do it.", "build");
    assert_eq!(bins(&after_api), ["api"]);
    assert!(end.credit && end.result.is_empty());
}

#[test]
fn credit_running_out_with_excluded_subscription_waits_for_antigravity_when_no_room() {
    let sub_ex = std::collections::BTreeMap::from([(
        "subscription".to_string(),
        vec!["sonnet".to_string()],
    )]);
    let gone = Run {
        answer: "Credit balance is too low\n",
        sid: "sid-1\n",
        ..Run::default()
    };
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![
            Step::Api,
            Step::Agy("gemini-4-neon".into()),
            Step::Subscription,
        ]),
        api_ready: true,
        source: gemini,
        quota: neon_low,
        no_room: true,
        refill: 2,
        settings: "sonnet high off",
        excluded: Some(sub_ex),
        ..world(&[
            gone,
            Run {
                answer: READY,
                tokens: 4,
                ..Run::default()
            },
        ])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["api", "agy"])
    );
    assert_eq!(after(&w.calls[1], "--model"), Some("gemini-4-neon"));
    assert!(
        w.calls[1].args[1].starts_with(AGY_GOES_ON),
        "it goes on with the task again"
    );
    assert_eq!(w.slept.len(), 2, "it waited until Neon refilled");
    assert_eq!(
        w.room_waits,
        [Some(1793000000)],
        "waited for room with Neon's refill"
    );
    assert_eq!(
        w.said
            .iter()
            .filter(|line| *line == "credit flag off")
            .count(),
        1
    );
}

#[test]
fn equal_levels_and_listed_agy_efforts_reach_agy() {
    // Sonnet high runs Neon low
    let mut sonnet = Fake {
        source: both,
        settings: "sonnet high off",
        ..world(&[Run {
            answer: READY,
            tokens: 4,
            ..Run::default()
        }])
    };
    run(&mut sonnet, "Do it.", "build");
    assert_eq!(agy_ran(&sonnet.calls[0]), "gemini-4-neon low");
    assert_eq!(
        file(&sonnet, &format!("{ANSWER}.source")),
        r#"{"source":"antigravity","model":"gemini-4-neon","effort":"low","out_till":0}"#
    );
    assert!(
        sonnet
            .said
            .last()
            .unwrap()
            .ends_with("gemini-4-neon · low · workflows off"),
        "{:?}",
        sonnet.said
    );

    // Opus xhigh falls to Neon high
    let mut opus = Fake {
        source: both,
        settings: "opus xhigh off",
        ..world(&[Run {
            answer: READY,
            tokens: 4,
            ..Run::default()
        }])
    };
    run(&mut opus, "Do it.", "build");
    assert_eq!(agy_ran(&opus.calls[0]), "gemini-4-neon high");
    assert!(
        opus.said
            .last()
            .unwrap()
            .ends_with("gemini-4-neon · high · workflows off"),
        "{:?}",
        opus.said
    );

    // Unmapped Opus low runs Neon low
    let mut unmapped = Fake {
        source: gemini,
        settings: "opus low off",
        ..world(&[Run {
            answer: READY,
            tokens: 2,
            ..Run::default()
        }])
    };
    run(&mut unmapped, "Do it.", "build");
    assert_eq!(agy_ran(&unmapped.calls[0]), "gemini-4-neon low");
    assert!(
        unmapped
            .said
            .last()
            .unwrap()
            .ends_with("gemini-4-neon · low · workflows off"),
        "{:?}",
        unmapped.said
    );

    // Fable high passes --effort xhigh when agy's catalog lists xhigh for Neon, else --effort high
    let with_xhigh = prw_dev::reader::agy::cached(Some(
        r#"{"at":1,"err":"","models":[{"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high","xhigh"]}]}"#,
    ));
    let mut listed = Fake {
        source: both,
        settings: "fable high off",
        catalog: Some(with_xhigh),
        ..world(&[Run {
            answer: READY,
            tokens: 6,
            ..Run::default()
        }])
    };
    run(&mut listed, "Do it.", "build");
    assert_eq!(bins(&listed), ["agy"]);
    assert_eq!(agy_ran(&listed.calls[0]), "gemini-4-neon xhigh");
    assert_eq!(
        file(&listed, &format!("{ANSWER}.source")),
        r#"{"source":"antigravity","model":"gemini-4-neon","effort":"xhigh","out_till":0}"#
    );
    assert!(
        listed
            .said
            .last()
            .unwrap()
            .ends_with("gemini-4-neon · xhigh · workflows off"),
        "{:?}",
        listed.said
    );

    let without_xhigh = prw_dev::reader::agy::cached(Some(
        r#"{"at":1,"err":"","models":[{"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high"]}]}"#,
    ));
    let mut capped = Fake {
        source: both,
        settings: "fable high off",
        catalog: Some(without_xhigh),
        ..world(&[Run {
            answer: READY,
            tokens: 6,
            ..Run::default()
        }])
    };
    run(&mut capped, "Do it.", "build");
    assert_eq!(agy_ran(&capped.calls[0]), "gemini-4-neon high");
    assert_eq!(
        file(&capped, &format!("{ANSWER}.source")),
        r#"{"source":"antigravity","model":"gemini-4-neon","effort":"high","out_till":0}"#
    );
}

#[test]
fn a_gemini_base_never_falls_to_fable() {
    // triage on gemini-4-neon xhigh: a row pairs it with fable high, but the plan's own Claude model is opus, so the subscription runs opus
    let mut w = Fake {
        pick: Some(Source::Order),
        source: both,
        settings: "gemini-4-neon xhigh off",
        ..world(&[failed(QUOTA, ""), answered("READY triage\n")])
    };
    let end = run(&mut w, "Triage.", "triage");
    assert_eq!(end.result, "READY triage");
    assert_eq!(bins(&w), ["agy", "claude"]);
    assert_eq!(after(&w.calls[1], "--model"), Some("opus"));
}

#[test]
fn equal_mapped_claude_model_respects_exclusions() {
    // triage on gemini-4-neon high maps to opus xhigh: excluding opus (or claude-opus-5-5) on Subscription drops Subscription
    for excluded_name in ["opus", "claude-opus-5-5"] {
        let sub_ex = std::collections::BTreeMap::from([(
            "subscription".to_string(),
            vec![excluded_name.to_string()],
        )]);
        let mut w = Fake {
            pick: Some(Source::Order),
            order: Some(vec![Step::Subscription]),
            source: gemini,
            settings: "gemini-4-neon high off",
            excluded: Some(sub_ex),
            ..world(&[failed(QUOTA, ""), answered("READY x\n")])
        };
        let end = run(&mut w, "Sweep.", "triage");
        assert_eq!(
            bins(&w),
            ["agy"],
            "Subscription running mapped opus must be dropped when {excluded_name} is excluded"
        );
        assert!(end.result.is_empty());
        assert!(
            w.said
                .iter()
                .any(|l| l.contains("skipped Subscription opus, it is excluded")),
            "{:?}",
            w.said
        );
    }

    // excluding sonnet must NOT drop triage on gemini-4-neon high (which maps to opus, not sonnet)
    let sonnet_ex = std::collections::BTreeMap::from([
        ("api".to_string(), vec!["sonnet".to_string()]),
        ("subscription".to_string(), vec!["sonnet".to_string()]),
    ]);
    let mut kept = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription]),
        source: both,
        settings: "gemini-4-neon high off",
        excluded: Some(sonnet_ex),
        ..world(&[failed(QUOTA, ""), answered("READY x\n")])
    };
    let end = run(&mut kept, "Sweep.", "triage");
    assert_eq!(end.result, "READY x");
    assert_eq!(bins(&kept), ["agy", "claude"]);
    assert_eq!(
        (
            after(&kept.calls[1], "--model"),
            after(&kept.calls[1], "--effort")
        ),
        (Some("opus"), Some("xhigh"))
    );
    assert!(
        kept.said.iter().all(|l| !l.contains("is excluded")),
        "{:?}",
        kept.said
    );
}

/// Neon, Argon, the subscription, then the API credit: the order the maintainer asked for (2026-11-22)
fn neon_sub_api() -> Vec<Step> {
    vec![
        Step::Agy("gemini-4-neon".into()),
        Step::Agy("gemini-4-argon".into()),
        Step::Subscription,
        Step::Api,
    ]
}

#[test]
fn a_subscription_in_the_middle_of_the_order_runs_when_the_week_has_room() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        api_ready: true,
        source: gemini,
        quota: neon_low,
        no_room: false,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["claude"]),
        "Neon is low, the subscription comes before the credit"
    );
    assert!(w.slept.is_empty() && w.room_waits.is_empty());
}

#[test]
fn with_no_room_the_session_goes_on_to_the_api_credit_after_the_subscription() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        api_ready: true,
        source: gemini,
        quota: neon_low,
        no_room: true,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["api"])
    );
    assert!(
        w.slept.is_empty() && w.room_waits.is_empty(),
        "it does not wait"
    );
    assert!(
        w.said
            .iter()
            .any(|line| line
                == "  the Claude week has no room: the session goes on to the API credit"),
        "{:?}",
        w.said
    );
}

#[test]
fn with_no_room_and_nothing_after_the_subscription_able_to_run_the_session_waits_as_before() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        api_ready: false,
        api_back: 2,
        source: gemini,
        quota: neon_low,
        no_room: true,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["api"])
    );
    assert_eq!(
        (w.slept.len(), w.room_waits.len()),
        (2, 1),
        "it waited until the credit was back, and said so once"
    );
}

#[test]
fn the_old_order_with_the_subscription_last_tries_the_credit_first_and_ends_on_the_subscription() {
    let old = vec![
        Step::Agy("gemini-4-neon".into()),
        Step::Api,
        Step::Subscription,
    ];
    let mut credit = Fake {
        pick: Some(Source::Order),
        order: Some(old.clone()),
        api_ready: true,
        source: gemini,
        quota: neon_low,
        no_room: true,
        ..world(&[answered(READY)])
    };
    run(&mut credit, "Do it.", "build");
    assert_eq!(bins(&credit), ["api"]);
    assert!(
        credit
            .said
            .iter()
            .all(|line| !line.contains("goes on to the API credit")),
        "{:?}",
        credit.said
    );
    let mut sub = Fake {
        pick: Some(Source::Order),
        order: Some(old),
        api_ready: false,
        source: gemini,
        quota: neon_low,
        no_room: false,
        ..world(&[answered(READY)])
    };
    run(&mut sub, "Do it.", "build");
    assert_eq!(bins(&sub), ["claude"]);
}

/// At 100 % of the Claude week a job the queue can do without waits in the walk and spends nothing; it goes on after the reset.
/// The runners' sessions and the doctors keep going by the source order (the maintainer, 2026-11-22: "all other jobs should pause
/// at usage 100%", automatically, and back when the usage resets)
#[test]
fn a_job_other_than_the_doctors_waits_while_the_claude_week_is_full() {
    let mut groom = Fake {
        week_full_looks: 2,
        ..world(&[answered("READY groom\n")])
    };
    assert_eq!(run(&mut groom, "Groom.", "groom").result, "READY groom");
    assert_eq!(groom.slept.len(), 2, "it waited two looks for the reset");
    assert_eq!(
        groom
            .said
            .iter()
            .filter(|l| l.contains("the Claude week is at 100 %: it waits for the reset"))
            .count(),
        1,
        "said once: {:?}",
        groom.said
    );
    for label in ["doctor", "plan", "build"] {
        let text: &'static str = Box::leak(format!("READY {label}\n").into_boxed_str());
        let mut w = Fake {
            week_full_looks: 99,
            ..world(&[answered(text)])
        };
        run(&mut w, "Do it.", label);
        assert!(
            w.slept.is_empty() && w.said.iter().all(|l| !l.contains("at 100 %")),
            "{label} does not wait: {:?}",
            w.said
        );
    }
}

/// The week at 100 % passes the subscription over for the API credit, though the gate says room (keep 0): no extra usage is
/// bought (the maintainer, 2026-11-22: "it shouldn't be blocked by claude usage", after paying $5 to unblock a stuck lane)
#[test]
fn a_full_claude_week_goes_to_the_api_credit_though_the_gate_has_room() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        api_ready: true,
        source: gemini,
        quota: neon_low,
        no_room: false,
        week_full_looks: 99,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["api"])
    );
    assert!(w.slept.is_empty(), "it does not wait");
}

/// A subscription session that meets the Claude week's limit goes on at once on the API credit, not again in 30 min
#[test]
fn the_claude_weeks_limit_on_the_subscription_goes_on_at_once_on_the_api_credit() {
    let limit = failed(
        "You've hit your weekly limit · resets 7am (Europe/Chisinau) · out of usage credits",
        "",
    );
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        api_ready: true,
        source: gemini,
        quota: neon_low,
        no_room: false,
        ..world(&[limit, answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["claude", "api"])
    );
    assert!(
        w.said
            .iter()
            .any(|l| l.contains("the Claude week's limit is reached: it goes on at once")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_parked_item_ends_without_resume_or_fallback() {
    let mut w = Fake {
        looks: [false, true, true].into(),
        item_parked: |item, _, slept| item == "My item." && slept > 0,
        ..world(&[failed("", "s9"), answered(READY)])
    };
    let end = Session::run(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "My item.".into(),
            ..Opts::default()
        },
    );
    assert!(end.stopped && end.result.is_empty());
    assert_eq!(w.calls.len(), 1);
    assert_eq!(file(&w, &format!("{ANSWER}.item")), "app\nMy item.\n");
    assert!(
        w.said.last().unwrap().contains("its item was parked"),
        "{:?}",
        w.said
    );

    let mut agy = Fake {
        source: both,
        item_parked: |item, calls, _| item == "My item." && calls >= 1,
        ..world(&[failed("", "conv-1\n"), answered(READY)])
    };
    let end = Session::run(
        &mut agy,
        "Do it.",
        "build",
        Opts {
            item: "My item.".into(),
            ..Opts::default()
        },
    );
    assert!(end.stopped && end.result.is_empty());
    assert_eq!(bins(&agy), ["agy"]);
    assert_eq!(agy.misses, 0);
    assert!(
        !agy.said
            .iter()
            .any(|l| l.contains("as a Claude Code session")),
        "{:?}",
        agy.said
    );
    assert_eq!(file(&agy, &format!("{ANSWER}.item")), "app\nMy item.\n");
}

#[test]
fn antigravity_never_starts_when_the_key_is_gone_and_the_chain_goes_on() {
    let mut w = Fake {
        source: both,
        keys: [true, false].into(),
        ..world(&[answered("READY x\n")])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["claude"], "agy never started");
    assert_eq!(end.result, "READY x");
    let line = "  Antigravity: no Gemini key read from the keychain, agy not started";
    assert_eq!(
        w.said.iter().filter(|said| said.as_str() == line).count(),
        1,
        "{:?}",
        w.said
    );
}

#[test]
fn a_session_started_with_the_ship_lock_held_ends_at_once_where_it_would_wait_for_a_source() {
    for order in [
        sessionkit::neon_order(),
        vec![Step::Api, Step::Subscription],
    ] {
        let mut w = Fake {
            pick: Some(Source::Order),
            order: Some(order),
            source: gemini,
            quota: neon_low,
            api_ready: false,
            no_room: true,
            held: "/state/.ship.lock",
            ..world(&[answered(READY)])
        };
        let end = run(&mut w, "Do it.", "rebase");
        assert!(end.waits(), "{}", end.result);
        assert!(
            w.calls.is_empty() && w.slept.is_empty() && w.room_waits.is_empty(),
            "{} calls, {:?}",
            w.calls.len(),
            w.slept
        );
    }
}
