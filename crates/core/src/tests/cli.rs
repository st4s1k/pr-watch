use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::cli::launch::Launch;
use crate::cli::models::Models;
use crate::cli::pick::Pick;
use crate::cli::providerrule::ProviderRule;
use crate::cli::standing::Standing;
use crate::cli::Cli;
use crate::config::Settings;
use crate::session::Kind;
use prw_types::fresh_dir;
use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;

fn only(signed: Cli) -> impl Fn(Cli) -> Standing {
    move |cli| {
        if cli == signed {
            Standing::In
        } else {
            Standing::Out
        }
    }
}

#[test]
fn provider_rule_matches_session_kind_and_leaves_other_kinds_on_default() {
    let settings = Settings::from(json!({
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"session": "review", "cli": "agy", "model": "gemini-4-neon", "effort": "high"}
            ]
        }
    }));
    let review = Pick::resolve(&settings, Kind::Review, &|_| Standing::In);
    assert_eq!(review.cli, Cli::Agy);
    assert_eq!(review.model, "gemini-4-neon");
    assert_eq!(review.effort, "high");
    assert_eq!(
        review.why,
        "Antigravity · gemini-4-neon, by a rule for Review"
    );

    let fix = Pick::resolve(&settings, Kind::Fix, &|_| Standing::In);
    assert_eq!(fix.cli, Cli::Claude);
    assert_eq!(fix.model, "");
    assert_eq!(fix.effort, "");
    assert_eq!(fix.why, "");

    let legacy = Settings::from(json!({
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"repo": "orders", "author": "alice", "session": "any", "cli": "agy"},
                {"repo": "orders", "author": "alice", "session": "build", "cli": "agy", "model": "gemini-4-neon"}
            ]
        }
    }));
    let review_legacy = Pick::resolve(&legacy, Kind::Review, &|_| Standing::In);
    assert_eq!(review_legacy.cli, Cli::Claude);
    let build_legacy = Pick::resolve(&legacy, Kind::Build, &|_| Standing::In);
    assert_eq!(build_legacy.cli, Cli::Agy);
    assert_eq!(build_legacy.model, "gemini-4-neon");
}

fn one_unreadable_rule() -> Settings {
    Settings::from(json!({
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"session": "review", "cli": "agy", "model": null},
                {"session": "build", "cli": "agy", "model": "gemini-4-neon"}
            ]
        }
    }))
}

#[test]
fn one_unreadable_provider_rule_leaves_the_others_running() {
    let settings = one_unreadable_rule();
    let build = Pick::resolve(&settings, Kind::Build, &|_| Standing::In);
    assert_eq!(build.cli, Cli::Agy);
    assert_eq!(build.model, "gemini-4-neon");
    let review = Pick::resolve(&settings, Kind::Review, &|_| Standing::In);
    assert_eq!(review.cli, Cli::Claude);
    assert_eq!(review.model, "");
}

#[test]
fn provider_rule_list_keeps_each_readable_rule_in_the_files_order() {
    let kept = ProviderRule::list(&one_unreadable_rule());
    assert_eq!(
        kept,
        [ProviderRule {
            session: "build".into(),
            cli: "agy".into(),
            model: "gemini-4-neon".into(),
            effort: String::new(),
            executor: String::new(),
        }]
    );

    let nonsense = Settings::from(json!({"sessions": {"provider_rules": "nonsense"}}));
    assert_eq!(ProviderRule::list(&nonsense), Vec::<ProviderRule>::new());

    let good = Settings::from(json!({
        "sessions": {
            "provider_rules": [
                {"session": "plan", "cli": "agy", "effort": "high"},
                {"session": "fix", "cli": "claude", "model": "opus"}
            ]
        }
    }));
    let sessions: Vec<String> = ProviderRule::list(&good)
        .into_iter()
        .map(|rule| rule.session)
        .collect();
    assert_eq!(sessions, ["plan", "fix"]);
}

#[test]
fn provider_rule_validation_rejects_unknown_mine_and_duplicate_kinds() {
    for bad in ["", "any", "mine", "bogus"] {
        let rules = vec![ProviderRule {
            session: bad.into(),
            cli: "agy".into(),
            ..ProviderRule::default()
        }];
        let err = ProviderRule::validate(&rules).unwrap_err();
        assert_eq!(err.0, 0, "bad session {bad}");
    }

    let dup = vec![
        ProviderRule {
            session: "review".into(),
            cli: "agy".into(),
            ..ProviderRule::default()
        },
        ProviderRule {
            session: "Review".into(),
            cli: "claude".into(),
            ..ProviderRule::default()
        },
    ];
    let err = ProviderRule::validate(&dup).unwrap_err();
    assert_eq!(err.0, 0);
    assert!(err.1.contains("already exists"));

    assert_eq!(Kind::STARTED.len(), 9);
    assert!(!Kind::STARTED.contains(&Kind::Mine));

    let review_rule = ProviderRule {
        session: "review".into(),
        cli: "agy".into(),
        ..ProviderRule::default()
    };
    let build_rule = ProviderRule {
        session: "build".into(),
        cli: "agy".into(),
        ..ProviderRule::default()
    };
    let rules = [review_rule, build_rule];
    let available = ProviderRule::available_kinds(&rules);
    assert!(!available.contains(&Kind::Review));
    assert!(!available.contains(&Kind::Build));
    assert!(!available.contains(&Kind::Mine));
    for expected in [
        Kind::Fix,
        Kind::Conflict,
        Kind::Check,
        Kind::Plan,
        Kind::Local,
        Kind::Chat,
        Kind::Watch,
    ] {
        assert!(available.contains(&expected), "missing {expected:?}");
    }

    let choices = ProviderRule::choices_for(&rules, 0);
    assert!(choices.contains(&Kind::Review));
    assert!(!choices.contains(&Kind::Build));
    assert!(!choices.contains(&Kind::Mine));
}

#[test]
fn default_picks_first_signed_in_provider_and_falls_back_when_rule_signed_out() {
    let empty = Settings::from(json!({}));
    assert_eq!(Cli::default_for(&empty, &only(Cli::Agy)), Cli::Agy);
    assert_eq!(Cli::default_for(&empty, &only(Cli::Claude)), Cli::Claude);
    assert_eq!(Cli::default_for(&empty, &|_| Standing::In), Cli::Claude);
    assert_eq!(Cli::default_for(&empty, &|_| Standing::Out), Cli::Claude);

    let with_rule = Settings::from(json!({
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"session": "build", "cli": "agy", "model": "gemini-pro-orchestrator-neon"}
            ]
        }
    }));
    let fallback = Pick::resolve(&with_rule, Kind::Build, &only(Cli::Claude));
    assert_eq!(fallback.cli, Cli::Claude);
    assert_eq!(fallback.model, "");
    assert!(fallback.why.contains("Antigravity is signed out"));

    let saved_claude = Settings::from(json!({"sessions": {"cli": "claude"}}));
    assert_eq!(Cli::default_for(&saved_claude, &only(Cli::Agy)), Cli::Agy);
    assert_eq!(
        Cli::default_for(&saved_claude, &|_| Standing::Out),
        Cli::Claude
    );

    let saved_agy = Settings::from(json!({"sessions": {"cli": "agy"}}));
    assert_eq!(
        Cli::default_for(&saved_agy, &only(Cli::Claude)),
        Cli::Claude
    );
    assert_eq!(Cli::default_for(&saved_agy, &|_| Standing::Out), Cli::Agy);
}

#[test]
fn the_agy_models_file_is_read_again_only_after_it_changed() {
    let dir = fresh_dir("prw-agy-models");
    let state = StateDir::new(&dir);
    let file = dir.join(Models::CACHE_FILE);
    let one = json!([{"id": "gemini-4-neon", "name": "Neon", "efforts": ["low"]}]);
    std::fs::write(&file, one.to_string()).unwrap();
    Loads::reset();
    let first = Models::of(Cli::Agy, &state);
    let again = Models::of(Cli::Agy, &state);
    let reads_unchanged = Loads::count(Load::Models);
    let two = json!([
        {"id": "gemini-4-neon", "name": "Neon", "efforts": ["low"]},
        {"id": "gemini-4-carbon", "name": "Carbon", "efforts": ["high"]}
    ]);
    std::fs::write(&file, two.to_string()).unwrap();
    let changed = Models::of(Cli::Agy, &state);
    let reads = Loads::count(Load::Models);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(first, again);
    assert_eq!(first.items().len(), 1);
    assert_eq!(changed.items().len(), 2);
    assert_eq!((reads_unchanged, reads), (1, 2));
}

#[test]
fn orchestrator_flags_pass_model_and_planner_executor_without_effort() {
    let state = StateDir::new("/no/such/state");
    let models = Models::of(Cli::Agy, &state);
    let flags = models.flags("gemini-pro-orchestrator-neon", "xhigh", "");
    assert_eq!(flags.model, "gemini-pro-orchestrator-neon");
    assert_eq!(flags.effort, "");
    assert_eq!(
        flags.orchestrator,
        Some(json!({
            "planner": "Gemini Neon (XHigh)",
            "executor": "Gemini Hydrogen (XHigh)",
        }))
    );
}

#[test]
fn launch_builds_cli_specific_commands() {
    let claude = Launch {
        program: "/bin/claude".into(),
        resume: false,
        conversation: "uuid-1".parse().ok(),
        name: "orders-1-review".into(),
        free: false,
        model: "opus".into(),
        effort: "high".into(),
        settings: json!({"hooks": {}}),
        prompt: "hi".into(),
        ..Launch::default()
    };
    let cmd = Cli::Claude.command(&claude);
    assert_eq!(cmd[0], "/bin/claude");
    assert!(cmd.contains(&"--session-id".into()));
    assert!(cmd.contains(&"uuid-1".into()));
    assert!(cmd.contains(&"--permission-mode".into()));
    assert!(cmd.contains(&"dontAsk".into()));

    let agy = Launch {
        program: "/bin/agy".into(),
        resume: true,
        conversation: "conv-1".parse().ok(),
        model: "gemini-4-neon".into(),
        settings: json!({"trustedWorkspaces": ["/work"]}),
        prompt: "hi".into(),
        ..Launch::default()
    };
    let agy_cmd = Cli::Agy.command(&agy);
    assert_eq!(agy_cmd[0], "/bin/agy");
    assert!(agy_cmd.contains(&"--conversation".into()));
    assert!(agy_cmd.contains(&"conv-1".into()));
    assert!(agy_cmd.contains(&"--dangerously-skip-permissions".into()));
    assert!(agy_cmd.windows(2).any(|w| w == ["--mode", "auto"]));
    assert!(agy_cmd.contains(&"-i".into()));
    assert!(!agy_cmd.contains(&"--session-id".into()));
}

