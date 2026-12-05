use serde_json::json;

use crate::cli::launch::Launch;
use crate::cli::models::Models;
use crate::cli::pick::Pick;
use crate::cli::providerrule::ProviderRule;
use crate::cli::Cli;
use crate::config::Settings;
use crate::session::Kind;
use crate::statedir::StateDir;

#[test]
fn rule_specificity_and_tie_breaking_pick_repo_then_author_then_session() {
    let settings = Settings::from(json!({
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"repo": "any", "author": "any", "session": "review", "cli": "agy", "model": "gemini-4-carbon"},
                {"repo": "any", "author": "alice", "session": "any", "cli": "agy", "model": "gemini-4-hydrogen"},
                {"repo": "orders", "author": "any", "session": "any", "cli": "agy", "model": "gemini-4-neon"},
            ]
        }
    }));
    let repo_wins = Pick::resolve(&settings, "orders", "alice", Kind::Review, &|_| true);
    assert_eq!(repo_wins.cli, Cli::Agy);
    assert_eq!(repo_wins.model, "gemini-4-neon");

    let author_wins = Pick::resolve(&settings, "billing", "alice", Kind::Review, &|_| true);
    assert_eq!(author_wins.cli, Cli::Agy);
    assert_eq!(author_wins.model, "gemini-4-hydrogen");

    let session_wins = Pick::resolve(&settings, "billing", "bob", Kind::Review, &|_| true);
    assert_eq!(session_wins.cli, Cli::Agy);
    assert_eq!(session_wins.model, "gemini-4-carbon");
}

#[test]
fn more_specific_rule_beats_less_specific_rule() {
    let settings = Settings::from(json!({
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"repo": "orders", "author": "any", "session": "any", "cli": "claude", "model": "opus"},
                {"repo": "any", "author": "alice", "session": "review", "cli": "agy", "model": "gemini-4-neon", "effort": "high"},
            ]
        }
    }));
    let picked = Pick::resolve(&settings, "orders", "alice", Kind::Review, &|_| true);
    assert_eq!(picked.cli, Cli::Agy);
    assert_eq!(picked.model, "gemini-4-neon");
    assert_eq!(picked.effort, "high");
}

#[test]
fn author_rule_matches_named_group_and_reviewer_group() {
    let settings = Settings::from(json!({
        "groups": {
            "team-ops": ["alice", "bob"],
            "core-reviewers": ["carol"]
        },
        "repos": [
            {"repo": "acme/orders", "name": "orders", "reviewer_group": "core-reviewers"}
        ],
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"repo": "any", "author": "team-ops", "session": "any", "cli": "agy", "model": "gemini-4-neon"},
                {"repo": "any", "author": "core-reviewers", "session": "review", "cli": "agy", "model": "gemini-4-carbon"}
            ]
        }
    }));
    let ops = Pick::resolve(&settings, "billing", "alice", Kind::Fix, &|_| true);
    assert_eq!(ops.cli, Cli::Agy);
    assert_eq!(ops.model, "gemini-4-neon");

    let reviewer = Pick::resolve(&settings, "orders", "carol", Kind::Review, &|_| true);
    assert_eq!(reviewer.cli, Cli::Agy);
    assert_eq!(reviewer.model, "gemini-4-carbon");

    let other = Pick::resolve(&settings, "billing", "dave", Kind::Review, &|_| true);
    assert_eq!(other.cli, Cli::Claude);
}

#[test]
fn all_any_and_duplicate_rules_are_refused() {
    let all_any = vec![ProviderRule {
        repo: "any".into(),
        author: "any".into(),
        session: "any".into(),
        cli: "agy".into(),
        ..ProviderRule::default()
    }];
    let err = ProviderRule::validate(&all_any).unwrap_err();
    assert_eq!(err.0, 0);
    assert!(err.1.contains("default"));

    let dup = vec![
        ProviderRule {
            repo: "orders".into(),
            author: "any".into(),
            session: "review".into(),
            cli: "agy".into(),
            ..ProviderRule::default()
        },
        ProviderRule {
            repo: "ORDERS".into(),
            author: String::new(),
            session: "Review".into(),
            cli: "claude".into(),
            ..ProviderRule::default()
        },
    ];
    let err = ProviderRule::validate(&dup).unwrap_err();
    assert_eq!(err.0, 0);
    assert!(err.1.contains("already exists"));
}

#[test]
fn default_picks_first_signed_in_provider_and_falls_back_when_rule_signed_out() {
    let empty = Settings::from(json!({}));
    assert_eq!(Cli::default_for(&empty, &|cli| cli == Cli::Agy), Cli::Agy);
    assert_eq!(
        Cli::default_for(&empty, &|cli| cli == Cli::Claude),
        Cli::Claude
    );
    assert_eq!(Cli::default_for(&empty, &|_| true), Cli::Claude);
    assert_eq!(Cli::default_for(&empty, &|_| false), Cli::Claude);

    let with_rule = Settings::from(json!({
        "sessions": {
            "cli": "claude",
            "provider_rules": [
                {"repo": "any", "author": "any", "session": "build", "cli": "agy", "model": "gemini-pro-orchestrator-neon"}
            ]
        }
    }));
    let fallback = Pick::resolve(&with_rule, "orders", "", Kind::Build, &|cli| {
        cli == Cli::Claude
    });
    assert_eq!(fallback.cli, Cli::Claude);
    assert_eq!(fallback.model, "");
    assert!(fallback.why.contains("Antigravity is signed out"));
}

#[test]
fn orchestrator_flags_pass_model_and_planner_executor_without_effort() {
    let state = StateDir::new("/no/such/state");
    let models = Models::of(Cli::Agy, &state);
    let flags = models.flags("gemini-pro-orchestrator-neon", "xhigh");
    assert_eq!(flags.model, "gemini-pro-orchestrator-neon");
    assert_eq!(flags.effort, "");
    assert_eq!(
        flags.orchestrator,
        Some(json!({
            "planner": "Gemini 4 Neon (XHigh)",
            "executor": "Gemini 4 Hydrogen (XHigh)",
        }))
    );
}

#[test]
fn launch_builds_cli_specific_commands() {
    let claude = Launch {
        program: "/bin/claude".into(),
        resume: false,
        conversation: "uuid-1".into(),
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
        conversation: "conv-1".into(),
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
    assert!(agy_cmd.contains(&"-i".into()));
    assert!(!agy_cmd.contains(&"--session-id".into()));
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
    assert_eq!(tokens.input, 2101);
    assert_eq!(tokens.cache_read, 8331);
    assert_eq!(tokens.output, 728);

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

#[test]
fn claude_net_uses_only_signed_in_provider_when_cli_is_unset() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("prw-claudenet-agy-only-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let state_path = dir.join("state");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&state_path).unwrap();
    let fake_agy = bin.join("agy");
    std::fs::write(
        &fake_agy,
        "#!/bin/sh\necho 'gemini-4-neon  Gemini 4 Neon'\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    crate::claudenet::ClaudeNet::clear_cache();

    let state = StateDir::new(&state_path);
    std::fs::write(state.config(), "{}").unwrap();
    let net = crate::claudenet::ClaudeNet::new(&state);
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
    crate::claudenet::ClaudeNet::clear_cache();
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
