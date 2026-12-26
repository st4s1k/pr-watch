mod cmd;
mod holdwake;
mod probe;
mod world;

use crate::common::traced;
use crate::sessionkit;
use jiff::Timestamp;
use prw_dev::reader::agy::AgyCatalog;
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::session::agy::{Agy, AGY_GOES_ON};
use prw_dev::session::ends::Ends;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::masters::Masters;
use prw_dev::session::reset::Reset;
use prw_dev::session::world::Real as SessionWorld;
use prw_dev::session::{
    End, Opts, Session, Settings, Texts, BACKGROUND_PROMPT, BASE_TOOLS, NO_WAKEUPS, READ_TOOLS,
    SCREEN_RULE, WAIT_TOOLS, WORKFLOWS_NOTE,
};
use serde_json::{json, Value};
use sessionkit::{
    answered, failed, run_session, world, Call, Fake, HoldFlags, ItemFlags, Run, ANSWER, GUARD,
    MCP, NOW,
};
use std::collections::VecDeque;

const QUOTA: &str = "error: Individual quota reached. Resets in 2h49m28s.\nAGY_ERROR: {\"short_error\":\"RESOURCE_EXHAUSTED (code 429): Individual quota reached. Resets in 2h49m28s.\"}\n";
const READY: &str = "READY abc1234 build\n";
const PLAN_ENDED: &str = "Claude Code can't use your Claude subscription, usually because your plan has ended or a payment is past due · Pay or renew at https://claude.ai/settings/billing (if you just paid, try again shortly)";
const NOT_IN_PLAN: &str = "Claude Code isn't included in your plan · Upgrade to Pro to keep going: https://claude.ai/upgrade (if you just paid, try again shortly)";
const REFUSED_FOR: i64 = 3600;
const GEMINI_SUB: Step = Step::Agy(Pool::Gemini, Way::Subscription);
const GEMINI_API: Step = Step::Agy(Pool::Gemini, Way::Api);

fn ruled(task: &str) -> String {
    format!("{task}\n\n{SCREEN_RULE}")
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(std::string::ToString::to_string).collect()
}

fn run(w: &mut Fake, task: &str, label: &str) -> End {
    run_session(w, task, label, Opts::default())
}

fn bins(w: &Fake) -> Vec<&str> {
    w.calls.iter().map(|call| call.bin.as_str()).collect()
}

fn after<'a>(call: &'a Call, flag: &str) -> Option<&'a str> {
    call.args
        .iter()
        .position(|arg| arg == flag)
        .and_then(|at| call.args.get(at + 1))
        .map(String::as_str)
}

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
                MCP,
                "--disable-slash-commands",
                "--tools",
                WAIT_TOOLS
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
    );
    assert_eq!(
        file(&w, &format!("{ANSWER}.source")),
        r#"{"source":"claude","step":"subscription","model":"opus","effort":"max","out_till":0}"#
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
        offline: false,
        cutoff: prw_dev::session::end::Cutoff::default(),
        limit_wait: LimitWait::none(),
        model: "opus".into(),
        stopped: false,
        ..End::default()
    };
    assert_eq!(end, ended);
    let written: Value = serde_json::to_value(&end).unwrap();
    assert_eq!(
        written["limitWait"],
        json!({"seconds": 1800, "again": "again in 30 min"})
    );
    assert_eq!(
        (&written["fableLimit"], &written["stopped"]),
        (&json!(false), &json!(false))
    );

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
            MCP,
            "--disable-slash-commands",
            "--tools",
            WAIT_TOOLS
        ])
    );
    let fix = ANSWER.replace("build", "fix");
    assert_eq!(
        file(&plain, &format!("{fix}.how")),
        "build · default · default · workflows off\nrunner\nqueue\n"
    );
    assert_eq!(
        file(&plain, &format!("{fix}.source")),
        r#"{"source":"claude","step":"subscription","model":"","effort":"","out_till":0}"#
    );
    assert_eq!(Settings::of(""), Settings::default());
    let low = Settings {
        effort: "low".into(),
        ..Settings::default()
    };
    assert_eq!(
        Session::claude_args("x", "s1", &low, GUARD, "", "{}", "")[..4],
        words(&["-p", "x", "--resume", "s1"])
    );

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
    run_session(&mut build, "Build it.", "build", opts);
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
    assert_eq!(run(&mut default, "x", "build").model, "claude-opus-5-5");
    let mut unknown = Fake {
        settings: "default high off",
        ..world(&[answered(READY)])
    };
    assert_eq!(run(&mut unknown, "x", "build").model, "");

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
        ("tools", "optimizer"),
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
            "pr-watch-finder",
            "pr-watch-optimizer",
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
    );
    assert!(Texts::cut_off(false).starts_with(
        "You were cut off mid-work (the network or Claude's servers dropped); it is back now."
    ));
    assert_eq!(w.slept, [60]);
    assert_eq!(w.said[0], "  build session cut off (the network or the API): it goes on in the same session when it is green");
    assert_eq!(end.result, "READY abc build");
    for call in &w.calls {
        assert_eq!(after(call, "--name"), Some("pr-watch-bugfix"));
        assert_eq!(
            (after(call, "--settings"), after(call, "--disallowedTools")),
            (Some(GUARD), Some("ScheduleWakeup,CronCreate,CronDelete"))
        );
    }
    assert_eq!(
        w.said[1],
        "  build session: READY abc build · $0.42 of [s1] · opus · max · workflows off"
    );
}

#[test]
fn cut_off_by_a_pause_it_goes_on_at_resume() {
    let mut w = Fake {
        looks: [
            None,
            Some(prw_dev::control::holds::Bar::Paused),
            Some(prw_dev::control::holds::Bar::Paused),
        ]
        .into(),
        ..world(&[failed("", "s9"), answered("WAITING for the maintainer\n")])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        w.calls[1].args[..4],
        words(&["-p", &Texts::cut_off(true), "--resume", "s9"])
    );
    assert!(Texts::cut_off(true).contains("(the maintainer paused the runners)"));
    assert_eq!(w.said[..3], ["  build session cut off (paused by you): it goes on in the same session when it is green", "paused by you: no session starts until Resume", "resumed: nothing paused, the health check is green"]);
    assert_eq!(w.slept, [30]);
    assert_eq!(end.result, "WAITING for the maintainer");
}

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
    assert_eq!(w.slept, Vec::<u64>::new());
    assert_eq!(w.said[0], "  build session ended while its background task ran (claude -p stopped it): it goes on in the same session when it is green");
    assert_eq!(end.result, "READY abc build");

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
    assert_eq!(both.slept, Vec::<u64>::new());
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
            end.cutoff.login,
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
    }]);
    run(&mut quiet, "x", "build");
    assert_eq!(quiet.calls.len(), 1);
}

#[test]
fn its_stop_while_it_waits_ends_it_and_a_stop_already_there_holds_no_start() {
    let mut w = Fake {
        looks: [
            None,
            Some(prw_dev::control::holds::Bar::Paused),
            Some(prw_dev::control::holds::Bar::Paused),
        ]
        .into(),
        hold: HoldFlags {
            paused: Some(prw_dev::control::holds::Bar::Paused),
            ..HoldFlags::default()
        },
        came: |stop, slept| stop == "app" && slept > 0,
        ..world(&[failed("", "s9")])
    };
    let end = run_session(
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

    let mut there = Fake {
        came: |stop, _| !stop.is_empty(),
        ..world(&[answered(READY)])
    };
    let end = run_session(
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

    let mut over = || true;
    let mut gone = world(&[answered(READY)]);
    let end = run_session(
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

fn refused_run(words: &'static str) -> Run {
    Run {
        answer: words,
        sid: "s1",
        ..Run::default()
    }
}

fn said_count(w: &Fake, words: &str) -> usize {
    w.said.iter().filter(|line| line.contains(words)).count()
}

fn an_hour_from_now() -> i64 {
    NOW.parse::<Timestamp>().unwrap().as_second() + REFUSED_FOR
}

#[test]
fn a_refusal_on_the_api_credit_writes_login_failed_and_a_result_line_wins() {
    let said = "Your organization has disabled Claude subscription access for Claude Code\n";
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Api, Step::Subscription]),
        api_ready: true,
        ..world(&[refused_run(said), answered(READY)])
    };
    let end = run(&mut w, "x", "build");
    assert_eq!(bins(&w), ["api"]);
    assert_eq!(
        (
            end.result.as_str(),
            end.cutoff.login,
            end.offline,
            end.limited
        ),
        ("", true, false, false)
    );
    assert_eq!(w.login, "17:32\n1000\n");
    let mut done = world(&[answered("Invalid API key\nREADY abc1234 build\n")]);
    assert!(!run(&mut done, "x", "build").cutoff.login);
    assert_eq!((done.login.as_str(), done.refusals.len()), ("", 0));
    assert_eq!(done.answers, [Step::Subscription]);
}

#[test]
fn an_ended_plan_rests_the_subscription_an_hour_and_the_next_source_goes_on_at_once() {
    for words in [PLAN_ENDED, NOT_IN_PLAN] {
        let mut w = Fake {
            agy: true,
            pick: Some(Source::Order),
            order: Some(vec![Step::Subscription, GEMINI_SUB]),
            ..world(&[refused_run(words), answered(READY)])
        };
        let end = run(&mut w, "x", "build");
        assert_eq!(bins(&w), ["claude", "agy"], "{:?}", w.said);
        assert_eq!(end.result, "READY abc1234 build");
        assert_eq!(w.rested, [Step::Subscription]);
        assert_eq!(w.refusals, [(words.to_string(), an_hour_from_now())]);
        assert_eq!((w.login.as_str(), w.slept.len()), ("", 0));
        assert_eq!(w.answers, [GEMINI_SUB], "a refusal is no answer");
    }
}

#[test]
fn an_ended_plan_with_no_other_source_waits_for_the_rests_end_and_tries_claude_again() {
    let sources = [
        (Some(Source::Subscription), None),
        (Some(Source::Order), None),
        (Some(Source::Order), Some(Step::Subscription)),
    ];
    for (pick, pinned) in sources {
        let mut w = Fake {
            pick,
            pinned,
            order: Some(vec![Step::Subscription]),
            refill: 3,
            ..world(&[refused_run(PLAN_ENDED), answered(READY)])
        };
        let end = run(&mut w, "x", "build");
        assert_eq!(end.result, "READY abc1234 build", "{:?}", w.said);
        assert_eq!(bins(&w), ["claude", "claude"]);
        assert_eq!(w.slept, [60, 60, 60]);
        assert_eq!(said_count(&w, "is off"), 0, "{:?}", w.said);
        assert_eq!(said_count(&w, "usage gate"), 0, "{:?}", w.said);
        assert_eq!(
            said_count(&w, "Claude subscription rests until"),
            1,
            "{:?}",
            w.said
        );
        assert_eq!(w.login, "");
    }
}

#[test]
fn a_caller_that_does_not_wait_gets_the_refused_session_back_as_one_that_waits_for_a_source() {
    let mut w = Fake {
        pick: Some(Source::Subscription),
        ..world(&[refused_run(PLAN_ENDED), answered(READY)])
    };
    let end = run_session(
        &mut w,
        "x",
        "build",
        Opts {
            no_source_wait: true,
            ..Opts::default()
        },
    );
    assert!(end.waits(), "{}", end.result);
    assert_eq!((w.calls.len(), w.slept.len()), (1, 0));
}

#[test]
fn a_done_mark_with_no_word_from_claude_is_no_answer_of_claude() {
    let mut w = world(&[refused_run(PLAN_ENDED)]);
    let mut built = || true;
    let end = run_session(
        &mut w,
        "x",
        "build",
        Opts {
            done: Some(&mut built),
            ..Opts::default()
        },
    );
    assert_eq!(end.result, "READY build");
    assert_eq!(w.answers, []);
}

#[test]
fn an_ended_plan_or_sign_in_is_a_refusal_and_a_passing_fault_is_none() {
    for said in [
        PLAN_ENDED,
        NOT_IN_PLAN,
        "Claude Code can't use your Claude subscription, usually because your organization's payment is past due, its plan has ended, or you don't have a seat that includes Claude Code",
        "Login expired · Run /login to sign in again, or re-authenticate your Anthropic profile",
        "Failed to authenticate. API Error: 401 OAuth access token is invalid.",
    ] {
        assert!(Ends::claude_refused(said, ""), "{said}");
        assert!(Ends::claude_refused("", said), "{said}");
        assert!(!Ends::offline(said, ""), "{said}");
        assert_eq!(Ends::refusal_line(&format!("one\n{said}\n"), ""), said);
    }
    for said in [
        "Failed to refresh OAuth token: another Claude Code process is refreshing it or exited mid-refresh",
        "Failed to refresh OAuth token: the disk that holds the Claude Code config directory (~/.claude by default), or your disk quota on it, is full",
        "Failed to refresh OAuth token: can't save to the Keychain. If locked, run `security unlock-keychain`",
        "Failed to authenticate. API Error: 503 Service Unavailable",
    ] {
        assert!(!Ends::claude_refused(said, ""), "{said}");
        assert!(!Ends::claude_refused("", said), "{said}");
        assert!(Ends::offline(said, ""), "it goes on later: {said}");
    }
}

#[test]
fn the_credit_gone_goes_on_at_once_once_with_no_cut_counted() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Api, Step::Subscription]),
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
    assert_eq!(w.slept, Vec::<u64>::new());

    let mut afresh = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Api, Step::Subscription]),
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
    assert!(end.cutoff.credit);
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
fn a_short_ready_sha_of_a_real_commit_uses_the_full_sha_without_logging_not_a_commit() {
    const FULL: &str = "a79d72d2e5f3aaaa000011112222333344445555";
    for answer in [
        "READY a79d72d2e5f3aaaa item title\n",
        "READY A79D72D2E5F3AAAA item title\n",
    ] {
        let mut w = Fake {
            commit: |_| FULL.into(),
            ..world(&[answered(answer)])
        };
        assert_eq!(
            run(&mut w, "Do it.", "build").result,
            format!("READY {FULL} item title")
        );
        assert!(
            !w.said.iter().any(|line| line.contains("not a commit")),
            "{:?}",
            w.said
        );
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
        Agy::args("", step, &s(model, "low"), &listed, &GEMINI_API, "")[10..].join(" ")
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
            "",
            "gemini-4-hydrogen",
            &s("sonnet", "low"),
            &bare,
            &GEMINI_API,
            "",
        )[10..]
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
    let opening = prw_core::cli::Cli::Agy.provider().info().opening.unwrap();
    let first = [
        "-p",
        opening,
        "--dangerously-skip-permissions",
        "--mode",
        "auto",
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
        Agy::args("", "gemini-4-neon", &s, &listed, &GEMINI_API, ""),
        words(&first)
    );
    let on = Agy::args("c-1", "gemini-4-neon", &s, &listed, &GEMINI_API, "");
    assert_eq!(
        on,
        [
            words(&["-p", opening, "--conversation", "c-1"]),
            words(&first[2..])
        ]
        .concat()
    );
}