#[test]
fn headless_agy_args_pass_opening_line_never_the_prompt() {
    let opening = Cli::Agy.provider().info().opening.unwrap();
    let fresh = Cli::Agy
        .provider()
        .command(&crate::cli::runcommand::RunCommand::Headless(
            &crate::cli::headless::Headless {
                prompt: "SECRET TASK TEXT".into(),
                model: "gemini-4-neon".into(),
                ..crate::cli::headless::Headless::default()
            },
        ));
    assert_eq!(&fresh[..2], ["-p", opening]);
    assert!(fresh.windows(2).any(|w| w == ["--mode", "auto"]));
    assert!(fresh.iter().all(|a| !a.contains("SECRET TASK TEXT")));

    let resumed = Cli::Agy
        .provider()
        .command(&crate::cli::runcommand::RunCommand::Headless(
            &crate::cli::headless::Headless {
                prompt: "SECRET RESUME TASK".into(),
                conversation: "conv-42".into(),
                model: "gemini-4-neon".into(),
                ..crate::cli::headless::Headless::default()
            },
        ));
    assert_eq!(&resumed[..4], ["-p", opening, "--conversation", "conv-42"]);
    assert!(resumed.iter().all(|a| !a.contains("SECRET RESUME TASK")));

    let claude = Cli::Claude
        .provider()
        .command(&crate::cli::runcommand::RunCommand::Headless(
            &crate::cli::headless::Headless {
                prompt: "CLAUDE TASK TEXT".into(),
                model: "opus".into(),
                ..crate::cli::headless::Headless::default()
            },
        ));
    assert_eq!(&claude[..2], ["-p", "CLAUDE TASK TEXT"]);
}

#[test]
fn headless_sandbox_flag_emits_only_for_agy_when_enabled() {
    let agy_sandboxed = Cli::Agy
        .provider()
        .command(&crate::cli::runcommand::RunCommand::Headless(
            &crate::cli::headless::Headless {
                model: "gemini-4-neon".into(),
                sandbox: true,
                ..crate::cli::headless::Headless::default()
            },
        ));
    assert!(agy_sandboxed.contains(&"--sandbox".into()));

    let agy_default = Cli::Agy
        .provider()
        .command(&crate::cli::runcommand::RunCommand::Headless(
            &crate::cli::headless::Headless {
                model: "gemini-4-neon".into(),
                ..crate::cli::headless::Headless::default()
            },
        ));
    assert!(!agy_default.contains(&"--sandbox".into()));

    let claude_sandboxed =
        Cli::Claude
            .provider()
            .command(&crate::cli::runcommand::RunCommand::Headless(
                &crate::cli::headless::Headless {
                    prompt: "task".into(),
                    model: "opus".into(),
                    sandbox: true,
                    ..crate::cli::headless::Headless::default()
                },
            ));
    assert!(!claude_sandboxed.contains(&"--sandbox".into()));
}

#[test]
fn launch_sandbox_flag_emits_only_for_agy_when_enabled() {
    let agy_sandboxed = Cli::Agy.command(&Launch {
        program: "/bin/agy".into(),
        model: "gemini-4-neon".into(),
        sandbox: true,
        ..Launch::default()
    });
    assert!(agy_sandboxed.contains(&"--sandbox".into()));

    let agy_default = Cli::Agy.command(&Launch {
        program: "/bin/agy".into(),
        model: "gemini-4-neon".into(),
        ..Launch::default()
    });
    assert!(!agy_default.contains(&"--sandbox".into()));

    let claude_sandboxed = Cli::Claude.command(&Launch {
        program: "/bin/claude".into(),
        model: "opus".into(),
        sandbox: true,
        ..Launch::default()
    });
    assert!(!claude_sandboxed.contains(&"--sandbox".into()));
}

#[test]
fn an_agy_transcript_gives_its_turns_calls_and_results() {
    use super::log::SessionLog;
    use super::logwho::LogWho;

    let raw = include_str!("data/agy-transcript.jsonl");
    let entries = SessionLog::parse(Cli::Agy, raw);
    assert_eq!(entries.len(), 6);
    assert_eq!(entries[0].who, LogWho::User);
    assert_eq!(entries[0].text, "Review the file and edit it.");
    assert!(entries[0].at.is_some());

    assert_eq!(entries[1].who, LogWho::Model);
    assert_eq!(entries[1].calls.len(), 2);
    assert_eq!(entries[1].calls[0].name, "read_file");
    assert_eq!(entries[1].calls[0].input["Path"], "/work/repo/a.txt");
    assert_eq!(entries[1].calls[1].name, "run_command");
    let tokens = entries[1].tokens.as_ref().expect("planner tokens");
    assert_eq!(tokens.model, "gemini-4-neon-high");
    assert_eq!(tokens.input, 2101.0);
    assert_eq!(tokens.cache_read, 8331.0);
    assert_eq!(tokens.output, 728.0);

    assert_eq!(entries[2].who, LogWho::Result);
    assert_eq!(entries[2].results.len(), 1);
    assert_eq!(entries[2].results[0].call_id, entries[1].calls[0].id);
    assert!(!entries[2].results[0].error);
    assert!(entries[2].results[0].text.contains("alpha beta"));

    assert_eq!(entries[3].who, LogWho::Result);
    assert_eq!(entries[3].results[0].call_id, entries[1].calls[1].id);
    assert!(entries[3].results[0].error);
    assert!(entries[3].results[0].text.contains("PR Watch's guard:"));

    assert_eq!(entries[4].who, LogWho::Other);
    assert_eq!(entries[5].who, LogWho::Model);
    assert_eq!(entries[5].text, "Done reviewing a.txt.");
}

#[cfg(unix)]
#[test]
fn claude_net_uses_only_signed_in_provider_when_cli_is_unset() {
    let dir = std::env::temp_dir().join(format!("prw-claudenet-agy-only-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let state_path = dir.join("state");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&state_path).unwrap();
    let fake_agy = bin.join("agy");
    prw_types::program_file(
        &fake_agy,
        "#!/bin/sh\necho 'gemini-4-neon  Gemini 4 Neon'\n",
    );

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    crate::cli::providers::Providers::clear_cache();

    let state = StateDir::new(&state_path);
    std::fs::write(state.config(), "{}").unwrap();
    let net = crate::cli::providers::Providers::new(&state);
    let active = net.active_cli();
    let used = net.used_clis();

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    crate::cli::providers::Providers::clear_cache();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(active, Cli::Agy);
    assert_eq!(used, vec![Cli::Agy]);
}

#[test]
fn agy_usage_json_parses_groups_and_bucket_percentages() {
    let raw = r#"{"command":{"data":{"groups":[{"name":"Gemini Pro","description":"Pro pool","buckets":[{"id":"b1","name":"5-hour","window":"5h","remaining_fraction":0.75,"reset_time":"2026-12-05T10:00:00Z"}]}]}}}"#;
    let groups = super::agy::Agy::parse_usage_json(raw).expect("usage groups");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "Gemini Pro");
    assert_eq!(groups[0].buckets.len(), 1);
    assert_eq!(groups[0].buckets[0].remaining_percent(), 75.0);
    assert_eq!(groups[0].buckets[0].used_percent(), 25.0);
}

#[test]
fn default_for_returns_valid_model_and_effort_for_every_row() {
    let state = StateDir::new("/no/such/state");
    let rows = [
        "full",
        "recheck",
        "mine_first",
        "mine_recheck",
        "description",
        "conflict",
        "checks",
        "channel",
        "planning",
        "building",
        "local",
        "fix",
        "chat",
        "watch",
    ];
    for cli in Cli::ALL {
        let catalog = Models::of(cli, &state);
        for row in rows {
            let default = cli.provider().info().default_for(row);
            let (kept_model, kept_effort) = catalog.kept(default.model, default.effort);
            assert_eq!(
                kept_model, default.model,
                "{cli} {row} model {} rejected",
                default.model
            );
            assert_eq!(
                kept_effort, default.effort,
                "{cli} {row} effort {} rejected",
                default.effort
            );
        }
    }
}

#[test]
fn claude_parse_account_reads_label_and_expiry() {
    assert_eq!(
        super::claude::Claude::parse_account(
            r#"{"loggedIn":true,"email":"lena@acme.test","subscriptionType":"pro","loginExpiresAt":"2026-12-23T22:13:34.371Z"}"#
        ),
        Some(("lena@acme.test · Pro plan".to_string(), Some(1_798_064_014)))
    );
    assert_eq!(
        super::claude::Claude::parse_account(
            r#"{"loggedIn":true,"email":"lena@acme.test","subscriptionType":"pro"}"#
        ),
        Some(("lena@acme.test · Pro plan".to_string(), None))
    );
    for raw in [
        r#"{"loggedIn":true,"email":"lena@acme.test","loginExpiresAt":"soon"}"#,
        r#"{"loggedIn":true,"email":"lena@acme.test","loginExpiresAt":123}"#,
        r#"{"loggedIn":true,"email":"lena@acme.test","loginExpiresAt":null}"#,
    ] {
        assert_eq!(
            super::claude::Claude::parse_account(raw),
            Some(("lena@acme.test".to_string(), None)),
            "{raw}"
        );
    }
}

#[test]
fn login_ends_words_follow_window_and_local_zone() {
    let end = 1_798_064_014;
    let day = 86_400;
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    assert_eq!(
        super::loginends::LoginEnds::words(end, end - 7 * day),
        Some("Claude Code's sign-in ends between 20 Dec and 23 Dec".to_string())
    );
    assert_eq!(super::loginends::LoginEnds::words(end, end - 8 * day), None);
    assert_eq!(super::loginends::LoginEnds::words(end, end), None);
    assert_eq!(super::loginends::LoginEnds::words(end, end + 60), None);
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "180");
    assert_eq!(
        super::loginends::LoginEnds::words(end, end - 7 * day),
        Some("Claude Code's sign-in ends between 21 Dec and 24 Dec".to_string())
    );
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

#[test]
fn claude_parse_account_gives_a_label_of_email_and_plan() {
    assert_eq!(
        super::claude::Claude::parse_account(
            r#"{"loggedIn":true,"email":"lena@acme.test","subscriptionType":"pro"}"#
        )
        .map(|(label, _)| label),
        Some("lena@acme.test · Pro plan".to_string())
    );
    assert_eq!(
        super::claude::Claude::parse_account(
            r#"{"loggedIn":true,"email":"lena@acme.test","subscriptionType":"Max plan"}"#
        )
        .map(|(label, _)| label),
        Some("lena@acme.test · Max plan".to_string())
    );
    assert_eq!(
        super::claude::Claude::parse_account(r#"{"loggedIn":false,"email":"lena@acme.test"}"#)
            .map(|(label, _)| label),
        None
    );
    assert_eq!(
        super::claude::Claude::parse_account(r#"{"loggedIn":true}"#).map(|(label, _)| label),
        Some("Signed in".to_string())
    );
}

#[cfg(unix)]
#[test]
fn claude_login_status_caches_account_label_without_respawning() {
    let dir = std::env::temp_dir().join(format!("prw-claudenet-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let state_path = dir.join("state");
    let count_file = dir.join("count");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&state_path).unwrap();
    let fake_claude = bin.join("claude");
    prw_types::program_file(
        &fake_claude,
        &format!(
            "#!/bin/sh\necho x >> '{}'\necho '{{\"loggedIn\":true,\"email\":\"lena@acme.test\",\"subscriptionType\":\"pro\",\"loginExpiresAt\":\"2026-12-23T22:13:34.371Z\"}}'\n",
            count_file.display()
        ),
    );

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    crate::cli::providers::Providers::clear_cache();

    let state = StateDir::new(&state_path);
    std::fs::write(state.config(), "{}").unwrap();
    let net = crate::cli::providers::Providers::new(&state);
    let first = net.login_for(Cli::Claude).known.unwrap();
    let second = net.login_for(Cli::Claude).known.unwrap();
    let runs_before_clear = std::fs::read_to_string(&count_file)
        .unwrap()
        .lines()
        .count();

    crate::cli::providers::Providers::clear_cache();
    let third = net.login_for(Cli::Claude).known.unwrap();
    let runs_after_clear = std::fs::read_to_string(&count_file)
        .unwrap()
        .lines()
        .count();

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    crate::cli::providers::Providers::clear_cache();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(
        first,
        super::loginstatus::LoginStatus::SignedIn(
            "lena@acme.test · Pro plan".to_string(),
            Some(1_798_064_014)
        )
    );
    assert_eq!(
        second,
        super::loginstatus::LoginStatus::SignedIn(
            "lena@acme.test · Pro plan".to_string(),
            Some(1_798_064_014)
        )
    );
    assert_eq!(
        third,
        super::loginstatus::LoginStatus::SignedIn(
            "lena@acme.test · Pro plan".to_string(),
            Some(1_798_064_014)
        )
    );
    assert_eq!(runs_before_clear, 1);
    assert_eq!(runs_after_clear, 2);
}

#[cfg(unix)]
#[test]
fn agy_login_status_has_no_expiry() {
    let dir = std::env::temp_dir().join(format!("prw-agy-login-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let state_path = dir.join("state");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&state_path).unwrap();
    let fake_agy = bin.join("agy");
    prw_types::program_file(&fake_agy, "#!/bin/sh\necho 'model-a'\n");

    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    crate::cli::providers::Providers::clear_cache();

    let state = StateDir::new(&state_path);
    let status = Cli::Agy.provider().login_status(&state);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        status,
        super::loginstatus::LoginStatus::SignedIn("Signed in".to_string(), None)
    );
}

#[cfg(unix)]
#[test]
fn claude_expiring_soon_does_not_hold_sessions() {
    let dir = std::env::temp_dir().join(format!("prw-claude-exp-hold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let state_path = dir.join("state");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&state_path).unwrap();
    let fake_claude = bin.join("claude");
    prw_types::program_file(
        &fake_claude,
        "#!/bin/sh\necho '{\"loggedIn\":true,\"email\":\"lena@acme.test\",\"loginExpiresAt\":\"2026-12-23T22:13:34.371Z\"}'\n",
    );

    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    crate::cli::providers::Providers::clear_cache();

    let state = StateDir::new(&state_path);
    std::fs::write(state.config(), "{}").unwrap();
    let net = crate::cli::providers::Providers::new(&state);
    assert!(net.login_state_for(Cli::Claude).is_none());
    assert_eq!(net.active_cli(), Cli::Claude);
    let settings = Settings::of(&state);
    assert_eq!(
        Cli::default_for(&settings, &|cli| net.standing_for(cli)),
        Cli::Claude
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn no_state() -> StateDir {
    StateDir::new("/no/such/state")
}

#[test]
fn source_words_setting_antigravity_gives_antigravity() {
    let settings = Settings::from(json!({"sessions": {"cli": "agy"}}));
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &|_| Standing::In,
        &|_, pick| pick,
    );
    assert_eq!(words.label, "Sessions: Antigravity");
}

#[test]
fn source_words_setting_claude_gives_claude_code() {
    let settings = Settings::from(json!({"sessions": {"cli": "claude"}}));
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &|_| Standing::In,
        &|_, pick| pick,
    );
    assert_eq!(words.label, "Sessions: Claude Code");
}

#[test]
fn source_words_only_antigravity_signed_in_gives_antigravity() {
    let settings = Settings::from(json!({}));
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &only(Cli::Agy),
        &|_, pick| pick,
    );
    assert_eq!(words.label, "Sessions: Antigravity");
}

#[test]
fn source_words_no_setting_both_signed_in_gives_claude_code() {
    let settings = Settings::from(json!({}));
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &|_| Standing::In,
        &|_, pick| pick,
    );
    assert_eq!(words.label, "Sessions: Claude Code");
}

#[test]
fn source_words_rule_to_other_cli_shows_both_with_default_first() {
    let settings = Settings::from(json!({
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"session": "review", "cli": "agy", "model": "gemini-4-neon"}
            ]
        }
    }));
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &|_| Standing::In,
        &|_, pick| pick,
    );
    assert_eq!(words.label, "Sessions: Claude Code + Antigravity");
}

#[test]
fn source_words_rule_to_signed_out_cli_keeps_default_alone() {
    let settings = Settings::from(json!({
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"session": "review", "cli": "agy"}
            ]
        }
    }));
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &only(Cli::Claude),
        &|_, pick| pick,
    );
    assert_eq!(words.label, "Sessions: Claude Code");
}

