use prw_core::cli::logentry::LogEntry;
use prw_core::cli::logwho::LogWho;
use prw_core::cli::pick::Pick;
use prw_core::cli::Cli;
use prw_core::session::Kind;

use crate::handover::Handover;
use crate::record::{Line, Record};

fn pick_of(cli: Cli) -> Pick {
    Pick {
        cli,
        model: "opus".into(),
        effort: "high".into(),
        why: format!("default {}", cli.name()),
    }
}

#[test]
fn before_start_switches_to_the_other_provider_when_picked_is_out_and_fallback_is_on() {
    let picked = Handover::before_start_with(
        pick_of(Cli::Claude),
        true,
        &mut |cli| Ok((cli == Cli::Claude).then(|| "Claude Code reached its usage limit".into())),
        &|_| true,
    )
    .expect("switches to agy");
    assert_eq!(picked.cli, Cli::Agy);
    assert_eq!(picked.model, "");
    assert!(picked.why.contains("Claude Code reached its usage limit"));
}

fn starts_world(
    name: &str,
    config: &str,
) -> (
    std::path::PathBuf,
    prw_types::statedir::StateDir,
    prw_store::store::Db,
) {
    let dir = std::env::temp_dir().join(format!("prw-starts-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state = prw_types::statedir::StateDir::new(dir.join("state"));
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.config(), config).unwrap();
    let conn = prw_store::store::open(&state.db()).unwrap();
    (dir, state, conn)
}

#[test]
fn starts_on_names_the_other_cli_when_the_plan_is_at_its_limit_and_writes_nothing() {
    let (dir, state, conn) = starts_world(
        "limit",
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    );
    prw_store::keep::Keep::on(&conn)
        .note_put("plan-until", "claude", "9999999999")
        .unwrap();
    let before = prw_store::keep::Keep::on(&conn)
        .notes("usage-waits")
        .unwrap();

    let picked = Handover::starts_on_with(
        &conn,
        &state,
        pick_of(Cli::Claude),
        Kind::Chat,
        100,
        &|_| true,
    );

    assert_eq!(picked.cli, Cli::Agy);
    assert_eq!(picked.model, "");
    assert_eq!(
        prw_store::keep::Keep::on(&conn)
            .notes("usage-waits")
            .unwrap(),
        before
    );
    assert_eq!(
        prw_store::keep::Keep::on(&conn)
            .notes("usage-told")
            .unwrap(),
        Vec::<(String, String)>::new()
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn starts_on_keeps_the_pick_with_room_or_without_a_fallback() {
    let (dir, state, conn) = starts_world(
        "room",
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    );
    let room = Handover::starts_on_with(
        &conn,
        &state,
        pick_of(Cli::Claude),
        Kind::Chat,
        100,
        &|_| true,
    );
    assert_eq!(room.cli, Cli::Claude);
    assert_eq!(room.model, "opus");

    std::fs::write(
        state.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":false}}"#,
    )
    .unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put("plan-until", "claude", "9999999999")
        .unwrap();
    let held = Handover::starts_on_with(
        &conn,
        &state,
        pick_of(Cli::Claude),
        Kind::Chat,
        100,
        &|_| true,
    );
    assert_eq!(held.cli, Cli::Claude);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn before_start_holds_when_fallback_is_off_or_other_provider_is_out() {
    let off = Handover::before_start_with(
        pick_of(Cli::Claude),
        false,
        &mut |cli| Ok((cli == Cli::Claude).then(|| "limit".into())),
        &|_| true,
    );
    assert!(off.is_err());

    let both_out = Handover::before_start_with(
        pick_of(Cli::Claude),
        true,
        &mut |_| Ok(Some("limit".into())),
        &|_| true,
    );
    assert!(both_out.is_err());

    let signed_out = Handover::before_start_with(
        pick_of(Cli::Claude),
        true,
        &mut |cli| Ok((cli == Cli::Claude).then(|| "limit".into())),
        &|cli| cli == Cli::Claude,
    );
    assert!(signed_out.is_err());
}

#[test]
fn can_continue_prevents_ping_pong_when_already_continued() {
    let mut rec = Record {
        kind: Kind::Review,
        cli: Cli::Claude,
        ..Record::new("orders-12-review".parse().unwrap())
    };
    assert_eq!(
        Handover::can_continue_with(&rec, true, &mut |_| false, &|_| true),
        Some(Cli::Agy)
    );
    assert_eq!(
        Handover::can_continue_with(&rec, false, &mut |_| false, &|_| true),
        None
    );

    rec.continued_from = Some("orders-12-review-0".parse().unwrap());
    assert_eq!(
        Handover::can_continue_with(&rec, true, &mut |_| false, &|_| true),
        None,
        "a continuation session never hands back"
    );
}

#[test]
fn handover_prompt_carries_original_task_progress_and_recent_turns() {
    let rec = Record {
        kind: Kind::Build,
        cli: Cli::Claude,
        first: "Implement the retry handler.".into(),
        line: Line {
            doing: "writing unit tests".into(),
            ..Line::default()
        },
        ..Record::new("T-1-build".parse().unwrap())
    };
    let entries = vec![
        LogEntry {
            who: LogWho::User,
            at: None,
            at_raw: String::new(),
            text: "Start on T-1".into(),
            thoughts: Vec::new(),
            calls: Vec::new(),
            results: Vec::new(),
            api_error: false,
            error_code: String::new(),
            meta: false,
            sidechain: false,
            tokens: None,
        },
        LogEntry {
            who: LogWho::Model,
            at: None,
            at_raw: String::new(),
            text: "Added retry loop in client.rs.".into(),
            thoughts: Vec::new(),
            calls: Vec::new(),
            results: Vec::new(),
            api_error: false,
            error_code: String::new(),
            meta: false,
            sidechain: false,
            tokens: None,
        },
    ];
    let prompt = Handover::prompt_from_entries(&rec, &entries);
    assert!(prompt.contains("T-1-build"), "{prompt}");
    assert!(prompt.contains("Claude Code's usage limit"), "{prompt}");
    assert!(prompt.contains("Implement the retry handler."), "{prompt}");
    assert!(prompt.contains("writing unit tests"), "{prompt}");
    assert!(
        prompt.contains("Added retry loop in client.rs."),
        "{prompt}"
    );
}

#[test]
fn agy_out_triggers_when_5h_bucket_is_zero_even_when_weekly_and_other_group_have_quota() {
    use prw_core::cli::usagebucket::UsageBucket;
    use prw_core::cli::usagegroup::UsageGroup;

    let groups = vec![
        UsageGroup {
            name: "Gemini Models".into(),
            description: "Gemini".into(),
            buckets: vec![
                UsageBucket {
                    id: "g-5h".into(),
                    name: "5-hour".into(),
                    window: "5h".into(),
                    remaining_fraction: 0.0,
                    reset_time: "2026-12-05T15:00:00Z".into(),
                },
                UsageBucket {
                    id: "g-7d".into(),
                    name: "Weekly".into(),
                    window: "7d".into(),
                    remaining_fraction: 0.85,
                    reset_time: "2026-12-10T00:00:00Z".into(),
                },
            ],
        },
        UsageGroup {
            name: "Claude and GPT models".into(),
            description: "Claude and GPT".into(),
            buckets: vec![
                UsageBucket {
                    id: "c-5h".into(),
                    name: "5-hour".into(),
                    window: "5h".into(),
                    remaining_fraction: 1.0,
                    reset_time: String::new(),
                },
                UsageBucket {
                    id: "c-7d".into(),
                    name: "Weekly".into(),
                    window: "7d".into(),
                    remaining_fraction: 1.0,
                    reset_time: String::new(),
                },
            ],
        },
    ];
    assert!(Handover::agy_groups_reset(&groups, "", 0).is_some());
    assert!(Handover::agy_groups_reset(&groups, "gemini-4-neon", 0).is_some());
    assert!(Handover::agy_groups_reset(&groups, "claude-opus-5-5", 0).is_none());
    assert!(Handover::agy_groups_reset(&groups, "", 1_762_074_000).is_some());
}

#[test]
fn starts_on_with_switches_from_claude_to_agy_when_only_claude_wait_is_stored() {
    use prw_types::statedir::StateDir;
    use prw_usage::agy::SourceId;
    use prw_usage::held::Held;

    let dir = std::env::temp_dir().join(format!("prw-handover-wait-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    prw_core::config::Settings::put(
        &state_dir,
        &["sessions", "usage_fallback"],
        serde_json::json!(true),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let now = 1_793_793_600;
    Held::put_wait(
        &mut conn,
        SourceId::Claude,
        "review",
        "pace gate",
        now + 600,
    )
    .unwrap();

    let picked = Handover::starts_on_with(
        &conn,
        &state_dir,
        Pick::plain(Cli::Claude),
        Kind::Review,
        now,
        &|_| true,
    );
    assert_eq!(picked.cli, Cli::Agy);

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
fn limit_hit_world(
    name: &str,
    agy_body: &str,
) -> (
    std::path::PathBuf,
    prw_types::statedir::StateDir,
    prw_store::store::Db,
) {
    use std::os::unix::fs::PermissionsExt;

    let (dir, state, conn) = starts_world(
        name,
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    );
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let agy = bin.join("agy");
    std::fs::write(&agy, format!("#!/bin/sh\n{agy_body}\n")).unwrap();
    std::fs::set_permissions(&agy, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();
    prw_store::keep::Keep::on(&conn)
        .note_put("plan-until", "claude", "9999999999")
        .unwrap();
    (dir, state, conn)
}

#[cfg(unix)]
#[test]
fn a_limit_hit_with_the_other_program_not_known_holds_and_hands_nothing_over() {
    let (dir, state, conn) = limit_hit_world(
        "limit-unknown",
        "echo 'cannot fetch oauth token: dial tcp: lookup auth.example.test: no such host' >&2; exit 1",
    );

    let picked = Handover::starts_on(&conn, &state, pick_of(Cli::Claude), Kind::Chat, 100);

    assert_eq!(picked.cli, Cli::Claude);
    prw_core::cli::providers::Providers::clear_cache();
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn a_limit_hit_with_the_other_program_signed_in_hands_over_as_today() {
    let (dir, state, conn) = limit_hit_world("limit-in", "echo 'model-a  Model A'");

    let picked = Handover::starts_on(&conn, &state, pick_of(Cli::Claude), Kind::Chat, 100);

    assert_eq!(picked.cli, Cli::Agy);
    prw_core::cli::providers::Providers::clear_cache();
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn agy_out_until_uses_the_given_time_for_the_cached_answer() {
    let body = "if [ \"$1\" = \"models\" ]; then\n  echo 'Gemini 4 Neon'\nelif [ \"$1\" = \"usage\" ]; then\n  printf '{\"command\":{\"data\":{\"groups\":[{\"name\":\"Gemini\",\"buckets\":[{\"remaining_fraction\":0.0,\"reset_time\":\"2099-01-01T00:00:00Z\"}]}]}}}\\n'\nfi";
    let (dir, state, conn) = limit_hit_world("agy-out-time", body);

    assert!(Handover::agy_out_until(&state, "gemini-4-neon", 1_000_000).is_some());
    let raw = prw_store::keep::Keep::on(&conn)
        .note_get("usage-agy", "answer")
        .unwrap()
        .unwrap();
    let saved: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(saved["at"], 1_000_000);

    assert!(Handover::agy_out_until(&state, "gemini-4-neon", 1_000_060).is_some());
    let raw_after = prw_store::keep::Keep::on(&conn)
        .note_get("usage-agy", "answer")
        .unwrap()
        .unwrap();
    let saved_after: serde_json::Value = serde_json::from_str(&raw_after).unwrap();
    assert_eq!(saved_after["at"], 1_000_000);

    prw_core::cli::providers::Providers::clear_cache();
    let _ = std::fs::remove_dir_all(dir);
}