#[test]
fn only_the_gemini_api_step_gets_settings_and_the_sign_in_steps_carry_none() {
    let s = Settings {
        model: "sonnet".into(),
        effort: "medium".into(),
        flows: String::new(),
    };
    let listed = AgyCatalog::fallback("a test");
    let opening = prw_core::cli::Cli::Agy.provider().info().opening.unwrap();
    let first = [
        "-p",
        opening,
        "--dangerously-skip-permissions",
        "--mode",
        "auto",
        "--disable-slash-commands",
        "--output-format",
        "stream-json",
        "--model",
        "gemini-4-neon",
        "--effort",
        "medium",
    ];
    assert_eq!(
        Agy::args("", "gemini-4-neon", &s, &listed, &GEMINI_SUB, ""),
        words(&first)
    );
    for step in [
        Step::Agy(Pool::Claude, Way::Subscription),
        Step::Agy(Pool::Claude, Way::Api),
    ] {
        assert!(!Agy::args("", "claude-sonnet-5-5", &s, &listed, &step, "")
            .contains(&"--settings".to_string()));
    }
}

#[test]
fn an_orchestrator_cell_passes_its_model_planner_and_executor_and_no_effort() {
    let listed = AgyCatalog::fallback("a test");
    let at = |model: &str, effort: &str, step: &Step| {
        let s = Settings {
            model: model.into(),
            effort: effort.into(),
            flows: String::new(),
        };
        Agy::args("", model, &s, &listed, step, "")
    };
    let neon = at("gemini-pro-orchestrator-neon", "high", &GEMINI_SUB);
    assert_eq!(
        neon[8..],
        words(&[
            "--settings",
            r#"{"orchestrator":{"executor":"Gemini 4 Hydrogen (High)","planner":"Gemini 4 Neon (High)"}}"#,
            "--model",
            "gemini-pro-orchestrator-neon",
        ]),
        "settings, the model and no --effort"
    );
    for (effort, label) in [
        ("low", "Low"),
        ("medium", "Medium"),
        ("high", "High"),
        ("xhigh", "XHigh"),
    ] {
        let args = at("gemini-pro-orchestrator-neon", effort, &GEMINI_SUB);
        let settings = &args[args.iter().position(|a| a == "--settings").unwrap() + 1];
        assert!(
            settings.contains(&format!("Gemini 4 Neon ({label})"))
                && settings.contains(&format!("Gemini 4 Hydrogen ({label})")),
            "{effort}: {settings}"
        );
        assert!(!args.contains(&"--effort".to_string()), "{effort}");
    }
    let carbon = at("gemini-pro-orchestrator", "xhigh", &GEMINI_SUB);
    let settings = &carbon[carbon.iter().position(|a| a == "--settings").unwrap() + 1];
    assert_eq!(
        settings,
        r#"{"orchestrator":{"executor":"Gemini 4 Hydrogen (High)","planner":"Gemini 4 Carbon (High)"}}"#,
        "Carbon has no XHigh: it takes High"
    );
    let plain = at("gemini-4-neon", "high", &GEMINI_SUB);
    assert!(!plain.contains(&"--settings".to_string()));
    assert!(plain.contains(&"--effort".to_string()));
    assert_eq!(
        Agy::settings_of(&GEMINI_API, "gemini-pro-orchestrator-neon", "high").as_deref(),
        Some(
            r#"{"modelProvider":"gemini","orchestrator":{"executor":"Gemini 4 Hydrogen (High)","planner":"Gemini 4 Neon (High)"}}"#
        ),
        "one --settings holds both keys"
    );
}

#[test]
fn a_retry_runs_on_opus_high_and_a_job_on_its_own_key() {
    let mut w = Fake {
        settings: "opus high off",
        ..world(&[answered(READY)])
    };
    let end = run_session(
        &mut w,
        "Build it again.",
        "build",
        Opts {
            retry: true,
            size: "L".into(),
            ..Opts::default()
        },
    );
    assert_eq!(
        w.asked,
        [
            ("retry".to_string(), "L".to_string()),
            ("review".to_string(), "L".to_string())
        ]
    );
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
    assert!(!w.calls[0].args[1].contains("WORKFLOWS ON"));
    assert_eq!(end.model.as_str(), "opus");

    assert_eq!(
        ["plan", "doctor", "triage", "groom", "build", "fix", "rebase", "docsweep"]
            .map(Session::stage_of),
        ["plan", "doctor", "triage", "groom", "build", "build", "build", "docsweep"]
    );
    let mut jobs = Fake {
        settings: "sonnet high off",
        ..world(&[answered(READY), answered(READY), answered("READY groom\n")])
    };
    run_session(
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
    );

    let mut own = world(&[answered("READY x\n")]);
    let settings = Some(Settings {
        model: "sonnet".into(),
        effort: "low".into(),
        flows: String::new(),
    });
    run_session(
        &mut own,
        "Fold?",
        "queue-add",
        Opts {
            settings,
            ..Opts::default()
        },
    );
    assert_eq!(own.asked, []);
    assert_eq!(
        (
            after(&own.calls[0], "--model"),
            after(&own.calls[0], "--effort")
        ),
        (Some("sonnet"), Some("low"))
    );
}

#[test]
fn a_run_on_the_google_sign_in_rests_no_key_and_goes_on_as_claude() {
    let mut w = Fake {
        agy: true,
        order: Some(vec![GEMINI_API, Step::Subscription]),
        settings: "opus medium off",
        signed_in: VecDeque::from([true]),
        ..world(&[failed(QUOTA, ""), answered("READY x\n")])
    };
    run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["agy-key", "claude"]);
    assert!(w.refusals.is_empty(), "{:?}", w.refusals);
}