#[test]
fn source_words_hover_lists_each_started_kind_with_cli_and_model() {
    let settings = Settings::from(json!({
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"session": "review", "cli": "agy", "model": "gemini-4-neon"}
            ]
        }
    }));
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &|_| Standing::In,
        &|_, pick| pick,
    );
    assert_eq!(words.hover.len(), Kind::STARTED.len());
    assert!(
        words
            .hover
            .contains(&"Review: Antigravity, gemini-4-neon, high".to_string()),
        "{:?}",
        words.hover
    );
    assert!(
        words
            .hover
            .contains(&"Fix: Claude Code, sonnet, high".to_string()),
        "{:?}",
        words.hover
    );
}

#[test]
fn source_words_hover_shows_the_config_row_of_a_kind() {
    let settings = Settings::from(json!({
        "sessions": {"cli": "claude"},
        "auto_review": {"models": {"claude": {"building": {"model": "opus", "effort": "medium"}}}}
    }));
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &|_| Standing::In,
        &|_, pick| pick,
    );
    assert!(
        words
            .hover
            .contains(&"Build: Claude Code, opus, medium".to_string()),
        "{:?}",
        words.hover
    );
}

#[test]
fn source_words_hover_shows_the_provider_default_without_a_config_row() {
    let settings = Settings::from(json!({"sessions": {"cli": "claude"}}));
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &|_| Standing::In,
        &|_, pick| pick,
    );
    let default = Cli::Claude.provider().info().default_for("watch");
    let expected = format!("Watch: Claude Code, {}, {}", default.model, default.effort);
    assert!(words.hover.contains(&expected), "{:?}", words.hover);
}

#[test]
fn source_words_name_the_cli_a_start_falls_back_to_with_its_model_and_effort() {
    let settings = Settings::from(json!({"sessions": {"cli": "claude"}}));
    let fall_back = |_: Kind, pick: Pick| Pick {
        cli: pick.cli.other(),
        ..Pick::plain(pick.cli)
    };
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &|_| Standing::In,
        &fall_back,
    );
    assert_eq!(words.label, "Sessions: Antigravity");
    let default = Cli::Agy.provider().info().default_for("watch");
    let expected = format!("Watch: Antigravity, {}, {}", default.model, default.effort);
    assert!(words.hover.contains(&expected), "{:?}", words.hover);
}

#[test]
fn source_words_line_with_no_model_says_default_model() {
    let line = crate::cli::sourcewords::SourceWords::line(Kind::Fix, Cli::Claude, "", "");
    assert_eq!(line, "Fix: Claude Code, default model");
}

#[test]
fn source_words_hover_matches_the_config_answer_for_every_kind() {
    let rows: serde_json::Map<String, serde_json::Value> = Kind::STARTED
        .into_iter()
        .zip(
            ["low", "medium", "high", "xhigh", "max"]
                .into_iter()
                .cycle(),
        )
        .map(|(kind, effort)| {
            let entry = json!({"model": "haiku", "effort": effort});
            (kind.model_row().to_string(), entry)
        })
        .collect();
    let settings = Settings::from(json!({
        "sessions": {"cli": "claude"},
        "auto_review": {"models": {"claude": rows}}
    }));
    let words = crate::cli::sourcewords::SourceWords::resolve(
        &no_state(),
        &settings,
        &|_| Standing::In,
        &|_, pick| pick,
    );
    for (kind, line) in Kind::STARTED.into_iter().zip(&words.hover) {
        let saved = settings.model_of(Cli::Claude, kind.model_row());
        assert_eq!(
            line,
            &format!(
                "{}: Claude Code, {}, {}",
                kind.label(),
                saved.name,
                saved.effort
            )
        );
    }
}

#[test]
fn agy_session_defaults_use_neon_and_hydrogen_not_carbon() {
    let info = Cli::Agy.provider().info();
    let expected = [
        ("full", "gemini-4-neon", "high"),
        ("mine_first", "gemini-4-neon", "high"),
        ("planning", "gemini-4-neon", "high"),
        ("building", "gemini-pro-orchestrator-neon", "high"),
        ("description", "gemini-4-hydrogen", "low"),
        ("watch", "gemini-4-hydrogen", "low"),
        ("checks", "gemini-4-neon", "medium"),
        ("fix", "gemini-4-neon", "medium"),
        ("chat", "gemini-4-neon", "medium"),
        ("recheck", "gemini-4-neon", "medium"),
        ("mine_recheck", "gemini-4-neon", "medium"),
        ("conflict", "gemini-4-neon", "medium"),
        ("channel", "gemini-4-neon", "medium"),
        ("local", "gemini-4-neon", "medium"),
    ];
    for (row, model, effort) in expected {
        let default = info.default_for(row);
        assert_ne!(
            default.model, "gemini-4-carbon",
            "{row} must not default to gemini-4-carbon"
        );
        assert_eq!(default.model, model, "{row} model");
        assert_eq!(default.effort, effort, "{row} effort");
    }
}

#[test]
fn env_marks_include_inherited_antigravity_vars() {
    let required = [
        "ANTIGRAVITY_LS_ADDRESS",
        "ANTIGRAVITY_CSRF_TOKEN",
        "ANTIGRAVITY_CONVERSATION_ID",
        "ANTIGRAVITY_TRAJECTORY_ID",
        "ANTIGRAVITY_PROJECT_ID",
        "ANTIGRAVITY_SOURCE_METADATA",
        "ANTIGRAVITY_LS_VERSION",
        "ANTIGRAVITY_AGENT",
        "ANTIGRAVITY_AGENTAPI_EXE",
        "ANTIGRAVITY_APP_DATA_DIR",
    ];
    for key in required {
        assert!(
            crate::session::env::MARKS.contains(&key),
            "MARKS must strip {key}"
        );
    }
    let saved: Vec<(&str, Option<std::ffi::OsString>)> = required
        .iter()
        .map(|&key| (key, std::env::var_os(key)))
        .collect();
    for key in required {
        std::env::set_var(key, "inherited");
    }
    crate::session::env::clear_marks();
    let remaining: Vec<&str> = required
        .iter()
        .copied()
        .filter(|key| std::env::var_os(key).is_some())
        .collect();
    for (key, value) in saved {
        match value {
            Some(v) => std::env::set_var(key, v),
            None => std::env::remove_var(key),
        }
    }
    assert!(
        remaining.is_empty(),
        "clear_marks must remove {remaining:?}"
    );
}

#[test]
fn an_agy_start_carries_only_the_opening_line_and_claude_its_prompt() {
    let start = |resume: bool| Launch {
        program: "/bin/cli".into(),
        resume,
        conversation: "conv-1".parse().ok(),
        prompt: "Fix the findings of orders#167.".into(),
        ..Launch::default()
    };
    for resume in [false, true] {
        let command = Cli::Agy.command(&start(resume));
        assert!(command.iter().all(|word| !word.contains("orders#167")));
        let at = command.iter().position(|word| word == "-i").unwrap();
        assert!(command[at + 1].starts_with("Your task comes in the next message."));
        assert_eq!(command.len(), at + 2);
    }
    let wordless = Launch {
        prompt: String::new(),
        ..start(false)
    };
    assert!(!Cli::Agy.command(&wordless).contains(&"-i".into()));
    assert!(Cli::Claude
        .command(&start(false))
        .contains(&"Fix the findings of orders#167.".into()));
}

