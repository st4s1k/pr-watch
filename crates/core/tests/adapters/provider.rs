#![cfg(unix)]

use std::process::Command;
use std::time::Duration;

use prw_core::cli::claude::Claude;
use prw_core::cli::modelflags::ModelFlags;
use prw_core::cli::provider::Provider;
use prw_core::cli::Cli;
use prw_core::session::env;
use prw_core::turn::Turn;

#[test]
fn the_sorting_turn_starts_claude_with_telemetry_off() {
    let s = crate::github::github_owner::sandbox(&serde_json::json!([]));
    s.install("fake-tty", "claude");
    let answer = s.root().join("answer.txt");
    std::fs::write(&answer, r#"{"PRJ-11": {"for": "you"}}"#).unwrap();
    std::env::set_var("FAKE_CLAUDE_ANSWER", &answer);
    let folder = s.root().join("state");
    std::fs::create_dir_all(&folder).unwrap();

    let flags = ModelFlags {
        model: "sonnet".into(),
        effort: "low".into(),
        orchestrator: None,
    };
    let said = Claude
        .turn(&Turn {
            cli: Cli::Claude,
            name: "PR Watch · sorting subtasks",
            prompt: "sort PRJ-11",
            folder: &folder,
            flags: &flags,
            limit: Duration::from_secs(30),
        })
        .expect("a turn");

    assert!(said.contains("PRJ-11"), "{said}");
    let text = std::fs::read_to_string(s.home().join("claude-starts.jsonl")).unwrap();
    let starts: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("a start line"))
        .collect();
    assert_eq!(starts.len(), 1, "{starts:?}");
    testkit::assert_quiet_start(&starts[0]);
}

#[test]
fn a_message_runs_the_claude_on_the_path_in_its_folder_with_its_prompt_name_and_locked_flags() {
    let s = crate::github::github_owner::sandbox(&serde_json::json!([]));
    s.install("fake-claude", "claude");
    let log = s.root().join("claude.log");
    std::env::set_var("FAKE_CLAUDE_LOG", &log);
    let folder = s.root().join("orders");
    std::fs::create_dir_all(&folder).unwrap();

    let said = Claude.message(&folder, "say SENT", "PR Watch · to orders");

    assert_eq!(said.expect("claude ran").trim(), "");
    let call: Vec<String> =
        serde_json::from_str(std::fs::read_to_string(&log).unwrap().trim()).unwrap();
    assert_eq!(
        call,
        [
            folder
                .canonicalize()
                .unwrap()
                .display()
                .to_string()
                .as_str(),
            "-p",
            "say SENT",
            "--name",
            "PR Watch · to orders",
            "--tools",
            "SendMessage,ToolSearch",
            "--allowedTools",
            "SendMessage",
            "ToolSearch",
            "--permission-mode",
            "dontAsk",
            "--strict-mcp-config",
            "--safe-mode",
        ]
    );
}

mod plan {
    use prw_core::cli::claude::Claude;
    use prw_core::cli::provider::Provider;
    use prw_core::plan::Plan;
    use prw_core::systemclock::SystemClock;
    use prw_core::PlanError;
    use prw_types::clocks::Clock;
    use testkit::FakeJira;

    const PATH: &str = "/api/oauth/usage";

    fn at(address: &str) {
        std::env::set_var("PRW_PLAN_ADDRESS", address);
        std::env::set_var("PRW_PLAN_TOKEN", "the-token");
        std::env::set_var("PRW_PLAN_TYPE", "max");
    }

    #[test]
    fn a_plan_read_sends_its_token_and_names_itself_like_claude_code() {
        let answer = r#"{"seven_day": {"utilization": 37, "resets_at": "2026-11-08T00:00:00+00:00"},
            "five_hour": {"utilization": 52, "resets_at": "2026-11-04T14:00:00+00:00"}}"#;
        let fake = FakeJira::start(&[(&format!("GET {PATH}"), answer)]);
        at(&format!("{}{PATH}", fake.url));

        let read = Claude.plan();

        assert_eq!(
            read.expect("a plan"),
            Plan {
                week: 37.0,
                week_reset: "2026-11-08T00:00:00+00:00".into(),
                window: Some(52.0),
                window_reset: Some("2026-11-04T14:00:00+00:00".into()),
                kind: Some("max".into()),
            }
        );
        let seen = fake.seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].header("authorization"), Some("Bearer the-token"));
        assert!(
            seen[0]
                .header("user-agent")
                .is_some_and(|agent| agent.starts_with("claude-code/")),
            "{seen:?}"
        );
    }

    #[test]
    fn a_plan_read_that_never_answers_ends_at_its_limit() {
        let hang = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        at(&format!("http://{}{PATH}", hang.local_addr().unwrap()));
        std::env::set_var("PRW_PLAN_LIMIT_MS", "700");
        let started = SystemClock.begin();

        let read = Claude.plan();

        assert!(matches!(read, Err(PlanError::NoNetwork)), "{read:?}");
        assert!(SystemClock.elapsed(started) < 5.0);
    }

    #[test]
    fn a_plan_answer_that_is_no_json_is_a_changed_answer() {
        let fake = FakeJira::start(&[(&format!("GET {PATH}"), "<html>moved</html>")]);
        at(&format!("{}{PATH}", fake.url));

        let read = Claude.plan();

        assert!(matches!(read, Err(PlanError::AnswerChanged)), "{read:?}");
    }
}

#[test]
fn a_claude_command_starts_with_chrome_integration_off() {
    let s = crate::github::github_owner::sandbox(&serde_json::json!([]));
    s.install("fake-claude", "claude");

    let command = env::claude_command().expect("a claude on the path");

    assert_eq!(set_to(&command, "CLAUDE_CODE_ENABLE_CFC"), Some("0".into()));
}

#[test]
fn quiet_turns_chrome_integration_off_on_a_plain_command() {
    let mut command = Command::new("claude");

    env::quiet(&mut command);

    assert_eq!(set_to(&command, "CLAUDE_CODE_ENABLE_CFC"), Some("0".into()));
}

fn set_to(command: &Command, name: &str) -> Option<std::ffi::OsString> {
    command
        .get_envs()
        .find(|(one, _)| *one == name)
        .and_then(|(_, value)| value.map(Into::into))
}