#[test]
fn a_build_goes_neon_then_claude_code() {
    for label in ["build", "fix"] {
        let mut w = Fake {
            agy: true,
            order: Some(vec![GEMINI_API, Step::Subscription]),
            settings: "opus medium off",
            catalog: Some(AgyCatalog::fallback("a test")),
            ..world(&[failed(QUOTA, ""), answered("READY x\n")])
        };
        let end = run(&mut w, "Do it.", label);
        assert_eq!(bins(&w), ["agy-key", "claude"], "{label}");
        assert_eq!(agy_ran(&w.calls[0]), "gemini-4-neon medium");
        assert_eq!(w.agy_tasks[0], format!("{}\n\nAGY NOTE", ruled("Do it.")));
        assert_eq!(
            after(&w.calls[0], "--settings"),
            Some(r#"{"modelProvider":"gemini"}"#)
        );
        assert_eq!(
            w.calls[1].args[1],
            format!("{AGY_GOES_ON}\n\n{}", ruled("Do it."))
        );
        assert_eq!(after(&w.calls[1], "--resume"), None);
        let until = now_s() + 2 * 3600 + 49 * 60 + 28;
        assert_eq!(w.refusals.iter().map(|r| r.1).collect::<Vec<_>>(), [until]);
        assert!(
            w.refusals[0].0.starts_with("AGY_ERROR: ")
                && w.refusals[0].0.contains("Resets in 2h49m28s")
        );
        assert!(
            w.slept.is_empty()
                && !w.answers.iter().any(Step::is_agy)
                && !w.said.iter().any(|line| line.contains("cut off"))
        );
        let partway: Vec<&String> = w
            .said
            .iter()
            .filter(|line| line.contains("stopped partway"))
            .collect();
        assert_eq!(partway, [&format!("  {label} session: Antigravity stopped partway: it goes on at once as a Claude Code session")]);
        assert_eq!(end.result, "READY x");
        assert_eq!(
            file(&w, &format!("{}.source", ANSWER.replace("build", label))),
            format!(
                r#"{{"source":"claude","step":"subscription","model":"opus","effort":"medium","out_till":{until}}}"#
            )
        );
    }

    let mut neon_answers = Fake {
        agy: true,
        cells: vec![(GEMINI_SUB, "gemini-4-neon high off")],
        ..world(&[Run {
            answer: READY,
            tokens: 5,
            ..Run::default()
        }])
    };
    run(&mut neon_answers, "Do it.", "build");
    assert_eq!(
        (bins(&neon_answers), neon_answers.answers.len()),
        (vec!["agy"], 1)
    );
    assert_eq!(
        neon_answers.said.last().unwrap(),
        "  build session: READY abc1234 build · Antigravity 5 tokens · gemini-4-neon · high"
    );
    assert_eq!(
        file(&neon_answers, &format!("{ANSWER}.source")),
        r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"high","out_till":0}"#
    );

    let mut agy = Fake {
        agy: true,
        cells: vec![(GEMINI_SUB, "gemini-4-neon high off")],
        ..world(&[Run {
            answer: READY,
            sid: "conv-1\n",
            tokens: 8562,
            ..Run::default()
        }])
    };
    run(&mut agy, "Do the task.", "build");
    assert_eq!(
        agy.said,
        ["  build session: READY abc1234 build · Antigravity 8.6k tokens · gemini-4-neon · high"]
    );
    let mut plan = Fake {
        agy: true,
        ..world(&[answered("READY x\n")])
    };
    run(&mut plan, "Plan.", "plan");
    assert_eq!(bins(&plan), ["claude"]);

    let mut cut = Fake {
        agy: true,
        looks: [None, Some(prw_dev::control::holds::Bar::Paused), None].into(),
        ..world(&[failed("", "conv-1\n"), answered(READY)])
    };
    run(&mut cut, "Do it.", "build");
    assert_eq!(
        (bins(&cut), after(&cut.calls[1], "--conversation")),
        (vec!["agy", "agy"], Some("conv-1"))
    );
    assert_eq!(cut.agy_tasks[1], Texts::cut_off(true));
    let mut net = Fake {
        agy: true,
        ..world(&[failed("getaddrinfo ENOTFOUND x\n", "c2\n"), answered(READY)])
    };
    run(&mut net, "Do it.", "build");
    assert_eq!(
        (bins(&net), net.refusals.len(), net.slept.clone()),
        (vec!["agy", "agy"], 0, vec![60])
    );

    let mut credit = Fake {
        agy: true,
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

    for (label, effort, id) in [("docsweep", "medium", "medium"), ("triage", "max", "high")] {
        let settings: &'static str =
            Box::leak(format!("gemini-3.8-flash {effort} off").into_boxed_str());
        let mut w = Fake {
            agy: true,
            settings,
            order: Some(sessionkit::neon_order()),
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
                .ends_with(&format!("gemini-3.8-flash · {effort}")),
            "{:?}",
            w.said
        );
        assert_eq!(
            file(&w, &format!("{}.source", ANSWER.replace("build", label))),
            format!(
                r#"{{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-3.8-flash","effort":"{id}","out_till":0}}"#
            )
        );
    }
    let mut refused_flash = Fake {
        agy: true,
        cells: vec![(Step::Subscription, "sonnet high off")],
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
    );
    assert_eq!(refused_flash.slept, Vec::<u64>::new());
    let mut refused_triage = Fake {
        agy: true,
        order: Some(sessionkit::neon_order()),
        cells: vec![(Step::Subscription, "opus high off")],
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
    assert_eq!(refused_flash.refusals.len(), 1);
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
        agy: true,
        cells: vec![(Step::Subscription, "opus high off")],
        settings: "gemini-3.8-flash high off",
        ..world(&[answered("READY x\n")])
    };
    run(&mut groom, "Groom.", "groom");
    assert_eq!(
        (bins(&groom), after(&groom.calls[0], "--model")),
        (vec!["claude"], Some("opus"))
    );
}

#[test]
fn two_ends_with_no_result_rest_the_key() {
    let mut once = Fake {
        agy: true,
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
    let mut twice = Fake {
        agy: true,
        misses: 1,
        ..world(&[answered("half\n"), answered(READY)])
    };
    run(&mut twice, "Do the task.", "build");
    assert_eq!(
        twice.refusals,
        [(
            "two sessions in a row ended with no result".to_string(),
            now_s() + 3600
        )]
    );
}

#[test]
fn a_server_error_on_antigravity_retries_once_without_resting_the_source() {
    let err_404 = include_str!("../fixtures/agy-error-404-stderr.txt");
    let err_503 = include_str!("../fixtures/agy-error-503-stderr.txt");

    let mut retried = Fake {
        agy: true,
        ..world(&[failed(err_404, "conv-1\n"), answered(READY)])
    };
    let end = run(&mut retried, "Do the task.", "build");
    assert_eq!(
        (
            end.result.as_str(),
            bins(&retried),
            retried.refusals.len(),
            retried.slept.len(),
        ),
        ("READY abc1234 build", vec!["agy", "agy"], 0, 0)
    );
    assert_eq!(after(&retried.calls[1], "--conversation"), None);
    assert!(
        retried.agy_tasks[1].starts_with(AGY_GOES_ON),
        "{}",
        retried.agy_tasks[1]
    );
    assert!(
        retried.said.iter().any(|line| line
            == "  build session ended with an error of the server (404): it is tried again"),
        "{:?}",
        retried.said
    );
    assert!(
        retried.said.iter().all(|line| !line.contains("refused")),
        "{:?}",
        retried.said
    );

    let mut twice = Fake {
        agy: true,
        ..world(&[
            failed(err_404, "conv-1\n"),
            failed(err_404, "conv-2\n"),
            answered(READY),
        ])
    };
    let end = run(&mut twice, "Do the task.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&twice)),
        ("READY abc1234 build", vec!["agy", "agy", "claude"])
    );
    assert_eq!(
        twice.refusals,
        [(
            "two sessions in a row ended with no result".to_string(),
            now_s() + 3600
        )]
    );

    let mut cleared = Fake {
        agy: true,
        misses_at: [1, 1].into(),
        ..world(&[
            failed(err_404, "conv-1\n"),
            failed(err_404, "conv-2\n"),
            answered(READY),
        ])
    };
    let end = run(&mut cleared, "Do the task.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&cleared), cleared.refusals.len()),
        ("READY abc1234 build", vec!["agy", "agy", "claude"], 0)
    );

    let mut cap_503 = Fake {
        agy: true,
        ..world(&[failed(err_503, "conv-1\n"), answered(READY)])
    };
    let end = run(&mut cap_503, "Do the task.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&cap_503), cap_503.refusals.len()),
        ("READY abc1234 build", vec!["agy", "agy"], 0)
    );
    assert!(
        cap_503.said.iter().any(|line| line
            == "  build session ended with an error of the server (503): it is tried again"),
        "{:?}",
        cap_503.said
    );

    let mut unknown = Fake {
        agy: true,
        ..world(&[
            failed("AGY_ERROR: {\"status\":\"UNKNOWN\"}\n", "conv-1\n"),
            answered(READY),
        ])
    };
    let end = run(&mut unknown, "Do the task.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&unknown), unknown.refusals.len()),
        ("READY abc1234 build", vec!["agy", "agy"], 0)
    );
    assert!(
        unknown
            .said
            .iter()
            .any(|line| line
                == "  build session ended with an error of the server: it is tried again"),
        "{:?}",
        unknown.said
    );

    for (code, err) in [
        (
            401,
            "AGY_ERROR: {\"short_error\":\"Error 401: Unauthorized\",\"error_code\":401}\n",
        ),
        (
            403,
            "AGY_ERROR: {\"short_error\":\"Error 403: Forbidden\",\"error_code\":403}\n",
        ),
    ] {
        let mut refused = Fake {
            agy: true,
            ..world(&[failed(err, "conv-1\n"), answered(READY)])
        };
        let end = run(&mut refused, "Do the task.", "build");
        assert_eq!(
            (end.result.as_str(), bins(&refused), refused.refusals.len()),
            ("READY abc1234 build", vec!["agy", "claude"], 1),
            "code {code}"
        );
    }
}

#[test]
fn a_gemini_cell_on_xhigh_runs_neon_on_xhigh() {
    let xhigh = prw_dev::reader::agy::cached(Some(
        r#"{"at":1,"err":"","models":[{"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high","xhigh"]}]}"#,
    ));
    let mut fable = Fake {
        agy: true,
        settings: "fable high off",
        cells: vec![(GEMINI_SUB, "gemini-4-neon xhigh off")],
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
fn fables_own_limit_stops_the_session_with_no_switch_to_another_model() {
    for (label, answer) in [
        ("plan", "You've reached your Fable limit\n"),
        ("review", "You've reached your Fable limit\n"),
        ("groom", "You've reached your Fable limit\n"),
    ] {
        let mut w = Fake {
            settings: "fable high off",
            ..world(&[answered(answer), answered(READY)])
        };
        let end = run_session(
            &mut w,
            "do it",
            label,
            Opts {
                size: "XL".into(),
                ..Opts::default()
            },
        );
        assert_eq!(w.calls.len(), 1, "{label}");
        assert_eq!(
            (
                after(&w.calls[0], "--model"),
                after(&w.calls[0], "--effort")
            ),
            (Some("fable"), Some("high"))
        );
        assert!(end.limited && end.cut_off(), "{label}: {end:?}");
        assert!(
            w.said.contains(&format!(
                "  {label} session: Fable's limit is reached; it runs again after the reset"
            )),
            "{:?}",
            w.said
        );
        assert!(
            w.said.last().unwrap().contains("fable · high"),
            "{:?}",
            w.said
        );
    }
}

#[test]
fn the_ends_words_are_read() {
    let resets = "You've hit your session limit · resets 3pm (Europe/Athens)";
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
        ("usage limit\n1\n2\n3\n4\n5\n", "", [false; 5]),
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
        ),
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
    for said in [
        "API Error: Connection refused — a firewall or proxy may be blocking it (ECONNREFUSED)",
        "ECONNREFUSED",
        "API Error: 503",
        "API Error: 529",
    ] {
        assert!(Ends::offline(said, ""), "{said}");
    }
    assert!(!Ends::offline("connection refused\n1\n2\n3\n", ""));
    for (answer, err, expected) in table {
        assert_eq!(
            [
                Ends::limited(answer, err),
                Ends::fable_limited(answer, err),
                Ends::offline(answer, err),
                Ends::claude_refused(answer, err),
                Ends::credit_gone(answer, err)
            ],
            expected,
            "{answer:?} {err:?}"
        );
    }
    for said in ["Your organization has disabled Claude subscription access for Claude Code · Use an Anthropic API key instead", "Please run /login", "OAuth token has expired", "ENOTFOUND", "ETIMEDOUT"] {
        assert!(Ends::claude_refused(said, "") != Ends::offline(said, ""), "{said}");
    }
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
    assert!(Ends::background_stopped(BG_STOPPED) && Ends::background_stopped(BG_TERMINATED));
    assert!(
        !Ends::background_stopped(&format!("{BG_STOPPED}1\n2\n3\n"))
            && !Ends::background_stopped("Background tasks: 1 running\n")
    );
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
        Session::result_of("notes\nFOLD S a b · title\n"),
        "FOLD S a b · title"
    );
    assert_eq!(Session::result_of("notes\n`ALONE`\n"), "ALONE");
    assert_eq!(
        Session::result_of("notes\n`READY abc1234 build`\n"),
        "READY abc1234 build"
    );
    assert_eq!(
        Session::result_of("**PARKED the look is not settled**"),
        "PARKED the look is not settled"
    );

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
    let now = at("2026-10-08T17:26:00Z");
    let table = [
        (
            limit,
            now,
            wait(25 * 60, "again at 20:51 (the limit resets 20:50)"),
        ),
        (
            "You've hit your limit · resets 12:30am (Europe/Athens)",
            at("2026-10-08T20:40:00Z"),
            wait(51 * 60, "again at 00:31 (the limit resets 00:30)"),
        ),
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
        ("", now, LimitWait::none()),
        ("API Error: Rate limit", now, LimitWait::none()),
        (
            "You've hit your weekly limit · resets Oct 9",
            now,
            LimitWait::none(),
        ),
        ("Claude usage limit reached", now, LimitWait::none()),
        (
            "You've hit your limit · resets 8:20pm (Europe/Athens)",
            now,
            LimitWait::none(),
        ),
        (
            "You've hit your limit · resets 2am (Europe/Athens)",
            now,
            LimitWait::none(),
        ),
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
        (
            "Claude usage limit reached. Your limit will reset at 9pm (Europe/Athens).",
            now,
            wait(35 * 60, "again at 21:01 (the limit resets 21:00)"),
        ),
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
    );
    assert_eq!(
        LimitWait::after("You've hit your limit · resets 1:26am (Europe/Athens)", now).seconds,
        5 * 3600 + 60
    );
    assert_eq!(
        (LimitWait::none().seconds, LimitWait::none().again.as_str()),
        (1800, "again in 30 min")
    );
    assert_eq!(
        LimitWait::after(
            "Claude AI usage limit reached|1759845600",
            at("2025-10-07T13:00:00Z")
        )
        .seconds,
        3660
    );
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
    let real = include_str!("../fixtures/agy-refused-stderr.txt");
    let table = [
        (
            "Individual quota reached. Resets in 2h49m28s.",
            after(2 * 3600 + 49 * 60 + 28),
        ),
        ("quota reached, retry in 2h 30m", after(2 * 3600 + 30 * 60)),
        ("try again after 3h58m", after(3 * 3600 + 58 * 60)),
        ("AGY_ERROR: {\"status\":\"UNKNOWN\"}", after(3600)),
        ("retry in 500ms", after(3600)),
    ];
    for (line, until) in table {
        assert_eq!(Agy::refusal_until(line, now), until, "{line}");
    }
    assert_eq!(
        Agy::refusal_until(&Agy::refusal_line(real), now),
        after(2 * 3600 + 49 * 60 + 28)
    );
    let clock =
        Timestamp::from_second(Agy::refusal_until("quota reached, resets 21:40", now)).unwrap();
    assert_eq!(
        clock
            .to_zoned(jiff::tz::TimeZone::system())
            .strftime("%H:%M")
            .to_string(),
        "21:40"
    );
    assert!(clock > now && clock.as_second() - now.as_second() <= 24 * 3600);

    assert!(Agy::refused(real) && Agy::refusal_line(real).starts_with("AGY_ERROR:"));
    assert!(Agy::refused("Please sign in to Antigravity first\n"));
    for refused_err in [
        "AGY_ERROR: {\"short_error\":\"Error 401: Unauthorized\",\"error_code\":401}\n",
        "AGY_ERROR: {\"short_error\":\"Error 403: Forbidden\",\"error_code\":403}\n",
        "AGY_ERROR: {\"short_error\":\"Error 401: Unauthorized\"}\n",
        "AGY_ERROR: {\"short_error\":\"FORBIDDEN (code 403): denied\"}\n",
    ] {
        assert!(Agy::refused(refused_err), "{refused_err}");
    }
    let err_404 = include_str!("../fixtures/agy-error-404-stderr.txt");
    let err_503 = include_str!("../fixtures/agy-error-503-stderr.txt");
    for none in [
        "getaddrinfo ENOTFOUND api.example.com\n",
        "You've hit your usage limit · resets 9pm\n",
        "READY abc1234 build\n",
        "redesigning the cache\nauthentication cached\nblog in progress\n",
        "AGY_ERROR: {\"x\":1}\na\nb\nc\nd\ne\n",
        "some noise\nAGY_ERROR: {\"status\":\"UNAVAILABLE\"}\n",
        err_404,
        err_503,
        "AGY_ERROR: {\"short_error\":\"NOT_FOUND (code 404)\",\"error_code\":404,\"error_id\":\"42900403-429-403\"}\n",
        "AGY_ERROR: {\"status\":\"UNKNOWN\"}\n",
    ] {
        assert!(!Agy::refused(none), "{none}");
    }

    let cap_err = include_str!("../fixtures/agy-refused-billing-stderr.txt");
    let rate_err = include_str!("../fixtures/agy-refused-rate-stderr.txt");
    let why = [
        (cap_err, "billing"),
        (rate_err, "rate limit"),
        (real, "rate limit"),
        ("AGY_ERROR: {\"status\":\"UNAVAILABLE\"}", ""),
    ];
    for (idx, (err, said)) in why.into_iter().enumerate() {
        assert_eq!(
            Agy::refusal_why(&Agy::refusal_line(err)),
            said,
            "case {idx}"
        );
    }
    for (idx, err) in [cap_err, rate_err].into_iter().enumerate() {
        assert_eq!(
            Agy::refusal_until(&Agy::refusal_line(err), now),
            after(3600),
            "case {idx}"
        );
    }

    let s = |model: &str, effort: &str| Settings {
        model: model.into(),
        effort: effort.into(),
        flows: String::new(),
    };
    let listed = AgyCatalog::fallback("a test");
    let ends = |model: &str, effort: &str, step: &str| {
        Agy::args("", step, &s(model, effort), &listed, &GEMINI_API, "")[11..].join(" ")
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
fn a_fable_review_on_an_antigravity_runner_starts_on_claude() {
    let mut w = Fake {
        agy: true,
        settings: "fable high off",
        ..world(&[answered("READY 0 finds\n")])
    };
    run_session(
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
    run_session(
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
        r#"{"source":"claude","step":"subscription","model":"fable","effort":"high","out_till":0,"review":{"model":"fable","effort":"high"}}"#
    );
    assert!(l.asked.contains(&("review".to_string(), "L".to_string())));
    let mut s = Fake {
        settings: "fable high off",
        ..world(&[answered(READY)])
    };
    run_session(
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
        r#"{"source":"claude","step":"subscription","model":"fable","effort":"high","out_till":0}"#
    );
    assert!(s.asked.iter().all(|(stage, _)| stage != "review"));
}

#[test]
fn an_order_session_runs_api_then_agy_then_the_subscription() {
    let mut rests = Fake {
        pick: Some(Source::Order),
        agy: true,
        ..world(&[answered(READY)])
    };
    run(&mut rests, "Do it.", "build");
    assert_eq!(bins(&rests), ["agy"]);
    let gone = Run {
        answer: "Credit balance is too low\n",
        sid: "sid-1\n",
        ..Run::default()
    };
    let mut w = Fake {
        pick: Some(Source::Order),
        api_ready: true,
        agy: true,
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
    assert!(w.agy_tasks[0].starts_with(AGY_GOES_ON));
    assert_eq!(
        w.said
            .iter()
            .filter(|line| *line == "credit flag off")
            .count(),
        1
    );
    assert!(
        w.said.iter().any(|line| line.ends_with(
            "the API credit ran out: it goes on at once on Antigravity Gemini subscription"
        )),
        "{:?}",
        w.said
    );
    assert_eq!(w.slept, Vec::<u64>::new());
}

#[test]
fn the_credit_running_out_names_the_step_that_runs_not_a_resting_key() {
    let gone = Run {
        answer: "Credit balance is too low\n",
        sid: "sid-1\n",
        ..Run::default()
    };
    let mut w = Fake {
        pick: Some(Source::Order),
        api_ready: true,
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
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
fn with_no_room_in_the_claude_week_a_session_waits_for_neon_and_never_takes_the_subscription() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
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

fn no_room_for_neon() -> Fake {
    Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room: true,
        refill: 3,
        ..world(&[answered(READY)])
    }
}

#[test]
fn a_caller_that_looks_once_ends_at_once_when_no_source_has_room() {
    let mut w = no_room_for_neon();
    let mut over = Opts::second_look();
    let end = run_session(
        &mut w,
        "Do it.",
        "queue-add",
        Opts {
            over: Some(&mut over),
            ..Opts::default()
        },
    );
    assert!(end.stopped, "{}", end.result);
    assert_eq!(w.slept, Vec::<u64>::new(), "nothing sleeps for room");
    assert_eq!(w.room_waits, [], "no wait for room is said");
    assert_eq!(w.calls.len(), 0);
    assert_eq!(
        w.said,
        ["  queue-add session: not started: no model source has room"],
        "it says why it did not start, and nothing waited or ended"
    );
}

#[test]
fn an_item_that_ends_while_its_session_waits_for_room_stops_it_at_the_next_look_two_asks_a_round() {
    let mut w = no_room_for_neon();
    let mut asks = 0;
    let mut over = || {
        asks += 1;
        asks > 2
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "queue-add",
        Opts {
            over: Some(&mut over),
            ..Opts::default()
        },
    );
    assert!(end.stopped, "{}", end.result);
    assert_eq!(
        w.slept,
        [60],
        "a round asks twice (before it runs, before it waits), both false: one wait"
    );
    assert_eq!(w.room_waits.len(), 1, "the wait is said once");
    assert_eq!(w.calls.len(), 0);
    assert_eq!(
        w.said.last().map(String::as_str),
        Some("  queue-add session: not started, its item ended while it waited")
    );
}

#[test]
fn an_urgent_items_session_takes_the_subscription_past_the_gate_with_no_room() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room: true,
        refill: 3,
        item: ItemFlags { urgent: true },
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["claude"])
    );
    assert!(w.slept.is_empty() && w.room_waits.is_empty());
}

const CLAUDE_SUB: Step = Step::Agy(Pool::Claude, Way::Subscription);

fn pool_order() -> Vec<Step> {
    vec![CLAUDE_SUB, GEMINI_SUB, Step::Subscription]
}

#[test]
fn a_pool_over_its_line_is_skipped_for_the_next_pool() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(pool_order()),
        agy: true,
        no_room: true,
        held_pools: vec![CLAUDE_SUB],
        on_gate: prw_dev::session::chain::OnGate::Fallback,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy"])
    );
    assert_eq!(after(&w.calls[0], "--model"), Some("gemini-4-neon"));
    assert!(w.slept.is_empty() && w.room_waits.is_empty());
}

#[test]
fn gate_paused_source_waits_when_fallback_off() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(pool_order()),
        agy: true,
        no_room_looks: 2,
        held_pools: vec![CLAUDE_SUB],
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy"])
    );
    assert_eq!(after(&w.calls[0], "--model"), Some("claude-opus-5-5"));
    assert_eq!(w.slept.len(), 2);

    let mut unavail = Fake {
        pick: Some(Source::Order),
        order: Some(pool_order()),
        agy: true,
        on: VecDeque::from([Masters::ALL.with(CLAUDE_SUB, false)]),
        ..world(&[answered(READY)])
    };
    let end = run(&mut unavail, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&unavail)),
        ("READY abc1234 build", vec!["agy"])
    );
    assert_eq!(after(&unavail.calls[0], "--model"), Some("gemini-4-neon"));
    assert!(unavail.slept.is_empty() && unavail.room_waits.is_empty());
}