#[test]
fn an_agy_transcript_hides_the_opening_line_and_its_empty_answer() {
    use super::log::SessionLog;

    let step = |index: u32, kind: &str, content: &str| json!({"step_index": index, "type": kind, "status": "DONE", "content": content});
    let opening = format!(
        "<USER_REQUEST>\n{}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nx\n</ADDITIONAL_METADATA>",
        "Your task comes in the next message. Use no tool before it. If no message follows, answer \"ready\" and stop."
    );
    let texts = |steps: &[Value]| -> Vec<String> {
        let raw: Vec<String> = steps.iter().map(Value::to_string).collect();
        SessionLog::parse(Cli::Agy, &raw.join("\n"))
            .into_iter()
            .map(|entry| entry.text)
            .filter(|text| !text.is_empty())
            .collect()
    };
    let deaf_then_heard = [
        step(0, "USER_INPUT", &opening),
        step(1, "PLANNER_RESPONSE", "ready"),
        step(2, "USER_INPUT", &opening),
        step(
            3,
            "USER_INPUT",
            "<USER_REQUEST>\nReview it.\n</USER_REQUEST>",
        ),
        step(4, "PLANNER_RESPONSE", "Reviewed."),
    ];
    assert_eq!(texts(&deaf_then_heard), ["Review it.", "Reviewed."]);

    let mut worked = step(1, "PLANNER_RESPONSE", "");
    worked["tool_calls"] = json!([{"name": "run_command", "args": {"CommandLine": "ls"}}]);
    worked["content"] = json!("I looked around.");
    assert_eq!(
        texts(&[step(0, "USER_INPUT", &opening), worked]),
        ["I looked around."]
    );
}

fn claude_projects(name: &str, folders: &[&str]) -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!("prw-claude-find-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for folder in folders {
        std::fs::create_dir_all(home.join("projects").join(folder)).unwrap();
    }
    std::env::set_var("CLAUDE_CONFIG_DIR", &home);
    home
}