#[test]
fn every_pool_held_waits_and_takes_no_api_step() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![CLAUDE_SUB, GEMINI_SUB, Step::Subscription, Step::Api]),
        agy: true,
        api_ready: true,
        no_room_looks: 2,
        held_pools: vec![CLAUDE_SUB, GEMINI_SUB],
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy"])
    );
    assert_eq!(after(&w.calls[0], "--model"), Some("claude-opus-5-5"));
    assert_eq!(w.slept.len(), 2, "it looked again until a pool had room");
    assert_eq!(w.room_waits.len(), 1, "said once");
}

#[test]
fn a_full_claude_week_with_every_pool_held_takes_no_api_step() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription, CLAUDE_SUB, GEMINI_SUB, Step::Api]),
        agy: true,
        api_ready: true,
        week_full_looks: 99,
        no_room_looks: 2,
        held_pools: vec![CLAUDE_SUB, GEMINI_SUB],
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy"])
    );
    assert_eq!(w.slept.len(), 2, "it looked again until a pool had room");
}

#[test]
fn an_urgent_item_passes_the_pool_line() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(pool_order()),
        agy: true,
        no_room: true,
        held_pools: vec![CLAUDE_SUB],
        item: ItemFlags { urgent: true },
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy"])
    );
    assert_eq!(after(&w.calls[0], "--model"), Some("claude-opus-5-5"));
    assert!(w.slept.is_empty() && w.room_waits.is_empty());
}

#[test]
fn a_full_claude_week_does_not_hold_the_pools_after_it() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription, GEMINI_SUB]),
        agy: true,
        week_full_looks: 99,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy"])
    );
    assert!(w.slept.is_empty() && w.room_waits.is_empty());
}

#[test]
fn neon_refusing_midway_with_no_room_waits_and_goes_on_on_neon() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: true,
        no_room: true,
        refill: 2,
        ..world(&[failed(QUOTA, ""), answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy", "agy"])
    );
    assert_eq!(w.refusals.len(), 1);
    assert_eq!(w.room_waits.len(), 1);
    assert!(
        w.said
            .iter()
            .all(|line| !line.contains("as a Claude Code session")),
        "{:?}",
        w.said
    );
    assert!(
        w.agy_tasks[1].starts_with(AGY_GOES_ON),
        "it goes on with the task again"
    );
}

#[test]
fn a_session_that_stops_partway_goes_on_where_the_walk_from_the_top_finds_a_source() {
    let opens = Run {
        err: QUOTA,
        opens_api: true,
        ..Run::default()
    };
    let mut api = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Api, GEMINI_SUB, Step::Subscription]),
        agy: true,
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
fn with_room_in_the_claude_week_a_resting_neon_goes_to_the_subscription() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room: false,
        ..world(&[answered(READY)])
    };
    run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["claude"]);
    assert!(w.slept.is_empty() && w.room_waits.is_empty());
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
fn an_unlisted_cell_model_logs_a_skip_line_with_no_excluded_word_and_falls_through() {
    let list = r#"{"at":1,"err":"","models":[{"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high"]}]}"#;
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![GEMINI_SUB, Step::Subscription]),
        cells: vec![
            (GEMINI_SUB, "gemini-9-gone high off"),
            (Step::Subscription, "sonnet medium off"),
        ],
        catalog: Some(prw_dev::reader::agy::cached(Some(list))),
        agy: true,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["claude"])
    );
    assert!(
        w.said.iter().any(|line| {
            line.contains("build session")
                && line.contains("Antigravity Gemini subscription")
                && line.contains("gemini-9-gone")
                && line.contains("not in agy's model list")
        }),
        "{:?}",
        w.said
    );
    assert!(
        w.said.iter().all(|line| !line.contains("excluded")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_job_fix_retry_and_queue_add_each_run_the_active_sources_cell() {
    let mut groom = Fake {
        pick: Some(Source::Order),
        order: Some(vec![GEMINI_SUB, Step::Subscription]),
        cells: vec![(GEMINI_SUB, "gemini-4-neon high off")],
        agy: true,
        ..world(&[answered("READY groom\n")])
    };
    run(&mut groom, "Groom.", "groom");
    assert_eq!(bins(&groom), ["agy"]);
    assert_eq!(after(&groom.calls[0], "--model"), Some("gemini-4-neon"));
    assert_eq!(after(&groom.calls[0], "--effort"), Some("high"));

    let mut fix = Fake {
        pick: Some(Source::Order),
        order: Some(vec![GEMINI_SUB, Step::Subscription]),
        cells: vec![(GEMINI_SUB, "gemini-4-neon medium off")],
        agy: true,
        ..world(&[answered("READY abc1234 fix\n")])
    };
    run(&mut fix, "Fix it.", "fix");
    assert_eq!(bins(&fix), ["agy"]);
    assert_eq!(after(&fix.calls[0], "--model"), Some("gemini-4-neon"));
    assert_eq!(after(&fix.calls[0], "--effort"), Some("medium"));
    assert_ne!(after(&fix.calls[0], "--model"), Some("gemini-4-hydrogen"));

    let mut retry = Fake {
        pick: Some(Source::Order),
        order: Some(vec![GEMINI_SUB, Step::Subscription]),
        cells: vec![(GEMINI_SUB, "gemini-4-neon low off")],
        agy: true,
        ..world(&[answered("READY abc1234 retry\n")])
    };
    run_session(
        &mut retry,
        "Retry it.",
        "build",
        Opts {
            retry: true,
            ..Opts::default()
        },
    );
    assert_eq!(bins(&retry), ["agy"]);
    assert_eq!(after(&retry.calls[0], "--model"), Some("gemini-4-neon"));
    assert_eq!(after(&retry.calls[0], "--effort"), Some("low"));

    let mut propose = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription]),
        settings: "sonnet low off",
        cells: vec![(Step::Subscription, "haiku low off")],
        ..world(&[answered("READY propose\n")])
    };
    run(&mut propose, "Propose.", "queue-add");
    assert_eq!(bins(&propose), ["claude"]);
    assert_eq!(after(&propose.calls[0], "--model"), Some("haiku"));
    assert_eq!(after(&propose.calls[0], "--effort"), Some("low"));
}

#[test]
fn a_claude_subscription_step_starts_agy_on_the_claude_model_of_the_row_with_no_settings() {
    let claude_sub = Step::Agy(Pool::Claude, Way::Subscription);
    let run_on = |settings: &'static str, catalog: Option<AgyCatalog>| {
        let mut w = Fake {
            pick: Some(Source::Order),
            order: Some(vec![claude_sub, Step::Subscription]),
            settings,
            catalog,
            agy: true,
            no_room: true,
            ..world(&[answered(READY)])
        };
        let end = run(&mut w, "Do it.", "build");
        (end.result, w)
    };
    let (result, w) = run_on("opus medium off", None);
    assert_eq!(
        (result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy"])
    );
    assert_eq!(after(&w.calls[0], "--model"), Some("claude-opus-5-5"));
    assert_eq!(after(&w.calls[0], "--effort"), Some("medium"));
    assert_eq!(after(&w.calls[0], "--settings"), None);
    let (_, fable) = run_on("fable high off", None);
    assert_eq!(bins(&fable), ["claude"], "agy lists no Fable");
    let gemini_only = r#"{"at":1,"err":"","models":[{"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":[]}]}"#;
    let (_, none) = run_on(
        "opus medium off",
        Some(prw_dev::reader::agy::cached(Some(gemini_only))),
    );
    assert_eq!(bins(&none), ["claude"], "agy lists no Claude model");
    assert!(
        none.said.iter().any(|line| {
            line.contains("build session")
                && line.contains("Antigravity Claude subscription")
                && line.contains("opus")
        }),
        "{:?}",
        none.said
    );
}

#[test]
fn each_antigravity_step_runs_the_cell_of_its_own_source_at_its_own_effort() {
    let claude_sub = Step::Agy(Pool::Claude, Way::Subscription);
    let cells = vec![
        (claude_sub, "opus high off"),
        (GEMINI_SUB, "gemini-4-neon low off"),
        (Step::Subscription, "sonnet medium off"),
    ];
    let mut claude = Fake {
        pick: Some(Source::Order),
        order: Some(vec![claude_sub, GEMINI_SUB, Step::Subscription]),
        settings: "sonnet medium off",
        cells: cells.clone(),
        agy: true,
        ..world(&[answered(READY)])
    };
    run(&mut claude, "Do it.", "build");
    assert_eq!(after(&claude.calls[0], "--model"), Some("claude-opus-5-5"));
    assert_eq!(after(&claude.calls[0], "--effort"), Some("high"));
    let mut gemini = Fake {
        pick: Some(Source::Order),
        order: Some(vec![GEMINI_SUB, claude_sub, Step::Subscription]),
        settings: "sonnet medium off",
        cells,
        agy: true,
        ..world(&[answered(READY)])
    };
    run(&mut gemini, "Do it.", "build");
    assert_eq!(after(&gemini.calls[0], "--model"), Some("gemini-4-neon"));
    assert_eq!(after(&gemini.calls[0], "--effort"), Some("low"));
}

#[test]
fn a_refusal_rests_its_own_source_and_the_next_ready_source_runs() {
    let mut refused = Fake {
        pick: Some(Source::Order),
        order: Some(vec![
            Step::Agy(Pool::Claude, Way::Subscription),
            GEMINI_SUB,
            Step::Subscription,
        ]),
        agy: true,
        ..world(&[failed(QUOTA, ""), answered(READY)])
    };
    run(&mut refused, "Do it.", "build");
    assert_eq!(bins(&refused), ["agy", "agy"]);
    assert_eq!(after(&refused.calls[0], "--model"), Some("claude-opus-5-5"));
    assert!(after(&refused.calls[1], "--model").is_some_and(|m| m.starts_with("gemini")));
    assert_eq!(refused.refusals.len(), 1);
    assert_eq!(
        refused.rested,
        [Step::Agy(Pool::Claude, Way::Subscription)],
        "only the Claude subscription source rests"
    );

    let mut other = Fake {
        pick: Some(Source::Order),
        order: Some(vec![
            GEMINI_SUB,
            Step::Agy(Pool::Claude, Way::Subscription),
            Step::Subscription,
        ]),
        agy: true,
        ..world(&[failed(QUOTA, ""), answered(READY)])
    };
    run(&mut other, "Do it.", "build");
    assert_eq!(bins(&other), ["agy", "agy"]);
    assert!(after(&other.calls[0], "--model").is_some_and(|m| m.starts_with("gemini")));
    assert_eq!(after(&other.calls[1], "--model"), Some("claude-opus-5-5"));
    assert_eq!(
        other.rested,
        [GEMINI_SUB],
        "a Gemini subscription refusal does not rest the Claude one"
    );
}

#[test]
fn a_gemini_cell_and_the_listed_agy_efforts_reach_agy() {
    let mut sonnet = Fake {
        agy: true,
        settings: "sonnet high off",
        cells: vec![(GEMINI_SUB, "gemini-4-neon low off")],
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
        r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"low","out_till":0}"#
    );
    assert!(
        sonnet.said.last().unwrap().ends_with("gemini-4-neon · low"),
        "{:?}",
        sonnet.said
    );

    let mut opus = Fake {
        agy: true,
        settings: "opus xhigh off",
        cells: vec![(GEMINI_SUB, "gemini-4-neon high off")],
        ..world(&[Run {
            answer: READY,
            tokens: 4,
            ..Run::default()
        }])
    };
    run(&mut opus, "Do it.", "build");
    assert_eq!(agy_ran(&opus.calls[0]), "gemini-4-neon high");
    assert!(
        opus.said.last().unwrap().ends_with("gemini-4-neon · high"),
        "{:?}",
        opus.said
    );

    let mut unmapped = Fake {
        agy: true,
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
            .ends_with("gemini-4-neon · low"),
        "{:?}",
        unmapped.said
    );

    let with_xhigh = prw_dev::reader::agy::cached(Some(
        r#"{"at":1,"err":"","models":[{"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high","xhigh"]}]}"#,
    ));
    let mut listed = Fake {
        agy: true,
        settings: "fable high off",
        cells: vec![(GEMINI_SUB, "gemini-4-neon xhigh off")],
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
        r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"xhigh","out_till":0}"#
    );
    assert!(
        listed
            .said
            .last()
            .unwrap()
            .ends_with("gemini-4-neon · xhigh"),
        "{:?}",
        listed.said
    );

    let without_xhigh = prw_dev::reader::agy::cached(Some(
        r#"{"at":1,"err":"","models":[{"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high"]}]}"#,
    ));
    let mut capped = Fake {
        agy: true,
        settings: "fable high off",
        cells: vec![(GEMINI_SUB, "gemini-4-neon xhigh off")],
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
        r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"high","out_till":0}"#
    );
}

#[test]
fn a_gemini_base_never_falls_to_fable() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: true,
        cells: vec![(Step::Subscription, "opus high off")],
        settings: "gemini-4-neon xhigh off",
        ..world(&[failed(QUOTA, ""), answered("READY triage\n")])
    };
    let end = run(&mut w, "Triage.", "triage");
    assert_eq!(end.result, "READY triage");
    assert_eq!(bins(&w), ["agy", "claude"]);
    assert_eq!(after(&w.calls[1], "--model"), Some("opus"));
}

fn neon_sub_api() -> Vec<Step> {
    vec![
        GEMINI_SUB,
        Step::Agy(Pool::Claude, Way::Subscription),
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
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room: false,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["claude"]),
        "Neon rests, the subscription comes before the credit"
    );
    assert!(w.slept.is_empty() && w.room_waits.is_empty());
}

#[test]
fn with_no_room_and_a_full_week_the_session_goes_on_to_the_api_credit() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        api_ready: true,
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room: true,
        week_full_looks: 99,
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
            .any(|line| line == "  the Claude week is full: the session goes on to the API credit"),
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
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room_looks: 2,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["claude"])
    );
    assert_eq!(
        (w.slept.len(), w.room_waits.len()),
        (2, 1),
        "it waited until the gate had room, and said so once"
    );
}

#[test]
fn a_gate_wait_with_the_week_not_full_waits_and_never_takes_the_api_credit() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        api_ready: true,
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room_looks: 2,
        ..world(&[answered(READY)])
    };
    run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["claude"]);
    assert_eq!(w.slept.len(), 2);
    assert_eq!(w.full_waits, [false]);
    assert!(
        w.said
            .iter()
            .all(|line| !line.contains("goes on to the API credit")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_gate_wait_with_a_pool_that_becomes_ready_starts_on_the_pool() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        api_ready: true,
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room: true,
        refill: 2,
        ..world(&[answered(READY)])
    };
    run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["agy"]);
}

#[test]
fn the_old_order_with_the_subscription_last_tries_the_credit_first_and_ends_on_the_subscription() {
    let old = vec![GEMINI_SUB, Step::Api, Step::Subscription];
    let mut credit = Fake {
        pick: Some(Source::Order),
        order: Some(old.clone()),
        api_ready: true,
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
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
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room: false,
        ..world(&[answered(READY)])
    };
    run(&mut sub, "Do it.", "build");
    assert_eq!(bins(&sub), ["claude"]);
}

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

#[test]
fn a_full_claude_week_goes_to_the_api_credit_though_the_gate_has_room() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        api_ready: true,
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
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

#[test]
fn the_claude_weeks_limit_on_the_subscription_goes_on_at_once_on_the_api_credit() {
    let limit = failed(
        "You've hit your weekly limit · resets 7am (Europe/Athens) · out of usage credits",
        "",
    );
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        api_ready: true,
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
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
fn a_full_week_with_the_credit_spent_waits_and_starts_on_the_subscription_after_the_reset() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription, Step::Api]),
        api_ready: false,
        week_full_looks: 2,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["claude"])
    );
    assert_eq!((w.slept.len(), w.full_waits.as_slice()), (2, &[true][..]));
    assert!(
        w.said.iter().all(|l| !l.contains("no step ready to run")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_full_week_with_the_credit_running_out_waits_and_never_ends_with_no_step_left() {
    let gone = Run {
        answer: "Credit balance is too low\n",
        sid: "sid-1\n",
        ..Run::default()
    };
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription, Step::Api]),
        api_ready: true,
        week_full_looks: 2,
        ..world(&[gone, answered(READY)])
    };
    run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["api", "claude"]);
    assert!(
        w.said.iter().all(|l| !l.contains("no step left to run")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_parked_item_ends_without_resume_or_fallback() {
    let mut w = Fake {
        looks: [
            None,
            Some(prw_dev::control::holds::Bar::Paused),
            Some(prw_dev::control::holds::Bar::Paused),
        ]
        .into(),
        item_parked: |item, _, slept| item == "My item." && slept > 0,
        ..world(&[failed("", "s9"), answered(READY)])
    };
    let end = run_session(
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
        agy: true,
        item_parked: |item, calls, _| item == "My item." && calls >= 1,
        ..world(&[failed("", "conv-1\n"), answered(READY)])
    };
    let end = run_session(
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
fn with_no_gemini_key_the_api_step_is_dropped_with_a_line_and_the_subscription_step_stays() {
    let mut w = Fake {
        agy: true,
        pick: Some(Source::Order),
        order: Some(vec![GEMINI_API, GEMINI_SUB, Step::Subscription]),
        keys: [false].into(),
        ..world(&[answered("READY x\n")])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["agy"], "the sign-in step runs, with no key");
    assert_eq!(end.result, "READY x");
    assert_eq!(after(&w.calls[0], "--settings"), None);
    let line =
        "  build session: Antigravity Gemini API has no key in the keychain, so it is skipped";
    assert_eq!(
        w.said.iter().filter(|said| said.as_str() == line).count(),
        1,
        "{:?}",
        w.said
    );
}

#[test]
fn the_claude_api_step_is_always_dropped_with_the_no_key_line() {
    let claude_api = Step::Agy(Pool::Claude, Way::Api);
    let mut w = Fake {
        agy: true,
        pick: Some(Source::Order),
        order: Some(vec![claude_api, Step::Subscription]),
        ..world(&[answered("READY x\n")])
    };
    run(&mut w, "Do it.", "build");
    assert_eq!(bins(&w), ["claude"], "agy never started");
    assert!(
        w.said.iter().any(|line| line.contains(
            "build session: Antigravity Claude API has no key in the keychain, so it is skipped"
        )),
        "{:?}",
        w.said
    );
}

#[test]
fn a_gemini_api_session_runs_agy_with_the_key_settings_and_the_sign_in_one_without() {
    let on = |order: Vec<Step>| {
        let mut w = Fake {
            agy: true,
            pick: Some(Source::Order),
            order: Some(order),
            ..world(&[answered("READY x\n")])
        };
        run(&mut w, "Do it.", "build");
        w
    };
    let key = on(vec![GEMINI_API, Step::Subscription]);
    assert_eq!(bins(&key), ["agy-key"]);
    assert!(after(&key.calls[0], "--settings").is_some());
    let sign_in = on(vec![GEMINI_SUB, Step::Subscription]);
    assert_eq!(bins(&sign_in), ["agy"]);
    assert_eq!(after(&sign_in.calls[0], "--settings"), None);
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
            agy: true,
            hold: HoldFlags {
                resting: true,
                ..HoldFlags::default()
            },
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

#[test]
fn a_session_with_no_source_wait_ends_at_once_where_it_would_wait() {
    for (week_full_looks, api_ready) in [(2, true), (0, false)] {
        let mut w = Fake {
            pick: Some(Source::Order),
            order: Some(sessionkit::neon_order()),
            agy: true,
            hold: HoldFlags {
                resting: true,
                ..HoldFlags::default()
            },
            week_full_looks,
            api_ready,
            no_room: true,
            refill: 2,
            ..world(&[answered(READY)])
        };
        let end = run_session(
            &mut w,
            "Do it.",
            "docsweep",
            Opts {
                no_source_wait: true,
                ..Opts::default()
            },
        );
        assert!(
            end.waits(),
            "week_full_looks={week_full_looks} api_ready={api_ready}: {}",
            end.result
        );
        assert!(
            w.calls.is_empty() && w.slept.is_empty() && w.room_waits.is_empty(),
            "week_full_looks={week_full_looks} calls={} slept={:?} waits={:?}",
            w.calls.len(),
            w.slept,
            w.room_waits
        );
    }
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        api_ready: false,
        no_room: true,
        refill: 2,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "docsweep");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(w.slept.len(), 2);
}

#[test]
fn an_answer_with_a_result_line_is_not_cut_off_by_its_words() {
    let mut w = world(&[answered(
        "Plan: a review the network cut off\nREADY /a/plan.md\n",
    )]);
    assert!(!run(&mut w, "x", "build").offline);
    let mut w = world(&[answered("API Error: Can't reach the API server\n")]);
    assert!(run(&mut w, "x", "build").offline);
    let mut w = world(&[answered(
        "usage limit\nreached your Fable limit\ncredit balance is too low\nREADY abc1234 build\n",
    )]);
    let end = run(&mut w, "x", "build");
    assert_eq!(
        (end.limited, end.cutoff.fable_limit, end.cutoff.credit),
        (false, false, false)
    );
}

#[test]
fn a_session_that_waited_for_room_says_one_resume_line_and_the_watchdog_reads_both() {
    let said = |w: &Fake, pred: fn(&str) -> bool| w.said.iter().filter(|l| pred(l)).count();
    let mut waited = Fake {
        week_full_looks: 2,
        ..world(&[answered("READY groom\n")])
    };
    run(&mut waited, "Groom.", "groom");
    assert_eq!(
        said(&waited, |l| l.contains(
            "the Claude week is at 100 %: it waits for the reset"
        )),
        1,
        "{:?}",
        waited.said
    );
    assert_eq!(
        said(&waited, |l| l.contains(prw_dev::session::ROOM_AGAIN)),
        1,
        "{:?}",
        waited.said
    );
    let mut free = world(&[answered(READY)]);
    run(&mut free, "Do it.", "build");
    assert_eq!(
        said(&free, |l| l.contains(prw_dev::session::ROOM_AGAIN)),
        0,
        "{:?}",
        free.said
    );
}

#[test]
fn agy_stage_passes_add_dir_and_drops_its_guard_folder() {
    let mut w = Fake {
        agy: true,
        order: Some(sessionkit::neon_order()),
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(w.guard_dirs.len(), 1);
    let dir = &w.guard_dirs[0];
    assert_eq!(after(&w.calls[0], "--add-dir"), Some(dir.as_str()));
    assert_eq!(w.guard_dropped, std::slice::from_ref(dir));
    let hooks_json = Texts::agy_guard_hooks("/x/dev", "/x/stage");
    let parsed: Value = serde_json::from_str(&hooks_json).unwrap();
    assert_eq!(parsed["prw"]["PreToolUse"][0]["matcher"], "*");
    assert_eq!(
        parsed["prw"]["PreToolUse"][0]["hooks"][0]["type"],
        "command"
    );
    assert_eq!(
        parsed["prw"]["PreToolUse"][0]["hooks"][0]["command"],
        "'/x/dev/board-window/target/release/prw-dev' run screenguard"
    );
    assert_eq!(parsed["prw"]["PreInvocation"][0]["type"], "command");
    assert_eq!(
        parsed["prw"]["PreInvocation"][0]["command"],
        "'/x/dev/board-window/target/release/prw-dev' run stage-task '/x/stage'"
    );
}

#[test]
fn agy_resumed_turn_reuses_first_turn_guard_folder() {
    let mut w = Fake {
        agy: true,
        order: Some(sessionkit::neon_order()),
        ..world(&[
            Run {
                sid: "conv-1",
                ..answered(READY)
            },
            Run {
                sid: "conv-1",
                ..answered(READY)
            },
        ])
    };
    let first = run(&mut w, "Do it.", "build");
    let resume = first.resume.as_deref().cloned().expect("first resume");
    let second = run_session(
        &mut w,
        "Fix review.",
        "build",
        Opts {
            resume: Some(resume),
            ..Opts::default()
        },
    );
    assert_eq!(second.result, "READY abc1234 build");
    assert_eq!(w.guard_dirs.len(), 2);
    assert_eq!(w.guard_dirs[1], w.guard_dirs[0]);
    assert_eq!(
        after(&w.calls[1], "--add-dir"),
        Some(w.guard_dirs[0].as_str())
    );
}

#[test]
fn claude_stage_args_match_trait() {
    let settings = Settings {
        model: "opus".into(),
        effort: "high".into(),
        flows: String::new(),
    };
    let got = Session::claude_args(
        "Plan it.",
        "sid-1",
        &settings,
        GUARD,
        "pr-watch-tools",
        MCP,
        "testfix",
    );
    let expected = [
        "-p",
        "Plan it.",
        "--resume",
        "sid-1",
        "--name",
        "pr-watch-tools",
        "--model",
        "opus",
        "--permission-mode",
        "auto",
        "--effort",
        "high",
        "--output-format",
        "stream-json",
        "--verbose",
        "--disallowedTools",
        NO_WAKEUPS,
        "--settings",
        GUARD,
        "--strict-mcp-config",
        "--mcp-config",
        MCP,
    ];
    assert_eq!(got, words(&expected));
    let from_trait = prw_core::cli::Cli::Claude.provider().command(
        &prw_core::cli::runcommand::RunCommand::Headless(&prw_core::cli::headless::Headless {
            prompt: "Plan it.".into(),
            conversation: "sid-1".into(),
            name: "pr-watch-tools".into(),
            model: "opus".into(),
            effort: "high".into(),
            include_effort: true,
            settings: GUARD.into(),
            add_dir: String::new(),
            disallowed_tools: NO_WAKEUPS.into(),
            mcp_config: MCP.into(),
            ..prw_core::cli::headless::Headless::default()
        }),
    );
    assert_eq!(got, from_trait);
}

#[test]
fn agy_stage_args_match_trait() {
    let listed = AgyCatalog::fallback("a test");
    let settings = Settings {
        model: "gemini-4-neon".into(),
        effort: "medium".into(),
        flows: String::new(),
    };
    let opening = prw_core::cli::Cli::Agy.provider().info().opening.unwrap();
    let got = Agy::args(
        "conv-9",
        "gemini-4-neon",
        &settings,
        &listed,
        &GEMINI_API,
        "/tmp/agy-stage-9",
    );
    let expected = [
        "-p",
        opening,
        "--conversation",
        "conv-9",
        "--dangerously-skip-permissions",
        "--mode",
        "auto",
        "--disable-slash-commands",
        "--output-format",
        "stream-json",
        "--add-dir",
        "/tmp/agy-stage-9",
        "--settings",
        r#"{"modelProvider":"gemini"}"#,
        "--model",
        "gemini-4-neon",
        "--effort",
        "medium",
    ];
    assert_eq!(got, words(&expected));
    let from_trait = prw_core::cli::Cli::Agy.provider().command(
        &prw_core::cli::runcommand::RunCommand::Headless(&prw_core::cli::headless::Headless {
            prompt: "Build it.".into(),
            conversation: "conv-9".into(),
            name: String::new(),
            model: "gemini-4-neon".into(),
            effort: "medium".into(),
            include_effort: true,
            settings: r#"{"modelProvider":"gemini"}"#.into(),
            add_dir: "/tmp/agy-stage-9".into(),
            disallowed_tools: String::new(),
            mcp_config: String::new(),
            ..prw_core::cli::headless::Headless::default()
        }),
    );
    assert_eq!(got, from_trait);

    let orch = Settings {
        model: "gemini-pro-orchestrator-neon".into(),
        effort: "high".into(),
        flows: String::new(),
    };
    let orch_args = Agy::args(
        "",
        "gemini-pro-orchestrator-neon",
        &orch,
        &listed,
        &GEMINI_SUB,
        "/tmp/agy-stage-10",
    );
    assert!(!orch_args.contains(&"--effort".to_string()));
    assert!(orch_args.contains(&"--add-dir".to_string()));
    assert!(orch_args.contains(&"--settings".to_string()));
}

#[test]
fn subscription_pick_never_falls_back_to_agy_while_order_does() {
    let mut held = Fake {
        pick: Some(Source::Subscription),
        order: Some(sessionkit::neon_order()),
        agy: true,
        no_room: true,
        on_gate: prw_dev::session::chain::OnGate::Fallback,
        ..world(&[answered(READY)])
    };
    let end = run(&mut held, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");

    let mut order_sub_only = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: false,
        no_room: true,
        on_gate: prw_dev::session::chain::OnGate::Fallback,
        ..world(&[answered(READY)])
    };
    let end = run(&mut order_sub_only, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");

    assert_eq!(bins(&held), bins(&order_sub_only));
    assert!(!bins(&held).contains(&"agy"));
    assert_eq!(held.slept, order_sub_only.slept);
    assert_eq!(held.full_waits, order_sub_only.full_waits);

    let mut held_week = Fake {
        pick: Some(Source::Subscription),
        order: Some(sessionkit::neon_order()),
        agy: true,
        no_room: false,
        week_full_looks: 2,
        ..world(&[answered(READY)])
    };
    let end = run(&mut held_week, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");

    let mut order_sub_week = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: false,
        no_room: false,
        week_full_looks: 2,
        ..world(&[answered(READY)])
    };
    let end = run(&mut order_sub_week, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");

    assert_eq!(bins(&held_week), bins(&order_sub_week));
    assert!(!bins(&held_week).contains(&"agy"));
    assert_eq!(held_week.slept, order_sub_week.slept);
    assert_eq!(held_week.full_waits, order_sub_week.full_waits);

    let mut order_agy = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: true,
        no_room: true,
        on_gate: prw_dev::session::chain::OnGate::Fallback,
        ..world(&[answered(READY)])
    };
    let end = run(&mut order_agy, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&order_agy), ["agy"]);
}

#[test]
fn held_antigravity_waits_when_all_steps_rest_and_runs_once_one_is_ready() {
    let mut w = Fake {
        pick: Some(Source::Antigravity),
        order: Some(sessionkit::neon_order()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        refill: 2,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&w), ["agy"]);
    assert_eq!(w.slept.len(), 2);
    assert!(
        w.said
            .iter()
            .any(|l| l.contains("Antigravity") && l.contains("waits")),
        "expected held wait log line, got {:?}",
        w.said
    );

    let mut no_wait = Fake {
        pick: Some(Source::Antigravity),
        order: Some(sessionkit::neon_order()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        ..world(&[])
    };
    let end = run_session(
        &mut no_wait,
        "Do it.",
        "build",
        Opts {
            no_source_wait: true,
            ..Opts::default()
        },
    );
    assert_eq!(end, End::waits_for_source());
    assert!(no_wait.calls.is_empty());

    let mut off = Fake {
        pick: Some(Source::Antigravity),
        order: Some(sessionkit::neon_order()),
        agy: false,
        ..world(&[])
    };
    let end = run_session(
        &mut off,
        "Do it.",
        "build",
        Opts {
            no_source_wait: true,
            ..Opts::default()
        },
    );
    assert_eq!(end, End::waits_for_source());
    assert!(off.calls.is_empty());
}

#[test]
fn held_antigravity_stops_after_non_refusal_failure_instead_of_waiting() {
    let mut w = Fake {
        pick: Some(Source::Antigravity),
        order: Some(sessionkit::neon_order()),
        agy: true,
        item_parked: |_, _, sleeps| sleeps >= 1,
        ..world(&[failed("", "")])
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert!(!end.stopped, "must not wait and get stopped: {end:?}");
    assert!(w.slept.is_empty(), "must not sleep: {:?}", w.slept);
    assert_eq!(bins(&w), ["agy"]);
    assert!(
        w.said
            .iter()
            .any(|l| l.contains("Antigravity stopped partway: no step left to run")),
        "expected stop-partway line, got {:?}",
        w.said
    );
    assert!(
        !w.said.iter().any(|l| l.contains("waits")),
        "must not log a wait, got {:?}",
        w.said
    );
}

#[test]
fn held_api_waits_on_credit_gone_and_resumes_when_back() {
    let gone = Run {
        answer: "Credit balance is too low\n",
        sid: "sid-1\n",
        ..Run::default()
    };
    let mut w = Fake {
        pick: Some(Source::Api),
        order: Some(vec![Step::Api, Step::Subscription]),
        api_ready: true,
        api_back: 2,
        ..world(&[gone, answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["api", "api"]),
        "held API waits and resumes on API, never taking the subscription"
    );
    assert_eq!(w.slept.len(), 2);
    assert!(
        w.calls[1].args.iter().any(|arg| arg == "sid-1"),
        "expected resume with sid-1, got {:?}",
        w.calls[1].args
    );
    assert!(
        w.said
            .iter()
            .any(|l| l.contains("Claude API credit is resting: it waits")),
        "expected held API wait line, got {:?}",
        w.said
    );
    assert!(
        w.said.iter().all(|l| !l.contains("no step left to run")),
        "must not break with no step left to run, got {:?}",
        w.said
    );
}

fn args_of(label: &str) -> Call {
    Call {
        label: label.to_string(),
        args: Session::claude_args("x", "s1", &Settings::default(), GUARD, "n", MCP, label),
        bin: "claude".to_string(),
    }
}

#[test]
fn stage_sessions_start_with_only_their_tools() {
    let table = [
        ("build", WAIT_TOOLS),
        ("review", WAIT_TOOLS),
        ("fix", WAIT_TOOLS),
        ("groom", WAIT_TOOLS),
        ("retry", WAIT_TOOLS),
        ("plan", BASE_TOOLS),
        ("queue-add", BASE_TOOLS),
        ("triage", BASE_TOOLS),
        ("rebase", BASE_TOOLS),
        ("dig", BASE_TOOLS),
        ("docsfull", READ_TOOLS),
        ("docsweep", READ_TOOLS),
    ];
    for (label, tools) in table {
        let call = args_of(label);
        assert_eq!(after(&call, "--tools"), Some(tools), "{label}");
        assert!(call.args.iter().any(|a| a == "--disable-slash-commands"));
        assert!(call.args.iter().any(|a| a == "--strict-mcp-config"));
        assert_eq!(after(&call, "--disallowedTools"), Some(NO_WAKEUPS));
        assert_eq!(after(&call, "--settings"), Some(GUARD));
        assert!(!call.args.iter().any(|a| a == "--setting-sources"));
    }
}

#[test]
fn other_labels_start_as_before() {
    for label in ["testfix", "doctor", "finder", "mockup", "weekly"] {
        let call = args_of(label);
        assert_eq!(after(&call, "--tools"), None, "{label}");
        assert!(!call.args.iter().any(|a| a == "--disable-slash-commands"));
    }
}

#[test]
fn agy_dig_session_does_not_retry_when_done_is_true() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![CLAUDE_SUB, GEMINI_SUB, Step::Subscription]),
        agy: true,
        ..world(&[answered("wrote ## Dig\n"), answered("READY dig\n")])
    };
    let mut done = || true;
    let end = run_session(
        &mut w,
        "Dig it.",
        "dig",
        Opts {
            done: Some(&mut done),
            ..Opts::default()
        },
    );
    assert_eq!((end.result.as_str(), bins(&w)), ("READY dig", vec!["agy"]));
}

#[test]
fn a_session_writes_one_span_with_source_model_result_and_ram() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription]),
        ..world(&[Run {
            ram: 22_980_000_000,
            ..answered(READY)
        }])
    };
    let (end, lines) = traced("session", || {
        run_session(
            &mut w,
            "Do it.",
            "build",
            Opts {
                item: "A thing".into(),
                ..Opts::default()
            },
        )
    });
    let [line] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(line.name, "session");
    assert_eq!(
        Value::Object(line.fields.clone()),
        json!({"label": "build", "item": "A thing", "stage": "build", "lane": "app",
            "session": "20261007-104100-build", "source": "Claude subscription", "model": end.model,
            "effort": "max", "ram_gb": 21.4, "result": "READY abc1234 build"})
    );
}

#[test]
fn a_session_with_no_source_writes_its_wait_result() {
    let mut w = Fake {
        pick: Some(Source::Antigravity),
        order: Some(sessionkit::neon_order()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        ..world(&[])
    };
    let (end, lines) = traced("no-source", || {
        run_session(
            &mut w,
            "Do it.",
            "build",
            Opts {
                no_source_wait: true,
                ..Opts::default()
            },
        )
    });
    assert!(end.waits(), "{}", end.result);
    let [line] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(line.fields["result"], End::WAITS);
    assert!(!line.fields.contains_key("source"));
}

#[test]
fn an_order_runner_waits_while_the_subscription_is_off_then_runs() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription]),
        on: [Masters::NONE, Masters::NONE, Masters::SUBSCRIPTION].into(),
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&w), ["claude"]);
    assert_eq!(w.slept.len(), 1);
    assert!(
        w.said
            .iter()
            .any(|l| l.contains("every source is off: it waits until you turn one on")),
        "{:?}",
        w.said
    );
    assert!(
        w.said.iter().all(|l| !l.contains("no step left to run")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_waiting_order_runner_walks_the_order_changed_during_its_wait() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription]),
        reorder: Some((1, vec![Step::Api, Step::Subscription])),
        on: [Masters::NONE.with(Step::Api, true)].into(),
        api_ready: true,
        item_parked: |_, _, sleeps| sleeps >= 3,
        ..world(&[answered(READY)])
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert_eq!(end.result, "READY abc1234 build", "{:?}", w.said);
    assert_eq!(bins(&w), ["api"]);
    assert_eq!(w.slept.len(), 1);
}