#[test]
fn the_search_for_a_log_stops_at_the_folder_that_holds_the_last_missing_one() {
    use super::log::SessionLog;

    let home = claude_projects("stops", &["one", "two"]);
    for folder in ["one", "two"] {
        std::fs::write(home.join("projects").join(folder).join("abc.jsonl"), "{}\n").unwrap();
    }
    let id: prw_types::conversationid::ConversationId = "abc".parse().unwrap();
    let before = SessionLog::folders_opened();
    let found = SessionLog::claude_by_ids(&[&id]);
    assert_eq!(found.len(), 1);
    assert_eq!(SessionLog::folders_opened(), before + 1);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn the_search_for_no_log_opens_no_folder() {
    use super::log::SessionLog;

    let home = claude_projects("none", &["one"]);
    let (listed, opened) = (SessionLog::folders_listed(), SessionLog::folders_opened());
    assert!(SessionLog::claude_by_ids(&[]).is_empty());
    assert_eq!(SessionLog::folders_listed(), listed);
    assert_eq!(SessionLog::folders_opened(), opened);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn claude_allows_mcp_and_agy_does_not() {
    assert!(Cli::Claude.provider().info().guard_allows_mcp());
    assert!(!Cli::Agy.provider().info().guard_allows_mcp());
}

#[test]
fn guard_reply_emits_allow_for_allowed_heavy_and_lent_and_silent_for_plain() {
    use crate::cli::guardverdict::GuardVerdict;

    let claude = Cli::Claude.provider();
    for verdict in [GuardVerdict::Allow, GuardVerdict::Heavy("/tmp".into())] {
        let reply = claude.guard_reply(Ok(Ok(verdict)));
        assert_eq!(reply.code, 0);
        assert!(reply.stderr.is_none());
        let parsed: Value = serde_json::from_str(reply.stdout.as_deref().unwrap()).unwrap();
        assert_eq!(parsed["hookSpecificOutput"]["permissionDecision"], "allow");
        assert_eq!(
            parsed["hookSpecificOutput"]["permissionDecisionReason"],
            "passed PR Watch's guard"
        );
    }

    let lent = claude.guard_reply(Ok(Ok(GuardVerdict::Lent)));
    assert_eq!(lent.code, 0);
    let lent_json: Value = serde_json::from_str(lent.stdout.as_deref().unwrap()).unwrap();
    assert_eq!(
        lent_json["hookSpecificOutput"]["permissionDecision"],
        "allow"
    );
    assert_eq!(
        lent_json["hookSpecificOutput"]["permissionDecisionReason"],
        "lent by a handed change"
    );

    let plain = claude.guard_reply(Ok(Ok(GuardVerdict::Plain)));
    assert_eq!(plain.code, 0);
    assert!(plain.stdout.is_none());
    assert!(plain.stderr.is_none());

    for denied in [
        Ok(Ok(GuardVerdict::Deny("no".into()))),
        Ok(Err("bad".into())),
        Err(()),
    ] {
        let reply = claude.guard_reply(denied);
        assert_eq!(reply.code, 2);
        assert!(reply.stdout.is_none());
        assert!(reply.stderr.is_some());
    }

    let agy = Cli::Agy.provider();
    for verdict in [
        GuardVerdict::Allow,
        GuardVerdict::Heavy("/tmp".into()),
        GuardVerdict::Lent,
        GuardVerdict::Plain,
    ] {
        let reply = agy.guard_reply(Ok(Ok(verdict)));
        assert_eq!(reply.code, 0);
        assert_eq!(
            serde_json::from_str::<Value>(reply.stdout.as_deref().unwrap()).unwrap(),
            json!({"decision": "allow"})
        );
    }
    for denied in [
        Ok(Ok(GuardVerdict::Deny("no".into()))),
        Ok(Err("bad".into())),
        Err(()),
    ] {
        let reply = agy.guard_reply(denied);
        assert_eq!(reply.code, 0);
        assert_eq!(
            serde_json::from_str::<Value>(reply.stdout.as_deref().unwrap()).unwrap()["decision"],
            "deny"
        );
    }
}

fn user_line(text: &str) -> String {
    json!({"type": "user", "message": {"content": text}, "timestamp": "2026-12-01T10:00:00Z"})
        .to_string()
}

fn tail_texts(name: &str, lines: &[String], limit: u64) -> Option<Vec<String>> {
    use super::log::SessionLog;

    let dir = std::env::temp_dir().join(format!("prw-tail-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("log.jsonl");
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    let tail = SessionLog::at(Cli::Claude, &path).tail_entries(limit);
    std::fs::remove_dir_all(&dir).unwrap();
    tail.map(|entries| entries.into_iter().map(|entry| entry.text).collect())
}

#[test]
fn a_last_line_longer_than_the_tail_is_still_read_whole() {
    let said = format!("you've hit your limit {}", "x".repeat(80 * 1024));
    let lines = [user_line("first"), user_line(&said)];
    let texts = tail_texts("long-last", &lines, 64 * 1024).expect("known");
    assert_eq!(texts.last(), Some(&said));
}

#[test]
fn a_last_line_longer_than_the_cap_is_not_known() {
    let lines = [user_line("first"), user_line(&"x".repeat(5 * 1024 * 1024))];
    assert_eq!(tail_texts("over-cap", &lines, 64 * 1024), None);
}

#[test]
fn a_file_shorter_than_the_tail_keeps_every_line() {
    let lines = [user_line("one"), user_line("two"), user_line("three")];
    let texts = tail_texts("short", &lines, 64 * 1024).expect("known");
    assert_eq!(texts, ["one", "two", "three"]);
}

#[test]
fn a_tail_that_starts_inside_a_line_drops_that_line_and_keeps_the_rest() {
    let lines = [
        user_line(&"a".repeat(300)),
        user_line("middle"),
        user_line("last"),
    ];
    let limit = (user_line("middle").len() + user_line("last").len() + 10) as u64;
    let texts = tail_texts("mid-line", &lines, limit).expect("known");
    assert_eq!(texts, ["middle", "last"]);
}

#[test]
fn claude_finds_a_conversation_kept_under_another_project_by_its_id() {
    let home = claude_projects("elsewhere", &["-old-folder"]);
    std::fs::write(home.join("projects/-old-folder/abc.jsonl"), "{}\n").unwrap();
    let id: prw_types::conversationid::ConversationId = "abc".parse().unwrap();
    let found = Cli::Claude.conversation_log(std::path::Path::new("/new/folder"), &id);
    assert_eq!(found, Some(home.join("projects/-old-folder/abc.jsonl")));
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn claude_prefers_the_log_under_the_folders_own_project() {
    let home = claude_projects("own", &["-new-folder", "-old-folder"]);
    for folder in ["-new-folder", "-old-folder"] {
        std::fs::write(home.join("projects").join(folder).join("abc.jsonl"), "{}\n").unwrap();
    }
    let id: prw_types::conversationid::ConversationId = "abc".parse().unwrap();
    let found = Cli::Claude.conversation_log(std::path::Path::new("/new/folder"), &id);
    assert_eq!(found, Some(home.join("projects/-new-folder/abc.jsonl")));
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn claude_has_no_log_for_a_conversation_kept_nowhere() {
    let home = claude_projects("nowhere", &["-old-folder"]);
    let id: prw_types::conversationid::ConversationId = "abc".parse().unwrap();
    assert_eq!(
        Cli::Claude.conversation_log(std::path::Path::new("/new/folder"), &id),
        None
    );
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn agy_usage_json_without_a_remaining_number_is_an_error() {
    let raw = r#"{"command":{"data":{"groups":[{"name":"Gemini Pro","description":"","buckets":[{"id":"b1","name":"5-hour","window":"5h","reset_time":"2026-12-05T10:00:00Z"}]}]}}}"#;
    assert!(super::agy::Agy::parse_usage_json(raw).is_err());
}

#[test]
fn claude_own_temp_root_for_matches_every_system_and_override() {
    use std::path::Path;

    use prw_types::System;

    use crate::cli::claude::Claude;

    let tmp = Path::new("/var/folders/xx/T");
    assert_eq!(
        Claude::own_temp_root_for(System::Mac, 502, tmp, None),
        Path::new("/tmp/claude-502")
    );
    assert_eq!(
        Claude::own_temp_root_for(System::Linux, 1000, Path::new("/tmp"), None),
        Path::new("/tmp/claude-1000")
    );
    assert_eq!(
        Claude::own_temp_root_for(System::Linux, 1000, Path::new("/var/tmp/custom"), None),
        Path::new("/var/tmp/custom/claude-1000")
    );
    let win_temp = Path::new(r"C:\Users\a\AppData\Local\Temp");
    assert_eq!(
        Claude::own_temp_root_for(System::Windows, 0, win_temp, None),
        win_temp.join("claude")
    );
    let override_unix = Path::new("/opt/claude-tmp");
    assert_eq!(
        Claude::own_temp_root_for(System::Mac, 502, tmp, Some(override_unix)),
        Path::new("/opt/claude-tmp/claude-502")
    );
    assert_eq!(
        Claude::own_temp_root_for(System::Linux, 1000, Path::new("/tmp"), Some(override_unix)),
        Path::new("/opt/claude-tmp/claude-1000")
    );
    let override_win = Path::new(r"D:\Temp");
    assert_eq!(
        Claude::own_temp_root_for(System::Windows, 0, win_temp, Some(override_win)),
        override_win.join("claude")
    );
}

#[test]
fn a_path_given_through_a_link_is_under_the_temp_root() {
    use std::path::{Path, PathBuf};

    use prw_types::System;

    use crate::cli::claude::Claude;

    let mac_links = |path: &Path| match path.to_string_lossy().strip_prefix("/tmp") {
        Some(rest) => PathBuf::from(format!("/private/tmp{rest}")),
        None => path.to_path_buf(),
    };
    let mac_temp = Path::new("/private/var/folders/xy/T");
    let under = |path: &str| {
        Claude::under_temp_root_on(System::Mac, Path::new(path), None, mac_temp, mac_links)
    };
    let parts: Vec<String> = ["-proj", "s1", "scratchpad", "a.md"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        under("/private/tmp/claude-1000/-proj/s1/scratchpad/a.md"),
        Some(parts.clone())
    );
    assert_eq!(
        under("/tmp/claude-1000/-proj/s1/scratchpad/a.md"),
        Some(parts)
    );
    assert_eq!(under("/private/var/other/claude-1000/a.md"), None);
}

#[test]
fn a_claude_folder_under_claudes_own_temp_folder_is_under_the_temp_root() {
    use std::path::Path;

    use prw_types::System;

    use crate::cli::claude::Claude;

    let own_tmpdir = Path::new("/var/tmp/runner");
    let under = |path: &str| {
        Claude::under_temp_root_on(
            System::Linux,
            Path::new(path),
            Some(own_tmpdir),
            Path::new("/tmp"),
            Path::to_path_buf,
        )
    };
    assert!(under("/var/tmp/runner/claude-1000/-proj/s2/scratchpad/a.md").is_some());
    assert!(under("/var/tmp/runner/other.txt").is_none());
}

#[test]
fn claude_under_temp_root_guards_linux_tmpdir_and_windows_roots() {
    use std::path::Path;

    use prw_types::conversationid::ConversationId;
    use prw_types::System;

    use crate::cli::claude::Claude;

    let s1: ConversationId = "s1".parse().unwrap();
    let under = |system: System, path: &Path, temp_dir: &Path| {
        Claude::under_temp_root_on(system, path, None, temp_dir, Path::to_path_buf)
    };
    let scratchpad_of_s1 = |system: System, path: &Path, temp_dir: &Path| {
        under(system, path, temp_dir)
            .is_some_and(|parts| Claude::is_session_folder(system, &parts, &s1, "scratchpad"))
    };
    let linux_tmpdir = Path::new("/var/tmp/runner");
    let own_linux = Path::new("/var/tmp/runner/claude-1000/-proj/s1/scratchpad/a.md");
    let sib_linux = Path::new("/var/tmp/runner/claude-1000/-proj/s2/scratchpad/a.md");
    let beside_linux = Path::new("/var/tmp/runner/other.txt");
    assert!(under(System::Linux, sib_linux, linux_tmpdir).is_some());
    assert!(!scratchpad_of_s1(System::Linux, sib_linux, linux_tmpdir));
    assert!(scratchpad_of_s1(System::Linux, own_linux, linux_tmpdir));
    assert!(under(System::Linux, beside_linux, linux_tmpdir).is_none());

    let win_tmp = Path::new(r"C:\Users\a\AppData\Local\Temp");
    for sib in [
        r"C:\Users\a\AppData\Local\Temp\claude\-proj\s2\scratchpad\a.md",
        "C:/Users/a/AppData/Local/Temp/claude/-proj/s2/scratchpad/a.md",
        r"c:\USERS\A\appdata\local\temp\CLAUDE\-proj\s2\scratchpad\a.md",
    ] {
        let p = Path::new(sib);
        assert!(under(System::Windows, p, win_tmp).is_some(), "{sib}");
        assert!(!scratchpad_of_s1(System::Windows, p, win_tmp), "{sib}");
    }
    let own_win = Path::new(r"c:\USERS\A\appdata\local\temp\CLAUDE\-proj\S1\scratchpad\a.md");
    assert!(scratchpad_of_s1(System::Windows, own_win, win_tmp));
    assert!(under(
        System::Windows,
        Path::new(r"C:\Users\a\AppData\Local\Temp\plain.txt"),
        win_tmp
    )
    .is_none());
}

#[test]
fn claude_slug_strips_verbatim_prefix_and_mac_scratchpad_uses_tmp() {
    use std::path::Path;

    use crate::cli::claude::Claude;

    assert_eq!(Claude::slug(Path::new(r"\\?\C:\Users\a\x")), "C--Users-a-x");
    assert_eq!(Claude::slug(Path::new(r"C:\Users\a\x")), "C--Users-a-x");
    if cfg!(target_os = "macos") {
        let pad = Cli::Claude
            .provider()
            .scratchpad_folder(Path::new("/tmp/proj"), "s1".parse().ok())
            .unwrap();
        let text = pad.to_string_lossy();
        assert!(
            text.starts_with("/tmp/claude-") || text.starts_with("/private/tmp/claude-"),
            "{text}"
        );
        assert!(
            !pad.starts_with(std::env::temp_dir().join("claude")),
            "{text}"
        );
    }
}

#[test]
fn agy_conversation_binds_folder_and_claude_does_not() {
    assert!(Cli::Agy.provider().info().conversation_binds_folder());
    assert!(!Cli::Claude.provider().info().conversation_binds_folder());
}

#[test]
fn agy_tools_extract_search_directory_and_fail_closed_when_path_is_missing() {
    use crate::cli::call::Call;
    use crate::cli::tools::Tools;

    let search = Tools::parse(
        Cli::Agy,
        &json!({
            "cwd": "/work/repo",
            "toolCall": {
                "name": "grep_search",
                "args": {"Query": "secret", "SearchDirectory": "/etc"}
            }
        }),
    );
    assert_eq!(search.call, Call::Read("/etc".into()));

    let find = Tools::parse(
        Cli::Agy,
        &json!({
            "cwd": "/work/repo",
            "toolCall": {
                "name": "find_by_name",
                "args": {"Pattern": "*", "SearchDirectory": "/etc/ssl"}
            }
        }),
    );
    assert_eq!(find.call, Call::Read("/etc/ssl".into()));

    for tool in [
        "read_file",
        "view_file",
        "list_dir",
        "grep_search",
        "find_by_name",
    ] {
        let missing = Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {"name": tool, "args": {"Query": "x"}}
            }),
        );
        assert_eq!(missing.call, Call::Read(String::new()), "{tool}");
    }

    for tool in ["write_file", "edit_file"] {
        let missing = Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {"name": tool, "args": {}}
            }),
        );
        assert_eq!(missing.call, Call::Write(String::new()), "{tool}");
    }
}

#[test]
fn agy_folder_log_requires_matching_existing_workspace_while_conversation_log_still_reads() {
    let dir = fresh_dir("prw-agy-folder-log");
    let home = dir.join("home");
    let folder_a = dir.join("work-a");
    let folder_b = dir.join("work-b");
    let spaced = dir.join("my folder");
    std::fs::create_dir_all(&folder_a).unwrap();
    std::fs::create_dir_all(&folder_b).unwrap();
    std::fs::create_dir_all(&spaced).unwrap();

    let agy_dir = home.join(".gemini/antigravity-cli");
    for conv in ["conv-a", "conv-spaced", "conv-empty"] {
        let logs = agy_dir
            .join("brain")
            .join(conv)
            .join(".system_generated/logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("transcript_full.jsonl"), "{}\n").unwrap();
    }

    let db_path = agy_dir.join("conversation_summaries.db");
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    conn.prepare(
        "CREATE TABLE conversation_summaries (conversation_id TEXT PRIMARY KEY, workspace_uris TEXT NOT NULL)",
    )
    .unwrap()
    .execute([])
    .unwrap();
    let uri_a = prw_types::hostpath::HostPath::to_file_uri(
        prw_types::System::current(),
        &folder_a.to_string_lossy(),
    );
    let uri_spaced = prw_types::hostpath::HostPath::to_file_uri(
        prw_types::System::current(),
        &spaced.to_string_lossy(),
    )
    .replace(' ', "%20");
    let mut insert = conn
        .prepare(
            "INSERT INTO conversation_summaries (conversation_id, workspace_uris) VALUES (?1, ?2)",
        )
        .unwrap();
    insert
        .execute(["conv-a", &json!([uri_a, "file:///extra/dir"]).to_string()])
        .unwrap();
    insert
        .execute(["conv-spaced", &json!([uri_spaced]).to_string()])
        .unwrap();
    insert.execute(["conv-empty", "[]"]).unwrap();
    drop(insert);
    drop(conn);

    let prev_home = std::env::var_os("HOME");
    std::env::set_var("HOME", &home);

    let id_a: prw_types::conversationid::ConversationId = "conv-a".parse().unwrap();
    let id_spaced: prw_types::conversationid::ConversationId = "conv-spaced".parse().unwrap();
    let id_empty: prw_types::conversationid::ConversationId = "conv-empty".parse().unwrap();
    let expected_a = agy_dir.join("brain/conv-a/.system_generated/logs/transcript_full.jsonl");

    assert_eq!(
        Cli::Agy.folder_log(&folder_a, &id_a),
        Some(expected_a.clone())
    );
    assert_eq!(Cli::Agy.folder_log(&folder_b, &id_a), None);
    assert_eq!(
        Cli::Agy.conversation_log(&folder_b, &id_a),
        Some(expected_a.clone())
    );
    assert!(Cli::Agy.folder_log(&spaced, &id_spaced).is_some());
    assert_eq!(Cli::Agy.folder_log(&folder_a, &id_empty), None);

    std::fs::remove_dir_all(&folder_a).unwrap();
    assert_eq!(Cli::Agy.folder_log(&folder_a, &id_a), None);
    assert_eq!(
        Cli::Agy.conversation_log(&folder_a, &id_a),
        Some(expected_a)
    );

    match prev_home {
        Some(v) => std::env::set_var("HOME", v),
        None => std::env::remove_var("HOME"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn orchestrator_flags_resolve_live_agy_display_names_custom_executor_and_clamp_effort() {
    let raw = "\
gemini-4-neon-high            Gemini Neon (High)
gemini-4-neon-xhigh           Gemini Neon (XHigh)
gemini-4-neon-medium          Gemini Neon (Medium)
gemini-4-neon-low             Gemini Neon (Low)
gemini-4-carbon-high          Gemini Carbon (High)
gemini-4-carbon-medium        Gemini Carbon (Medium)
gemini-4-carbon-low           Gemini Carbon (Low)
gemini-helium-high            Gemini Helium (High)
gemini-helium-xhigh           Gemini Helium (XHigh)
gemini-helium-medium          Gemini Helium (Medium)
gemini-helium-low             Gemini Helium (Low)
gemini-4-hydrogen-high        Gemini Hydrogen (High)
gemini-4-hydrogen-xhigh       Gemini Hydrogen (XHigh)
gemini-4-hydrogen-medium      Gemini Hydrogen (Medium)
gemini-4-hydrogen-low         Gemini Hydrogen (Low)
gemini-pro-orchestrator-neon  Orchestrator (Neon)
gemini-pro-orchestrator       Orchestrator (Carbon)
claude-opus-5-5-low           Claude Opus 5.5 (Low)
claude-opus-5-5-medium        Claude Opus 5.5 (Medium)
claude-opus-5-5-high          Claude Opus 5.5 (High)
";
    let models = Models::from_models(Models::parse_agy(raw));

    let choices = models.executor_choices();
    assert!(choices
        .iter()
        .any(|(id, name)| id == "gemini-helium" && name == "Gemini Helium"));
    assert!(choices
        .iter()
        .any(|(id, name)| id == "claude-opus-5-5" && name == "Claude Opus 5.5"));
    assert!(!choices.iter().any(|(id, _)| Models::is_orchestrator(id)));

    let helium = models.flags("gemini-pro-orchestrator-neon", "high", "gemini-helium");
    assert_eq!(helium.model, "gemini-pro-orchestrator-neon");
    assert_eq!(helium.effort, "");
    assert_eq!(
        helium.orchestrator,
        Some(json!({
            "planner": "Gemini Neon (High)",
            "executor": "Gemini Helium (High)",
        }))
    );

    let clamped = models.flags("gemini-pro-orchestrator-neon", "xhigh", "claude-opus-5-5");
    assert_eq!(
        clamped.orchestrator,
        Some(json!({
            "planner": "Gemini Neon (XHigh)",
            "executor": "Claude Opus 5.5 (High)",
        }))
    );

    for fallback_exec in ["", "unknown-model", "gemini-pro-orchestrator"] {
        let defaulted = models.flags("gemini-pro-orchestrator", "medium", fallback_exec);
        assert_eq!(
            defaulted.orchestrator,
            Some(json!({
                "planner": "Gemini Carbon (Medium)",
                "executor": "Gemini Hydrogen (Medium)",
            })),
            "executor={fallback_exec}"
        );
    }
}

#[test]
fn pick_runs_on_reads_row_executor_overrides_from_rule_and_clears_for_non_orchestrator() {
    let state = no_state();
    let settings = Settings::from(json!({
        "sessions": {
            "cli": "agy",
            "provider_rules": [
                {
                    "session": "build",
                    "cli": "agy",
                    "model": "gemini-pro-orchestrator-neon",
                    "effort": "xhigh",
                    "executor": "gemini-helium"
                },
                {
                    "session": "plan",
                    "cli": "agy",
                    "model": "gemini-4-neon",
                    "effort": "high",
                    "executor": "gemini-helium"
                }
            ]
        },
        "auto_review": {
            "models": {
                "agy": {
                    "building": {
                        "model": "gemini-pro-orchestrator-neon",
                        "effort": "high",
                        "executor": "claude-opus-5-5"
                    },
                    "full": {
                        "model": "gemini-4-neon",
                        "effort": "high",
                        "executor": "gemini-helium"
                    }
                }
            }
        }
    }));

    let from_row = Pick::plain(Cli::Agy).runs_on(&settings, &state, "building");
    assert_eq!(from_row.name, "gemini-pro-orchestrator-neon");
    assert_eq!(from_row.effort, "high");
    assert_eq!(from_row.executor, "claude-opus-5-5");

    let from_rule = Pick::of(&settings, Kind::Build).runs_on(&settings, &state, "building");
    assert_eq!(from_rule.name, "gemini-pro-orchestrator-neon");
    assert_eq!(from_rule.effort, "xhigh");
    assert_eq!(from_rule.executor, "gemini-helium");

    let non_orch_row = Pick::plain(Cli::Agy).runs_on(&settings, &state, "full");
    assert_eq!(non_orch_row.name, "gemini-4-neon");
    assert_eq!(non_orch_row.executor, "");

    let non_orch_rule = Pick::of(&settings, Kind::Plan).runs_on(&settings, &state, "planning");
    assert_eq!(non_orch_rule.name, "gemini-4-neon");
    assert_eq!(non_orch_rule.executor, "");
}

#[test]
fn claude_and_agy_fallback_candidates_cover_linux_and_windows_paths() {
    use crate::cli::agy::Agy;
    use crate::cli::claude::Claude;
    use crate::programs::{LookupEnv, LookupOs};

    let linux = LookupEnv {
        os: LookupOs::Linux,
        home: Some(Path::new("/home/ann")),
        appdata: None,
        local_appdata: None,
    };
    let linux_claude = Claude::fallback_candidates(&linux);
    assert!(linux_claude.contains(&PathBuf::from("/home/ann/.local/bin/claude")));
    assert!(linux_claude.contains(&PathBuf::from("/home/ann/.claude/local/claude")));
    assert!(linux_claude.contains(&PathBuf::from("/home/ann/.npm-global/bin/claude")));
    assert!(linux_claude.contains(&PathBuf::from("/usr/local/bin/claude")));
    assert!(linux_claude.contains(&PathBuf::from("/home/linuxbrew/.linuxbrew/bin/claude")));

    let linux_agy = Agy::fallback_candidates(&linux);
    assert!(linux_agy.contains(&PathBuf::from("/home/ann/.local/bin/agy")));
    assert!(linux_agy.contains(&PathBuf::from("/usr/local/bin/agy")));
    assert!(linux_agy.contains(&PathBuf::from("/home/linuxbrew/.linuxbrew/bin/agy")));

    let windows = LookupEnv {
        os: LookupOs::Windows,
        home: Some(Path::new(r"C:\Users\ann")),
        appdata: Some(Path::new(r"C:\Users\ann\AppData\Roaming")),
        local_appdata: Some(Path::new(r"C:\Users\ann\AppData\Local")),
    };
    let win_claude = Claude::fallback_candidates(&windows);
    for suffix in [".exe", ".cmd"] {
        assert!(win_claude.contains(
            &Path::new(r"C:\Users\ann")
                .join(".local")
                .join("bin")
                .join(format!("claude{suffix}"))
        ));
        assert!(win_claude.contains(
            &Path::new(r"C:\Users\ann\AppData\Roaming")
                .join("npm")
                .join(format!("claude{suffix}"))
        ));
        assert!(win_claude.contains(
            &Path::new(r"C:\Users\ann\AppData\Local")
                .join("Microsoft")
                .join("WinGet")
                .join("Links")
                .join(format!("claude{suffix}"))
        ));
    }

    let win_agy = Agy::fallback_candidates(&windows);
    for suffix in [".exe", ".cmd"] {
        assert!(win_agy.contains(
            &Path::new(r"C:\Users\ann")
                .join(".local")
                .join("bin")
                .join(format!("agy{suffix}"))
        ));
        assert!(win_agy.contains(
            &Path::new(r"C:\Users\ann\AppData\Roaming")
                .join("npm")
                .join(format!("agy{suffix}"))
        ));
        assert!(win_agy.contains(
            &Path::new(r"C:\Users\ann\AppData\Local")
                .join("Microsoft")
                .join("WinGet")
                .join("Links")
                .join(format!("agy{suffix}"))
        ));
    }
}

#[test]
fn agy_read_hook_recovers_conversation_id_from_fallback_fields() {
    use crate::cli::agy::Agy;
    use crate::cli::tools::Tools;

    let Some(brain_dir) = Agy::dir().map(|dir| dir.join("brain")) else {
        return;
    };
    let conv_dir = brain_dir.join("conv-fallback-1");
    let transcript = conv_dir.join(".system_generated/logs/transcript.jsonl");

    let cases = [
        json!({"conversation_id": "conv-fallback-1", "toolCall": {"name": "write_file", "args": {}}}),
        json!({"common": {"conversationId": "conv-fallback-1"}, "toolCall": {"name": "write_file", "args": {}}}),
        json!({"session_id": "conv-fallback-1", "toolCall": {"name": "write_file", "args": {}}}),
        json!({"conversationId": "", "artifactDirectoryPath": conv_dir, "toolCall": {"name": "write_file", "args": {}}}),
        json!({"conversationId": "", "transcriptPath": transcript, "toolCall": {"name": "write_file", "args": {}}}),
    ];
    for payload in cases {
        let parsed = Cli::Agy.provider().read_hook(&payload);
        assert!(parsed.detected, "{payload}");
        assert_eq!(
            parsed
                .session_id
                .as_ref()
                .map(prw_types::ConversationId::as_str),
            Some("conv-fallback-1"),
            "{payload}"
        );
        assert_eq!(parsed.conversation_id, parsed.session_id, "{payload}");
        assert_eq!(
            Tools::parse(Cli::Agy, &payload).session.as_deref(),
            Some("conv-fallback-1"),
            "{payload}"
        );
    }

    let outside = json!({
        "transcriptPath": "/tmp/not-brain/conv-x/transcript.jsonl",
        "toolCall": {"name": "write_file", "args": {}}
    });
    assert!(Cli::Agy.provider().read_hook(&outside).session_id.is_none());

    let claude = json!({"session_id": "c-1", "tool_name": "Bash", "tool_input": {"command": "ls"}});
    assert!(!Cli::Agy.provider().read_hook(&claude).detected);
    assert!(Cli::Claude.provider().read_hook(&claude).detected);
}

#[test]
fn agy_use_credits_defaults_false_and_reads_true_from_settings() {
    assert!(!Cli::agy_use_credits(&Settings::from(json!({}))));
    assert!(!Cli::agy_use_credits(&Settings::from(
        json!({"sessions": {}})
    )));
    assert!(!Cli::agy_use_credits(&Settings::from(
        json!({"sessions": {"agy_use_credits": false}})
    )));
    assert!(Cli::agy_use_credits(&Settings::from(
        json!({"sessions": {"agy_use_credits": true}})
    )));
}

#[test]
fn agy_launch_emits_use_g1_credits_in_settings_and_preserves_existing_keys() {
    let empty = Launch {
        program: "/bin/agy".into(),
        ..Launch::default()
    };
    let empty_cmd = Cli::Agy.command(&empty);
    let pos = empty_cmd
        .iter()
        .position(|arg| arg == "--settings")
        .expect("agy launch always emits --settings");
    let parsed: Value = serde_json::from_str(&empty_cmd[pos + 1]).unwrap();
    assert_eq!(parsed["useG1Credits"], json!(false));

    let with_keys = Launch {
        program: "/bin/agy".into(),
        use_credits: crate::cli::credits::Credits::On,
        settings: json!({
            "trustedWorkspaces": ["/work"],
            "orchestrator": {"planner": "Gemini Neon (High)"},
            "permissions": {"deny": ["command(*git-credential*)"]},
        }),
        ..Launch::default()
    };
    let cmd = Cli::Agy.command(&with_keys);
    let pos = cmd.iter().position(|arg| arg == "--settings").unwrap();
    let parsed: Value = serde_json::from_str(&cmd[pos + 1]).unwrap();
    assert_eq!(parsed["useG1Credits"], json!(true));
    assert_eq!(parsed["trustedWorkspaces"], json!(["/work"]));
    assert_eq!(
        parsed["orchestrator"],
        json!({"planner": "Gemini Neon (High)"})
    );
    assert_eq!(
        parsed["permissions"],
        json!({"deny": ["command(*git-credential*)"]})
    );
}

#[test]
fn claude_guard_settings_matches_all_tools_and_glob_grep_patterns_are_not_flattened_to_cwd() {
    use crate::cli::call::Call;
    use crate::cli::hooks::Hooks;
    use crate::cli::tools::Tools;

    let raw = Hooks::claude_guard_settings("pr-watch guard '{}'");
    let parsed: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(parsed["hooks"]["PreToolUse"][0]["matcher"], "*");

    let via_provider = Cli::Claude
        .provider()
        .guard_hook_settings("pr-watch guard '{}'");
    let parsed_provider: Value = serde_json::from_str(&via_provider).unwrap();
    assert_eq!(parsed_provider["hooks"]["PreToolUse"][0]["matcher"], "*");

    for payload in [
        json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": "../../tokens/*"}}),
        json!({"cwd": "/work/repo", "tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "../../tokens/*"}}),
    ] {
        let call = Tools::parse(Cli::Claude, &payload);
        assert!(
            matches!(call.call, Call::Refused(_)),
            "{payload}: {:?}",
            call.call
        );
    }

    assert_eq!(
        Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": "/etc/*"}})
        )
        .call,
        Call::Read("/etc/".into())
    );
    assert_eq!(
        Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": "~/.pr-watch/tokens/*"}})
        )
        .call,
        Call::Read("~/.pr-watch/tokens/".into())
    );
    assert_eq!(
        Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "/etc/*"}})
        )
        .call,
        Call::ReadMany(vec![".".into(), "/etc/".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "UnknownTool", "tool_input": {}})
        )
        .call,
        Call::Other("UnknownTool".into())
    );
}

#[test]
fn agy_tools_collect_shadowed_path_keys_paths_arrays_and_search_globs() {
    use crate::cli::call::Call;
    use crate::cli::tools::Tools;

    assert_eq!(
        Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "grep_search",
                    "args": {"Path": "/work/repo", "SearchPath": "~/.pr-watch/tokens"}
                }
            }),
        )
        .call,
        Call::ReadMany(vec!["/work/repo".into(), "~/.pr-watch/tokens".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "list_dir",
                    "args": {"Path": "/work/repo", "DirectoryPath": "/etc"}
                }
            }),
        )
        .call,
        Call::ReadMany(vec!["/work/repo".into(), "/etc".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "view_file",
                    "args": {"Path": "/work/repo", "AbsolutePath": "~/.ssh/id_rsa"}
                }
            }),
        )
        .call,
        Call::ReadMany(vec!["/work/repo".into(), "~/.ssh/id_rsa".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "read_file",
                    "args": {"Path": "/work/repo/a.txt", "Paths": ["/work/repo/b.txt", "/etc/passwd"]}
                }
            }),
        )
        .call,
        Call::ReadMany(vec![
            "/work/repo/a.txt".into(),
            "/work/repo/b.txt".into(),
            "/etc/passwd".into(),
        ])
    );
    assert_eq!(
        Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "replace_file_content",
                    "args": {"Path": "/work/repo/a.txt", "TargetFile": "~/.zshrc"}
                }
            }),
        )
        .call,
        Call::WriteMany(vec!["/work/repo/a.txt".into(), "~/.zshrc".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "write_file",
                    "args": {"Paths": ["/work/repo/a.txt", "~/.zshrc"]}
                }
            }),
        )
        .call,
        Call::WriteMany(vec!["/work/repo/a.txt".into(), "~/.zshrc".into()])
    );

    for bad in [
        json!({
            "cwd": "/work/repo",
            "toolCall": {
                "name": "find_by_name",
                "args": {"SearchDirectory": "/work/repo", "Pattern": "../../tokens/*"}
            }
        }),
        json!({
            "cwd": "/work/repo",
            "toolCall": {
                "name": "find_by_name",
                "args": {"SearchDirectory": "/work/repo", "Pattern": "src/[.][.]/[.][.]/outside/*"}
            }
        }),
        json!({
            "cwd": "/work/repo",
            "toolCall": {
                "name": "grep_search",
                "args": {"SearchPath": "/work/repo", "Query": "secret", "Includes": ["*.rs", "../../tokens/*"]}
            }
        }),
        json!({
            "cwd": "/work/repo",
            "toolCall": {
                "name": "grep_search",
                "args": {"Path": "/work/repo", "SearchPath": 123}
            }
        }),
    ] {
        let parsed = Tools::parse(Cli::Agy, &bad);
        assert!(
            matches!(parsed.call, Call::Refused(_)),
            "{bad}: {:?}",
            parsed.call
        );
    }

    assert_eq!(
        Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "find_by_name",
                    "args": {"SearchDirectory": "/work/repo", "Pattern": "**/tokens/*"}
                }
            }),
        )
        .call,
        Call::ReadMany(vec!["/work/repo".into(), "/work/repo/tokens".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "grep_search",
                    "args": {"SearchPath": "/work/repo", "Query": "secret", "Includes": ["**/tokens/**"]}
                }
            }),
        )
        .call,
        Call::ReadMany(vec!["/work/repo".into(), "/work/repo/tokens".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Agy,
            &json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "grep_search",
                    "args": {"SearchPath": "/work/repo", "Query": "fn", "Includes": ["*.rs"]}
                }
            }),
        )
        .call,
        Call::Read("/work/repo".into())
    );
}

#[test]
fn claude_glob_and_grep_reject_wildcard_traversal_and_preserve_tokens_tail() {
    use crate::cli::call::Call;
    use crate::cli::tools::Tools;

    for payload in [
        json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": "src/[.][.]/[.][.]/outside/*"}}),
        json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": ".[.]/outside/*"}}),
        json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": ".?/outside/*"}}),
        json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": "[[:punct:]][[:punct:]]/outside/*"}}),
        json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": r"src/\.\./outside/*"}}),
        json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": r"src/.[\].]/outside/*"}}),
        json!({"cwd": "/work/repo", "tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": ".[.]/outside/*"}}),
    ] {
        let parsed = Tools::parse(Cli::Claude, &payload);
        assert!(
            matches!(parsed.call, Call::Refused(_)),
            "{payload}: {:?}",
            parsed.call
        );
    }

    assert_eq!(
        Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": "**/tokens/*"}})
        )
        .call,
        Call::ReadMany(vec![".".into(), "tokens".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "**/tokens/**"}})
        )
        .call,
        Call::ReadMany(vec![".".into(), "tokens".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": "~/.pr-watch/*/tokens/*"}})
        )
        .call,
        Call::ReadMany(vec!["~/.pr-watch/".into(), "~/.pr-watch/tokens".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": "**/.pr-watch/tokens/*"}})
        )
        .call,
        Call::ReadMany(vec![".".into(), "tokens".into()])
    );
    assert_eq!(
        Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": "~/.pr-watch/[t]okens/*"}})
        )
        .call,
        Call::ReadMany(vec!["~/.pr-watch/".into(), "~/.pr-watch/tokens".into()])
    );
}

#[test]
fn claude_and_agy_globs_reject_cross_slash_brackets_posix_classes_and_escaped_or_short_tokens() {
    use crate::cli::call::Call;
    use crate::cli::tools::Tools;

    for pattern in [
        "[a/../../outside.tx[t]",
        "[a/../../../.pr-watch/tokens/[a-z]*",
        ".[[=.=]]/outside/*",
        ".[[...]]/outside/*",
        ".[[.!.]-[.0.]]/outside/*",
    ] {
        for payload in [
            json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": pattern}}),
            json!({"cwd": "/work/repo", "tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": pattern}}),
        ] {
            let parsed = Tools::parse(Cli::Claude, &payload);
            assert!(
                matches!(parsed.call, Call::Refused(_)),
                "claude {pattern}: {:?}",
                parsed.call
            );
        }
        for payload in [
            json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "find_by_name",
                    "args": {"SearchDirectory": "/work/repo", "Pattern": pattern}
                }
            }),
            json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "grep_search",
                    "args": {"SearchPath": "/work/repo", "Query": "secret", "Includes": [pattern]}
                }
            }),
        ] {
            let parsed = Tools::parse(Cli::Agy, &payload);
            assert!(
                matches!(parsed.call, Call::Refused(_)),
                "agy {pattern}: {:?}",
                parsed.call
            );
        }
    }

    for (pattern, expected_claude, expected_agy) in [
        (
            "[a/**/tokens/[a-z]*",
            vec![".", "tokens"],
            vec!["/work/repo", "/work/repo/tokens"],
        ),
        (
            r"**/.pr-w\atch/tokens/*",
            vec![".", "tokens"],
            vec!["/work/repo", "/work/repo/tokens"],
        ),
        (
            "**/to*/*",
            vec![".", "tokens"],
            vec!["/work/repo", "/work/repo/tokens"],
        ),
        (
            ".pr-watch/to*/*",
            vec![".pr-watch/", ".pr-watch/tokens"],
            vec![
                "/work/repo",
                "/work/repo/.pr-watch/",
                "/work/repo/.pr-watch/tokens",
            ],
        ),
        (
            "**/??????/*",
            vec![".", "tokens"],
            vec!["/work/repo", "/work/repo/tokens"],
        ),
    ] {
        assert_eq!(
            Tools::parse(
                Cli::Claude,
                &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": pattern}})
            )
            .call,
            Call::ReadMany(expected_claude.into_iter().map(String::from).collect()),
            "claude {pattern}"
        );
        assert_eq!(
            Tools::parse(
                Cli::Agy,
                &json!({
                    "cwd": "/work/repo",
                    "toolCall": {
                        "name": "find_by_name",
                        "args": {"SearchDirectory": "/work/repo", "Pattern": pattern}
                    }
                })
            )
            .call,
            Call::ReadMany(expected_agy.into_iter().map(String::from).collect()),
            "agy {pattern}"
        );
    }

    if !cfg!(windows) {
        assert_eq!(
            Tools::parse(
                Cli::Claude,
                &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": r"t\okens/*"}})
            )
            .call,
            Call::ReadMany(vec!["tokens/".into(), "t/okens/".into(), "tokens".into()])
        );
        assert_eq!(
            Tools::parse(
                Cli::Agy,
                &json!({
                    "cwd": "/work/repo",
                    "toolCall": {
                        "name": "find_by_name",
                        "args": {"SearchDirectory": "/work/repo", "Pattern": r"t\okens/*"}
                    }
                })
            )
            .call,
            Call::ReadMany(vec![
                "/work/repo".into(),
                "/work/repo/tokens/".into(),
                "/work/repo/t/okens/".into(),
                "/work/repo/tokens".into(),
            ])
        );
    }

    for ok in ["**/*.rs", "**/*.ts", "*.rs"] {
        assert_eq!(
            Tools::parse(
                Cli::Claude,
                &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": ok}})
            )
            .call,
            Call::Read(".".into()),
            "claude allow {ok}"
        );
        assert_eq!(
            Tools::parse(
                Cli::Agy,
                &json!({
                    "cwd": "/work/repo",
                    "toolCall": {
                        "name": "find_by_name",
                        "args": {"SearchDirectory": "/work/repo", "Pattern": ok}
                    }
                })
            )
            .call,
            Call::Read("/work/repo".into()),
            "agy allow {ok}"
        );
    }
}

#[test]
fn claude_and_agy_globs_reject_backslash_in_bracket_and_single_bracket_posix_bypasses() {
    use crate::cli::call::Call;
    use crate::cli::tools::Tools;

    for pattern in [
        r".[!\]/outside/*",
        r"[.\][.\]/outside/*",
        r".[!\]\outside\*",
        ".[.[.a.]/outside/*",
        ".[.[=a=]/outside/*",
        ".[.[:alpha:]/outside/*",
        ".[[..]/outside/*",
        "[a[.][.]/outside/*",
    ] {
        for payload in [
            json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": pattern}}),
            json!({"cwd": "/work/repo", "tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": pattern}}),
        ] {
            let parsed = Tools::parse(Cli::Claude, &payload);
            assert!(
                matches!(parsed.call, Call::Refused(_)),
                "claude {pattern}: {:?}",
                parsed.call
            );
        }
        for payload in [
            json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "find_by_name",
                    "args": {"SearchDirectory": "/work/repo", "Pattern": pattern}
                }
            }),
            json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "grep_search",
                    "args": {"SearchPath": "/work/repo", "Query": "secret", "Includes": [pattern]}
                }
            }),
        ] {
            let parsed = Tools::parse(Cli::Agy, &payload);
            assert!(
                matches!(parsed.call, Call::Refused(_)),
                "agy {pattern}: {:?}",
                parsed.call
            );
        }
    }

    for pattern in [
        r"**/t[o\]kens/*",
        r"**\t[o\]kens\*",
        "**/t[o[.a.]kens/*",
        "**/t[o[..]kens/*",
        "**/t[o[.]k[e.]n[s]/*",
    ] {
        assert_eq!(
            Tools::parse(
                Cli::Claude,
                &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": pattern}})
            )
            .call,
            Call::ReadMany(vec![".".into(), "tokens".into()]),
            "claude {pattern}"
        );
        assert_eq!(
            Tools::parse(
                Cli::Agy,
                &json!({
                    "cwd": "/work/repo",
                    "toolCall": {
                        "name": "find_by_name",
                        "args": {"SearchDirectory": "/work/repo", "Pattern": pattern}
                    }
                })
            )
            .call,
            Call::ReadMany(vec!["/work/repo".into(), "/work/repo/tokens".into()]),
            "agy {pattern}"
        );
    }

    for ok in ["**/*.rs", "*.rs"] {
        assert_eq!(
            Tools::parse(
                Cli::Claude,
                &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": ok}})
            )
            .call,
            Call::Read(".".into()),
            "claude allow {ok}"
        );
        assert_eq!(
            Tools::parse(
                Cli::Agy,
                &json!({
                    "cwd": "/work/repo",
                    "toolCall": {
                        "name": "find_by_name",
                        "args": {"SearchDirectory": "/work/repo", "Pattern": ok}
                    }
                })
            )
            .call,
            Call::Read("/work/repo".into()),
            "agy allow {ok}"
        );
    }
}

#[test]
fn posix_sub_bracket_with_backslash_globs_are_refused() {
    use crate::cli::call::Call;
    use crate::cli::tools::Tools;

    for pattern in [
        r".[![:digit:]\]\outside\*",
        r".[![:digit:]\]\\outside\\*",
        r".[![.a.]\]\outside\*",
        r".[![=a=]\]\outside\*",
    ] {
        for payload in [
            json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": pattern}}),
            json!({"cwd": "/work/repo", "tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": pattern}}),
        ] {
            let parsed = Tools::parse(Cli::Claude, &payload);
            assert!(
                matches!(parsed.call, Call::Refused(_)),
                "claude {pattern}: {:?}",
                parsed.call
            );
        }
        for payload in [
            json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "find_by_name",
                    "args": {"SearchDirectory": "/work/repo", "Pattern": pattern}
                }
            }),
            json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "grep_search",
                    "args": {"SearchPath": "/work/repo", "Query": "secret", "Includes": [pattern]}
                }
            }),
        ] {
            let parsed = Tools::parse(Cli::Agy, &payload);
            assert!(
                matches!(parsed.call, Call::Refused(_)),
                "agy {pattern}: {:?}",
                parsed.call
            );
        }
    }

    let expected_claude: Vec<String> = if cfg!(windows) {
        vec![r"sub\".into(), r"sub\tokens".into()]
    } else {
        vec![".".into(), "sub/".into(), "sub/tokens".into()]
    };
    let expected_agy: Vec<String> = if cfg!(windows) {
        vec![
            "/work/repo".into(),
            r"/work/repo/sub\".into(),
            r"/work/repo/sub\tokens".into(),
        ]
    } else {
        vec![
            "/work/repo".into(),
            "/work/repo/sub/".into(),
            "/work/repo/sub/tokens".into(),
        ]
    };
    for pattern in [
        r"sub\**\t[[:digit:]\]o]kens\*",
        r"sub\t[[:digit:]\]o]kens\*",
    ] {
        assert_eq!(
            Tools::parse(
                Cli::Claude,
                &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": pattern}})
            )
            .call,
            Call::ReadMany(expected_claude.clone()),
            "claude {pattern}"
        );
        assert_eq!(
            Tools::parse(
                Cli::Agy,
                &json!({
                    "cwd": "/work/repo",
                    "toolCall": {
                        "name": "find_by_name",
                        "args": {"SearchDirectory": "/work/repo", "Pattern": pattern}
                    }
                })
            )
            .call,
            Call::ReadMany(expected_agy.clone()),
            "agy {pattern}"
        );
    }

    let is_tokens_target = |path: &str, prefix: &str| {
        let Some(rest) = path.strip_prefix(prefix) else {
            return false;
        };
        if cfg!(windows) {
            rest.starts_with(['/', '\\'])
                && rest
                    .split(['/', '\\'])
                    .any(|part| part.eq_ignore_ascii_case("tokens"))
        } else {
            rest.starts_with('/')
                && rest
                    .split('/')
                    .any(|part| part.eq_ignore_ascii_case("tokens"))
        }
    };
    for pattern in [
        r"sub\tokens\*",
        r"sub\tokens/*",
        r"sub\tokens\github",
        r"sub/t\okens/*",
        r"sub\\tokens/*",
        r"sub\\tokens\\github",
        r"sub/tokens\\github",
    ] {
        match Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": pattern}}),
        )
        .call
        {
            Call::Read(target) => assert!(
                is_tokens_target(&target, "sub"),
                "claude glob {pattern}: {target}"
            ),
            Call::ReadMany(targets) => assert!(
                targets.iter().any(|target| is_tokens_target(target, "sub")),
                "claude glob {pattern}: {targets:?}"
            ),
            other => panic!("claude glob {pattern}: {other:?}"),
        }
        match Tools::parse(
            Cli::Claude,
            &json!({"cwd": "/work/repo", "tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": pattern}}),
        )
        .call
        {
            Call::ReadMany(targets) => assert!(
                targets
                    .iter()
                    .any(|target| is_tokens_target(target, "sub")),
                "claude grep {pattern}: {targets:?}"
            ),
            other => panic!("claude grep {pattern}: {other:?}"),
        }
        for payload in [
            json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "find_by_name",
                    "args": {"SearchDirectory": "/work/repo", "Pattern": pattern}
                }
            }),
            json!({
                "cwd": "/work/repo",
                "toolCall": {
                    "name": "grep_search",
                    "args": {"SearchPath": "/work/repo", "Query": "secret", "Includes": [pattern]}
                }
            }),
        ] {
            match Tools::parse(Cli::Agy, &payload).call {
                Call::ReadMany(targets) => assert!(
                    targets
                        .iter()
                        .any(|target| is_tokens_target(target, "/work/repo/sub")),
                    "agy {pattern}: {targets:?}"
                ),
                other => panic!("agy {pattern}: {other:?}"),
            }
        }
    }

    for pattern in [r"sub\tokens/*", r"sub\tokens\github"] {
        for payload in [
            json!({
                "cwd": "/work/tokens/repo",
                "tool_name": "Glob",
                "tool_input": {"path": "/work/tokens/repo", "pattern": pattern}
            }),
            json!({
                "cwd": "/work/tokens/repo",
                "tool_name": "Grep",
                "tool_input": {"path": "/work/tokens/repo", "pattern": "secret", "glob": pattern}
            }),
        ] {
            match Tools::parse(Cli::Claude, &payload).call {
                Call::ReadMany(targets) => assert!(
                    targets
                        .iter()
                        .any(|target| is_tokens_target(target, "/work/tokens/repo/sub")),
                    "claude tokens base {pattern}: {targets:?}"
                ),
                other => panic!("claude tokens base {pattern}: {other:?}"),
            }
        }
        for payload in [
            json!({
                "cwd": "/work/tokens/repo",
                "toolCall": {
                    "name": "find_by_name",
                    "args": {"SearchDirectory": "/work/tokens/repo", "Pattern": pattern}
                }
            }),
            json!({
                "cwd": "/work/tokens/repo",
                "toolCall": {
                    "name": "grep_search",
                    "args": {"SearchPath": "/work/tokens/repo", "Query": "secret", "Includes": [pattern]}
                }
            }),
        ] {
            match Tools::parse(Cli::Agy, &payload).call {
                Call::ReadMany(targets) => assert!(
                    targets
                        .iter()
                        .any(|target| is_tokens_target(target, "/work/tokens/repo/sub")),
                    "agy tokens base {pattern}: {targets:?}"
                ),
                other => panic!("agy tokens base {pattern}: {other:?}"),
            }
        }
    }
}