#[test]
fn a_held_session_moves_to_subscription_when_pick_changes_during_its_wait() {
    let mut w = Fake {
        pick: Some(Source::Antigravity),
        repick: Some((1, Source::Subscription)),
        order: Some(vec![GEMINI_SUB, Step::Subscription]),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        item_parked: |_, _, sleeps| sleeps >= 3,
        ..world(&[answered(READY)])
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert_eq!(end.result, "READY abc1234 build", "{:?}", w.said);
    assert_eq!(bins(&w), ["claude"]);
    assert_eq!(w.slept.len(), 1);
}

#[test]
fn a_held_session_moves_to_order_when_pick_changes_during_its_wait() {
    let mut w = Fake {
        pick: Some(Source::Antigravity),
        repick: Some((1, Source::Order)),
        order: Some(vec![GEMINI_SUB, Step::Subscription]),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        item_parked: |_, _, sleeps| sleeps >= 3,
        ..world(&[answered(READY)])
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert_eq!(end.result, "READY abc1234 build", "{:?}", w.said);
    assert_eq!(bins(&w), ["claude"]);
    assert_eq!(w.slept.len(), 1);
}

#[test]
fn an_order_session_holds_when_pick_changes_to_an_out_source_during_its_wait() {
    let mut w = Fake {
        pick: Some(Source::Order),
        repick: Some((1, Source::Antigravity)),
        order: Some(vec![GEMINI_SUB, Step::Subscription]),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        on: [Masters::NONE, Masters::NONE, Masters::ALL].into(),
        item_parked: |_, _, sleeps| sleeps >= 3,
        ..world(&[answered(READY)])
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert!(end.stopped, "{end:?} {:?}", w.said);
    assert!(w.calls.is_empty(), "{:?}", bins(&w));
}

#[test]
fn a_held_session_with_unchanged_pick_waits_and_says_its_wait_line_once() {
    let mut w = Fake {
        pick: Some(Source::Antigravity),
        order: Some(sessionkit::neon_order()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        item_parked: |_, _, sleeps| sleeps >= 3,
        ..world(&[answered(READY)])
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert!(end.stopped, "{end:?} {:?}", w.said);
    assert!(w.calls.is_empty(), "{:?}", bins(&w));
    assert_eq!(
        w.said
            .iter()
            .filter(|l| l.contains("Antigravity") && l.contains("waits"))
            .count(),
        1,
        "{:?}",
        w.said
    );
}

#[test]
fn a_step_an_order_brings_during_the_wait_runs_on_its_own_model_and_effort() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription]),
        reorder: Some((1, vec![Step::Api, Step::Subscription])),
        cells: vec![(Step::Api, "sonnet high off")],
        on: [Masters::NONE.with(Step::Api, true)].into(),
        api_ready: true,
        item_parked: |_, _, sleeps| sleeps >= 3,
        ..world(&[answered(READY)])
    };
    run_session(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert_eq!(bins(&w), ["api"], "{:?}", w.said);
    assert_eq!(
        (
            after(&w.calls[0], "--model"),
            after(&w.calls[0], "--effort")
        ),
        (Some("sonnet"), Some("high"))
    );
}

const UNREAD: &str = "state/sources.json: does not parse: x";

fn unread_lines(w: &Fake) -> Vec<&String> {
    w.said
        .iter()
        .filter(|l| l.contains("state/sources.json: does not parse"))
        .collect()
}

fn waits_over(unread: Option<(usize, &'static str)>) -> Fake {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription]),
        on: [Masters::NONE].into(),
        unread,
        item_parked: |_, _, sleeps| sleeps >= 3,
        ..world(&[answered(READY)])
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert!(end.stopped, "{end:?} {:?}", w.said);
    assert!(w.slept.len() >= 3, "{:?}", w.slept);
    w
}

#[test]
fn a_session_over_a_sources_file_that_does_not_parse_says_so_once_and_runs_the_default_order() {
    let mut w = Fake {
        unread: Some((0, UNREAD)),
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build", "{:?}", w.said);
    assert_eq!(
        unread_lines(&w),
        ["  build session: state/sources.json: does not parse: x: the default order is used"]
    );
    let mut good = world(&[answered(READY)]);
    run(&mut good, "Do it.", "build");
    assert_eq!(bins(&w), bins(&good));
}

#[test]
fn a_session_over_a_good_sources_file_says_nothing_of_it() {
    let mut w = world(&[answered(READY)]);
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert!(
        w.said
            .iter()
            .all(|l| !l.contains("the default order is used")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_waiting_session_over_a_sources_file_that_stays_broken_says_it_once() {
    let w = waits_over(Some((0, UNREAD)));
    assert_eq!(unread_lines(&w).len(), 1, "{:?}", w.said);
}

#[test]
fn a_sources_file_broken_during_the_wait_is_said_once() {
    let w = waits_over(Some((1, UNREAD)));
    assert_eq!(
        unread_lines(&w),
        ["  build session: state/sources.json: does not parse: x: the default order is used"],
        "{:?}",
        w.said
    );
    let at = w.said.iter().position(|l| l.contains(UNREAD)).unwrap();
    assert!(at > 0, "{:?}", w.said);
}

#[test]
fn a_pinned_session_keeps_waiting_for_its_pin_when_the_order_changes() {
    let mut w = Fake {
        pick: Some(Source::Order),
        pinned: Some(Step::Api),
        order: Some(vec![Step::Subscription]),
        reorder: Some((1, sessionkit::neon_order())),
        agy: true,
        on: [Masters::SUBSCRIPTION.with(GEMINI_SUB, true)].into(),
        item_parked: |_, _, sleeps| sleeps >= 3,
        ..world(&[answered(READY)])
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert!(end.stopped, "{end:?} {:?}", w.said);
    assert!(w.calls.is_empty(), "{:?}", bins(&w));
    assert_eq!(
        w.said
            .iter()
            .filter(|l| l.contains("Claude API credit is pinned and off"))
            .count(),
        1,
        "{:?}",
        w.said
    );
    assert!(
        w.said.iter().all(|l| !l.contains("no step left to run")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_doctor_waits_while_every_source_is_off() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription]),
        on: [Masters::NONE].into(),
        item_parked: |_, _, slept| slept > 1,
        ..world(&[answered(READY)])
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "doctor",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert!(end.stopped, "{end:?}");
    assert!(!end.result.starts_with("FAILED"), "{end:?}");
    assert!(w.calls.is_empty());
    assert!(
        w.said
            .iter()
            .any(|l| l.contains("doctor session: every source is off")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_pick_on_the_subscription_waits_while_it_is_off() {
    let mut w = Fake {
        pick: Some(Source::Subscription),
        on: [
            Masters::SUBSCRIPTION
                .with(Step::Subscription, false)
                .with(GEMINI_SUB, true),
            Masters::SUBSCRIPTION
                .with(Step::Subscription, false)
                .with(GEMINI_SUB, true),
            Masters::SUBSCRIPTION,
        ]
        .into(),
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert!(
        w.said.iter().any(|l| l.contains(
            "build session: Claude subscription is off for all: it waits until you turn it on"
        )),
        "{:?}",
        w.said
    );
}

#[test]
fn an_order_runner_waits_when_the_subscription_goes_off_during_the_walk() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(sessionkit::neon_order()),
        agy: true,
        rested: vec![Step::Agy(Pool::Gemini, Way::Subscription)],
        refill: 99,
        on: [Masters::ALL, Masters::ALL.with(Step::Subscription, false)].into(),
        item_parked: |_, _, sleeps| sleeps >= 1,
        ..world(&[failed("", "")])
    };
    let end = run_session(
        &mut w,
        "Do it.",
        "build",
        Opts {
            item: "item-1".into(),
            ..Opts::default()
        },
    );
    assert!(end.stopped, "{end:?} {:?} {:?}", w.said, w.slept);
    assert!(!end.result.starts_with("FAILED"), "{end:?}");
    assert!(
        w.said
            .iter()
            .any(|l| l.contains("Claude subscription is off")),
        "{:?}",
        w.said
    );
    assert!(
        w.said.iter().all(|l| !l.contains("no step left to run")),
        "{:?}",
        w.said
    );
}

#[test]
fn session_returns_sid_and_resumes_with_note_only_or_falls_back_on_cli_switch() {
    use prw_dev::session::end::ResumeSid;
    let mut first = world(&[Run {
        sid: "sid-build-1",
        ..answered(READY)
    }]);
    let end = run(&mut first, "Build it.", "build");
    assert_eq!(
        end.resume.as_deref(),
        Some(&ResumeSid {
            sid: "sid-build-1".into(),
            agy: false,
            guard_dir: String::new(),
        })
    );

    let mut resumed = world(&[answered(READY)]);
    run_session(
        &mut resumed,
        "RUNNER NOTE: fix 1 thing",
        "build",
        Opts {
            resume: end.resume.as_deref().cloned(),
            fallback_task: "FULL BUILD PROMPT + NOTE".into(),
            ..Opts::default()
        },
    );
    assert_eq!(after(&resumed.calls[0], "--resume"), Some("sid-build-1"));
    assert_eq!(resumed.calls[0].args[1], "RUNNER NOTE: fix 1 thing");

    let mut switched = world(&[answered(READY)]);
    run_session(
        &mut switched,
        "RUNNER NOTE: fix 1 thing",
        "build",
        Opts {
            resume: Some(ResumeSid {
                sid: "sid-agy-1".into(),
                agy: true,
                guard_dir: String::new(),
            }),
            fallback_task: "FULL BUILD PROMPT + NOTE".into(),
            ..Opts::default()
        },
    );
    assert_eq!(after(&switched.calls[0], "--resume"), None);
    assert!(
        switched.calls[0].args[1].contains("FULL BUILD PROMPT + NOTE"),
        "{}",
        switched.calls[0].args[1]
    );
}

#[test]
fn cli_switch_clears_previous_resume_sid() {
    let mut agy_to_claude = Fake {
        pick: Some(Source::Order),
        order: Some(vec![GEMINI_SUB, Step::Subscription]),
        agy: true,
        ..world(&[
            Run {
                sid: "sid-agy-1",
                err: QUOTA,
                ..Run::default()
            },
            answered(READY),
        ])
    };
    let end = run(&mut agy_to_claude, "Build it.", "build");
    assert_eq!(bins(&agy_to_claude), ["agy", "claude"]);
    assert_eq!(end.resume, None);

    let mut claude_to_agy = Fake {
        pick: Some(Source::Order),
        api_ready: true,
        agy: true,
        ..world(&[
            Run {
                answer: "Credit balance is too low\n",
                sid: "sid-claude-1\n",
                ..Run::default()
            },
            Run {
                answer: READY,
                tokens: 3,
                ..Run::default()
            },
        ])
    };
    let end = run(&mut claude_to_agy, "Build it.", "build");
    assert_eq!(bins(&claude_to_agy), ["api", "agy"]);
    assert_eq!(end.resume, None);
}

#[test]
fn agy_session_skips_workflows_note_and_log() {
    let mut w = Fake {
        agy: true,
        settings: "opus medium on",
        cells: vec![(GEMINI_SUB, "gemini-4-neon high on")],
        ..world(&[Run {
            answer: READY,
            tokens: 5,
            ..Run::default()
        }])
    };
    run(&mut w, "Build it.", "build");
    assert_eq!(bins(&w), ["agy"]);
    let prompt = &w.agy_tasks[0];
    assert!(!prompt.contains(WORKFLOWS_NOTE), "{prompt}");
    let how = file(&w, &format!("{ANSWER}.how"));
    assert!(!how.contains("workflows"), "{how}");
    assert!(
        w.said.iter().all(|line| !line.contains("workflows")),
        "{:?}",
        w.said
    );

    let mut fallback = Fake {
        agy: true,
        settings: "opus medium on",
        cells: vec![
            (GEMINI_SUB, "gemini-4-neon high on"),
            (Step::Subscription, "opus medium on"),
        ],
        ..world(&[failed(QUOTA, ""), answered(READY)])
    };
    run(&mut fallback, "Build it.", "build");
    assert_eq!(bins(&fallback), ["agy", "claude"]);
    assert!(!after(&fallback.calls[0], "-p")
        .unwrap()
        .contains(WORKFLOWS_NOTE));
    assert!(after(&fallback.calls[1], "-p")
        .unwrap()
        .contains(WORKFLOWS_NOTE));
}

#[test]
fn agy_build_source_resolves_agy_review_model() {
    let mut w = Fake {
        agy: true,
        settings: "opus high off",
        cells: vec![(GEMINI_SUB, "gemini-4-neon high off")],
        ..world(&[Run {
            answer: READY,
            tokens: 5,
            ..Run::default()
        }])
    };
    run_session(
        &mut w,
        "Build it.",
        "build",
        Opts {
            size: "L".into(),
            ..Opts::default()
        },
    );
    let source: Value = serde_json::from_str(&file(&w, &format!("{ANSWER}.source"))).unwrap();
    assert_eq!(source["source"], "antigravity");
    assert_eq!(source["review"]["model"], "gemini-4-neon");
    assert_eq!(source["review"]["effort"], "high");
}

#[test]
fn subscription_skip_for_gate_room_logs_why_and_writes_source_reason() {
    let gate_why = "Build waits for room: 31.3 % of the week is used, the calendar is at 11.4 % (19.9 % ahead, 17 % allowed). Room about 06:00.";
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription, GEMINI_SUB]),
        agy: true,
        no_room: true,
        no_room_why: gate_why,
        on_gate: prw_dev::session::chain::OnGate::Fallback,
        cells: vec![(GEMINI_SUB, "gemini-4-neon high off")],
        ..world(&[Run {
            answer: READY,
            tokens: 5,
            ..Run::default()
        }])
    };
    let end = run(&mut w, "Build it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["agy"])
    );
    assert_eq!(w.wait_whys, Vec::<String>::new());
    assert!(!w.said.iter().any(|l| l.contains("Build waits for room")));
    let skips: Vec<&String> = w
        .said
        .iter()
        .filter(|l| l.contains("Claude subscription is skipped, the usage gate has no room"))
        .collect();
    assert_eq!(skips.len(), 1, "{:?}", w.said);
    assert!(
        skips[0].contains("31.3 % of the week is used, the calendar is at 11.4 %"),
        "{}",
        skips[0]
    );
    assert!(skips[0].contains("Antigravity Gemini"), "{}", skips[0]);
    let source: Value = serde_json::from_str(&file(&w, &format!("{ANSWER}.source"))).unwrap();
    assert_eq!(
        source["skip_why"],
        "Claude subscription skipped: usage gate (31.3 % of the week is used, the calendar is at 11.4 %)"
    );
}

#[test]
fn subscription_with_room_writes_no_skip_line_or_reason() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription, GEMINI_SUB]),
        agy: true,
        no_room: false,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Build it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["claude"])
    );
    assert_eq!(w.wait_whys, Vec::<String>::new());
    assert!(!w
        .said
        .iter()
        .any(|l| l.contains("Claude subscription is skipped")));
    let source: Value = serde_json::from_str(&file(&w, &format!("{ANSWER}.source"))).unwrap();
    assert!(source.get("skip_why").is_none());
}

#[test]
fn subscription_with_no_room_and_no_ready_step_waits_with_gate_line_and_no_skip() {
    let gate_why = "Build waits for room: 31.3 % of the week is used, the calendar is at 11.4 % (19.9 % ahead, 17 % allowed).";
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription, GEMINI_SUB]),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room_looks: 1,
        no_room_why: gate_why,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Build it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["claude"])
    );
    assert_eq!(w.wait_whys, vec![gate_why.to_string()]);
    assert!(!w
        .said
        .iter()
        .any(|l| l.contains("Claude subscription is skipped")));
}

#[test]
fn urgent_walk_takes_subscription_past_gate_with_no_skip() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription, GEMINI_SUB]),
        agy: true,
        no_room: true,
        no_room_why: "Build waits for room: 31.3 % of the week is used, the calendar is at 11.4 % (19.9 % ahead).",
        item: ItemFlags { urgent: true },
        ..world(&[answered(READY)])
    };
    let end = run(&mut w, "Build it.", "build");
    assert_eq!(
        (end.result.as_str(), bins(&w)),
        ("READY abc1234 build", vec!["claude"])
    );
    assert!(!w
        .said
        .iter()
        .any(|l| l.contains("Claude subscription is skipped")));
    let source: Value = serde_json::from_str(&file(&w, &format!("{ANSWER}.source"))).unwrap();
    assert!(source.get("skip_why").is_none());
}

#[test]
fn subscription_skip_is_logged_once_across_multiple_looks() {
    let gate_why = "Build waits for room: 31.3 % of the week is used, the calendar is at 11.4 % (19.9 % ahead).";
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![
            Step::Subscription,
            GEMINI_SUB,
            Step::Agy(Pool::Claude, Way::Subscription),
        ]),
        agy: true,
        no_room: true,
        no_room_why: gate_why,
        on_gate: prw_dev::session::chain::OnGate::Fallback,
        cells: vec![
            (GEMINI_SUB, "gemini-4-neon high off"),
            (Step::Agy(Pool::Claude, Way::Subscription), "opus high off"),
        ],
        ..world(&[
            failed(QUOTA, ""),
            Run {
                answer: READY,
                tokens: 5,
                ..Run::default()
            },
        ])
    };
    let end = run(&mut w, "Build it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    let skips: Vec<&String> = w
        .said
        .iter()
        .filter(|l| l.contains("Claude subscription is skipped, the usage gate has no room"))
        .collect();
    assert_eq!(skips.len(), 1, "{:?}", w.said);
}

#[test]
fn log_lines_match_byte_for_byte_across_all_end_kinds() {
    use prw_dev::session::cloud::CloudTask;

    let mut ready = world(&[answered(READY)]);
    run(&mut ready, "Do it.", "build");
    assert_eq!(
        ready.said,
        ["  build session: READY abc1234 build · $0.42 of [] · opus · max · workflows off"]
    );

    let mut failed_end = world(&[answered("FAILED build · broken\n")]);
    run(&mut failed_end, "Do it.", "build");
    assert_eq!(
        failed_end.said,
        ["  build session: FAILED build · broken · $0.42 of [] · opus · max · workflows off"]
    );

    let mut limit = world(&[answered("You've reached your usage limit\n")]);
    run(&mut limit, "Do it.", "build");
    assert_eq!(
        limit.said,
        [format!(
            "  build session: no result line (see {ANSWER}) · $0.42 of [] · opus · max · workflows off"
        )]
    );

    let mut offline = world(&[failed("API Error: ECONNRESET\n", "s1\n"), answered(READY)]);
    run(&mut offline, "Do it.", "build");
    assert_eq!(
        offline.said,
        [
            "  build session cut off (the network or the API): it goes on in the same session when it is green",
            "  build session: READY abc1234 build · $0.42 of [s1] · opus · max · workflows off",
        ]
    );

    let mut login = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Api, Step::Subscription]),
        api_ready: true,
        ..world(&[answered(
            "Your organization has disabled Claude subscription access for Claude Code\n",
        )])
    };
    run(&mut login, "Do it.", "build");
    assert_eq!(
        login.said,
        [format!(
            "  build session: no result line (see {ANSWER}) · $0.42 of [] · opus · max · workflows off"
        )]
    );
    assert_eq!(login.login, "17:32\n1000\n");

    let mut credit = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Api, Step::Subscription]),
        api_ready: true,
        ..world(&[
            Run {
                answer: "Credit balance is too low\n",
                sid: "s1\n",
                ..Run::default()
            },
            answered(READY),
        ])
    };
    run(&mut credit, "Do it.", "build");
    assert_eq!(
        credit.said,
        [
            "credit flag off",
            "  build session: the API credit ran out: it goes on at once on the subscription",
            "  build session: READY abc1234 build · $0.42 of [s1] · opus · max · workflows off",
        ]
    );

    let mut cloud = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription]),
        cloud_out: ["Session ID: session_01AB\nView: https://claude.ai/code/session_01AB\n"].into(),
        cloud_tips: [Some(("abc1234", "Fix a test\n\nREADY"))].into(),
        ..world(&[])
    };
    run_session(
        &mut cloud,
        "Do it.",
        "build",
        Opts {
            item: "Fix a test".into(),
            cloud: Some(CloudTask {
                task: "BUILD IT".into(),
                branch: "cloud/testfix/fix-1".into(),
                wait_minutes: 3.0,
            }),
            ..Opts::default()
        },
    );
    assert_eq!(
        cloud.said,
        [
            "  build session: cloud https://claude.ai/code/session_01AB on cloud/testfix/fix-1",
            "  build session: READY abc1234 Fix a test · no Mac item to compare · Cloud · opus · max · workflows off",
        ]
    );

    let mut retry = world(&[answered(READY)]);
    run_session(
        &mut retry,
        "Retry it.",
        "build",
        Opts {
            retry: true,
            ..Opts::default()
        },
    );
    assert_eq!(
        retry.said,
        ["  build session: READY abc1234 build · $0.42 of [] · retry · opus · max · workflows off"]
    );
}