#[test]
fn backslash_dir_and_wildcard_prefix_globs_emit_dir_and_tokens_targets() {
    use crate::cli::call::Call;
    use crate::cli::tools::Tools;

    let targets_of = |call: Call| match call {
        Call::Read(target) => vec![target],
        Call::ReadMany(targets) => targets,
        other => panic!("expected read targets, got {other:?}"),
    };

    for (pattern, expected_dir, expected_tokens) in [
        ("**/.pr-watch/tokens/*", ".", "tokens"),
        (r"**\.pr-watch\tokens\*", ".", "tokens"),
        ("sub/**/.pr-watch/tokens/*", "sub/", "sub/tokens"),
    ] {
        let claude_glob = targets_of(
            Tools::parse(
                Cli::Claude,
                &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": pattern}}),
            )
            .call,
        );
        assert!(
            claude_glob.iter().any(|t| t == expected_dir)
                && claude_glob.iter().any(|t| t == expected_tokens),
            "claude glob {pattern}: {claude_glob:?}"
        );

        let agy_dir = if expected_dir == "." {
            "/work/repo".to_string()
        } else {
            format!("/work/repo/{expected_dir}")
        };
        let agy_tokens = format!("/work/repo/{expected_tokens}");
        let agy_find = targets_of(
            Tools::parse(
                Cli::Agy,
                &json!({
                    "cwd": "/work/repo",
                    "toolCall": {
                        "name": "find_by_name",
                        "args": {"SearchDirectory": "/work/repo", "Pattern": pattern}
                    }
                }),
            )
            .call,
        );
        assert!(
            agy_find.iter().any(|t| t == &agy_dir) && agy_find.iter().any(|t| t == &agy_tokens),
            "agy find {pattern}: {agy_find:?}"
        );
    }

    if !cfg!(windows) {
        for (pattern, expected_first_component) in [
            (r"state\\./**/*", "state"),
            (r"state\./**/*", "state"),
            (r"outside_link\\./*", "outside_link"),
            (r"outside_link\./*", "outside_link"),
            (r"outside_link\*", "outside_link"),
        ] {
            let claude_glob = targets_of(
                Tools::parse(
                    Cli::Claude,
                    &json!({"cwd": "/work/repo", "tool_name": "Glob", "tool_input": {"pattern": pattern}}),
                )
                .call,
            );
            assert!(
                claude_glob.iter().any(|target| {
                    target
                        .split('/')
                        .next()
                        .is_some_and(|first| first == expected_first_component)
                        && target.contains('/')
                }),
                "claude glob {pattern}: {claude_glob:?}"
            );
        }
    }
}