#[test]
fn cut_off_resume_rechecks_switches_and_gate_via_next_ready() {
    use prw_dev::session::sources::Room;

    let mut switch_off = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription, GEMINI_SUB]),
        agy: true,
        ready_override: Some(|w, step| {
            (*step == Step::Subscription && !w.calls.is_empty()).then_some(false)
        }),
        ..world(&[
            failed("API Error: ECONNRESET\n", "s1\n"),
            Run {
                answer: READY,
                tokens: 5,
                ..Run::default()
            },
        ])
    };
    let end = run(&mut switch_off, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&switch_off), ["claude", "agy"]);

    let mut gated_on_resume = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription, GEMINI_SUB]),
        agy: true,
        on_gate: prw_dev::session::chain::OnGate::Fallback,
        room_override: Some(|w, pools| {
            (!w.calls.is_empty()).then(|| Room {
                step: pools.iter().copied().find(|s| *s != Step::Subscription),
                why: "gated on resume".into(),
            })
        }),
        ..world(&[
            failed("API Error: ECONNRESET\n", "s1\n"),
            Run {
                answer: READY,
                tokens: 5,
                ..Run::default()
            },
        ])
    };
    let end = run(&mut gated_on_resume, "Do it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&gated_on_resume), ["claude", "agy"]);
}

#[test]
fn cut_off_stopped_or_parked_keeps_prior_answer_path() {
    let mut parked = Fake {
        looks: [
            None,
            Some(prw_dev::control::holds::Bar::Paused),
            Some(prw_dev::control::holds::Bar::Paused),
        ]
        .into(),
        item_parked: |item, _, slept| item == "My item." && slept > 0,
        ..world(&[failed("", "s9"), answered(READY)])
    };
    let end = run_session(
        &mut parked,
        "Do it.",
        "build",
        Opts {
            item: "My item.".into(),
            ..Opts::default()
        },
    );
    assert!(end.stopped);
    assert_eq!(end.answer, ANSWER);

    let mut stopped = Fake {
        looks: [
            None,
            Some(prw_dev::control::holds::Bar::Paused),
            Some(prw_dev::control::holds::Bar::Paused),
        ]
        .into(),
        came: |stop, slept| stop == "app" && slept > 0,
        ..world(&[failed("API Error: ECONNRESET\n", "s1\n"), answered(READY)])
    };
    let end = run_session(
        &mut stopped,
        "Do it.",
        "build",
        Opts {
            ends: "app".into(),
            ..Opts::default()
        },
    );
    assert!(end.stopped);
    assert_eq!(end.answer, ANSWER);
}

#[test]
fn fallback_after_agy_partway_over_subscription_keeps_skip_why_week_log_and_single_room_call() {
    let gate_why =
        "Build waits for room: 31.3 % of the week is used, the calendar is at 11.4 % (19.9 % ahead).";
    let claude_sub = Step::Agy(Pool::Claude, Way::Subscription);
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![claude_sub, Step::Subscription, GEMINI_SUB]),
        agy: true,
        no_room: true,
        no_room_why: gate_why,
        on_gate: prw_dev::session::chain::OnGate::Fallback,
        cells: vec![
            (claude_sub, "opus high off"),
            (GEMINI_SUB, "gemini-4-neon high off"),
        ],
        ..world(&[
            failed(QUOTA, ""),
            Run {
                answer: READY,
                tokens: 5,
                ..Run::default()
            },
        ])
    };
    let end = run(&mut w, "Build it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert!(
        w.said
            .iter()
            .any(|l| l.contains("Claude subscription is skipped, the usage gate has no room")),
        "{:?}",
        w.said
    );
    let source: Value = serde_json::from_str(&file(&w, &format!("{ANSWER}.source"))).unwrap();
    let skip_why = source["skip_why"].as_str().unwrap_or("");
    assert!(
        skip_why.contains("Claude subscription skipped: usage gate"),
        "{source}"
    );
    assert_eq!(w.room_calls, 2);

    let mut week = Fake {
        pick: Some(Source::Order),
        order: Some(vec![GEMINI_SUB, Step::Subscription, Step::Api]),
        agy: true,
        api_ready: true,
        week_full_looks: 10,
        ..world(&[failed(QUOTA, ""), answered(READY)])
    };
    let end = run(&mut week, "Build it.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert!(
        week.said
            .iter()
            .any(|l| l == "  the Claude week is full: the session goes on to the API credit"),
        "{:?}",
        week.said
    );
}

#[test]
fn three_deaf_agy_starts_rest_the_source_for_ten_minutes_and_move_on() {
    let deaf = Run {
        answer: "ready\n",
        sid: "conv-deaf\n",
        deaf: true,
        ..Run::default()
    };
    let mut w = Fake {
        agy: true,
        order: Some(vec![GEMINI_SUB, Step::Subscription]),
        ..world(&[deaf.clone(), deaf.clone(), deaf, answered(READY)])
    };
    let end = run(&mut w, "Do the task.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&w), ["agy", "agy", "agy", "claude"]);
    assert_eq!(
        w.refusals,
        [("its hooks were not loaded".to_string(), now_s() + 600)]
    );
    assert_eq!(w.misses, 0);
    assert!(!w.answers.iter().any(Step::is_agy));
    assert!(
        w.said.iter().any(
            |l| l == "  build session: its hooks were not loaded: it is started again (1 of 2)"
        ),
        "{:?}",
        w.said
    );
    assert!(
        w.said.iter().any(
            |l| l == "  build session: its hooks were not loaded: it is started again (2 of 2)"
        ),
        "{:?}",
        w.said
    );
    assert!(
        !w.calls[3].args[1].starts_with(AGY_GOES_ON),
        "next step gets the task, not AGY_GOES_ON: {}",
        w.calls[3].args[1]
    );
    assert!(w.calls[3].args[1].contains("Do the task."));
}

#[test]
fn three_deaf_agy_starts_on_a_held_runner_wait_and_then_run() {
    let deaf = Run {
        answer: "ready\n",
        sid: "conv-deaf\n",
        deaf: true,
        ..Run::default()
    };
    let mut w = Fake {
        agy: true,
        pick: Some(Source::Antigravity),
        order: Some(vec![GEMINI_SUB]),
        refill: 1,
        ..world(&[deaf.clone(), deaf.clone(), deaf, answered(READY)])
    };
    let end = run(&mut w, "Do the task.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&w), ["agy", "agy", "agy", "agy"]);
    assert_eq!(w.slept, vec![60]);
    assert_eq!(w.refusals.len(), 1);
    assert_eq!(w.misses, 0);
    assert!(!w.agy_tasks[3].starts_with(AGY_GOES_ON));
}

#[test]
fn a_resumed_deaf_agy_turn_restarts_on_the_prior_sid_and_never_keeps_the_deaf_sid() {
    let deaf = Run {
        answer: "ready\n",
        sid: "conv-deaf\n",
        deaf: true,
        ..Run::default()
    };
    let mut w = Fake {
        agy: true,
        order: Some(vec![GEMINI_SUB]),
        ..world(&[
            deaf,
            Run {
                sid: "conv-old\n",
                ..answered(READY)
            },
        ])
    };
    let end = run_session(
        &mut w,
        "Fix one line.",
        "build",
        Opts {
            resume: Some(prw_dev::session::end::ResumeSid {
                sid: "conv-old".into(),
                agy: true,
                guard_dir: "/t/old-guard".into(),
            }),
            ..Opts::default()
        },
    );
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(after(&w.calls[0], "--conversation"), Some("conv-old"));
    assert_eq!(after(&w.calls[1], "--conversation"), Some("conv-old"));
    assert_eq!(w.guard_dirs, ["/t/old-guard", "/t/old-guard"]);
    assert_eq!(w.agy_tasks[0], "Fix one line.");
    assert_eq!(w.agy_tasks[1], "Fix one line.");
    assert_eq!(
        end.resume.as_ref().map(|r| r.sid.as_str()),
        Some("conv-old")
    );

    let mut abandoned = Fake {
        agy: true,
        pick: Some(Source::Order),
        order: Some(vec![GEMINI_SUB]),
        ..world(&[
            Run {
                answer: "ready\n",
                sid: "conv-deaf\n",
                deaf: true,
                ..Run::default()
            },
            Run {
                answer: "ready\n",
                sid: "conv-deaf\n",
                deaf: true,
                ..Run::default()
            },
            Run {
                answer: "ready\n",
                sid: "conv-deaf\n",
                deaf: true,
                ..Run::default()
            },
        ])
    };
    let end = run(&mut abandoned, "Do it.", "build");
    assert_eq!(end.resume, None);
}

#[test]
fn deaf_agy_offline_or_paused_keeps_same_prompt_while_handed_over_uses_cut_off() {
    let mut offline = Fake {
        agy: true,
        order: Some(vec![GEMINI_SUB]),
        ..world(&[
            Run {
                err: "getaddrinfo ENOTFOUND x\n",
                sid: "conv-deaf\n",
                deaf: true,
                ..Run::default()
            },
            answered(READY),
        ])
    };
    let end = run(&mut offline, "Do the task.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(offline.slept, vec![60]);
    assert_eq!(after(&offline.calls[1], "--conversation"), None);
    assert_eq!(offline.agy_tasks[1], offline.agy_tasks[0]);
    assert!(!offline.agy_tasks[1].contains("You were cut off"));

    let mut paused = Fake {
        agy: true,
        order: Some(vec![GEMINI_SUB]),
        looks: [None, Some(prw_dev::control::holds::Bar::Paused), None].into(),
        ..world(&[
            Run {
                sid: "conv-deaf\n",
                deaf: true,
                ..Run::default()
            },
            answered(READY),
        ])
    };
    let end = run(&mut paused, "Do the task.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(after(&paused.calls[1], "--conversation"), None);
    assert_eq!(paused.agy_tasks[1], paused.agy_tasks[0]);
    assert!(!paused.agy_tasks[1].contains("You were cut off"));

    let mut handed = Fake {
        agy: true,
        order: Some(vec![GEMINI_SUB]),
        ..world(&[
            Run {
                err: "getaddrinfo ENOTFOUND x\n",
                sid: "conv-1\n",
                deaf: false,
                ..Run::default()
            },
            answered(READY),
        ])
    };
    let end = run(&mut handed, "Do the task.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(after(&handed.calls[1], "--conversation"), Some("conv-1"));
    assert_eq!(handed.agy_tasks[1], Texts::cut_off(false));
}

#[test]
fn not_handed_over_with_429_is_a_refusal_not_a_deaf_start() {
    let mut w = Fake {
        agy: true,
        order: Some(vec![GEMINI_SUB, Step::Subscription]),
        ..world(&[
            Run {
                err: QUOTA,
                deaf: true,
                ..Run::default()
            },
            answered(READY),
        ])
    };
    let end = run(&mut w, "Do the task.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&w), ["agy", "claude"]);
    assert_eq!(w.refusals.len(), 1);
    assert!(w.refusals[0].0.contains("RESOURCE_EXHAUSTED"));
    assert!(
        w.said
            .iter()
            .all(|l| !l.contains("its hooks were not loaded")),
        "{:?}",
        w.said
    );
}

#[test]
fn claude_stage_args_and_end_are_unchanged() {
    let mut w = world(&[Run {
        sid: "sid-claude-1\n",
        ..answered(READY)
    }]);
    let end = run(&mut w, "Do the Claude task.", "build");
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&w), ["claude"]);
    assert_eq!(w.calls[0].args[0], "-p");
    assert!(w.calls[0].args[1].contains("Do the Claude task."));
    assert_eq!(w.agy_tasks, Vec::<String>::new());
    assert_eq!(
        end.resume.as_ref().map(|r| (r.sid.as_str(), r.agy)),
        Some(("sid-claude-1", false))
    );
}

fn room_world(no_room: bool) -> Fake {
    Fake {
        pick: Some(Source::Order),
        order: Some(neon_sub_api()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room,
        ..world(&[answered(READY)])
    }
}

fn room_start(lines: &[prw_core::trace::Line]) -> &prw_core::trace::Line {
    let rooms: Vec<_> = lines
        .iter()
        .filter(|line| line.name == "start" && line.fields["step"] == "room")
        .collect();
    let [room] = rooms.as_slice() else {
        panic!("{lines:?}")
    };
    room
}

#[test]
fn a_session_starts_room_check_writes_a_start_span_with_the_picked_source() {
    let mut w = room_world(false);
    let (end, lines) = traced("start-room", || {
        run_session(&mut w, "Do it.", "build", Opts::default())
    });
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(w.room_calls, 1);
    let session = lines.iter().find(|line| line.name == "session").unwrap();
    let room = room_start(&lines);
    assert_eq!(room.fields["picked"], "Claude subscription");
    assert_eq!(room.fields["picked"], session.fields["source"]);
    assert_eq!(room.parent.as_deref(), Some(session.id.as_str()));
}

#[test]
fn a_session_start_whose_gate_picks_nothing_writes_none() {
    let mut w = room_world(true);
    let (end, lines) = traced("start-room-none", || {
        run_session(
            &mut w,
            "Do it.",
            "build",
            Opts {
                no_source_wait: true,
                ..Opts::default()
            },
        )
    });
    assert!(end.waits(), "{}", end.result);
    assert_eq!(room_start(&lines).fields["picked"], "none");
}
