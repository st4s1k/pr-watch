use prw_core::cli::logentry::LogEntry;
use prw_core::cli::logwho::LogWho;
use prw_core::cli::pick::Pick;
use prw_core::cli::Cli;
use prw_core::session::Kind;

use crate::handover::Handover;
use crate::record::{Line, Record};
use prw_types::fresh_dir;

fn mock_provider_and_notifier() -> (
    prw_core::cli::provider::MockProvider,
    prw_core::notifier::MockNotifier,
) {
    (
        prw_core::cli::provider::MockProvider::new(),
        prw_core::notifier::MockNotifier::new(),
    )
}

fn pick_of(cli: Cli) -> Pick {
    Pick {
        model: "opus".into(),
        effort: "high".into(),
        why: format!("default {}", cli.name()),
        ..Pick::plain(cli)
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
    let dir = fresh_dir(&format!("prw-starts-{name}"));
    let state = prw_types::statedir::StateDir::new(dir.join("state"));
    std::fs::create_dir_all(&state).unwrap();
    let skill = state.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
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
fn handover_prompt_reads_original_task_from_first_user_entry_at_or_after_since() {
    let long_build_task = format!("Build task: {} END_OF_TASK", "x".repeat(700));
    let rec = Record {
        kind: Kind::Build,
        cli: Cli::Claude,
        since: 200,
        began: 500,
        first: String::new(),
        ..Record::new("T-2-build".parse().unwrap())
    };
    let make = |who: LogWho, at: Option<i64>, text: String, meta: bool, sidechain: bool| LogEntry {
        who,
        at,
        at_raw: String::new(),
        text,
        thoughts: Vec::new(),
        calls: Vec::new(),
        results: Vec::new(),
        api_error: false,
        error_code: String::new(),
        meta,
        sidechain,
        tokens: None,
    };
    let mut entries = vec![
        make(
            LogWho::User,
            Some(100),
            "Plan task for T-2".into(),
            false,
            false,
        ),
        make(LogWho::Model, Some(110), "Plan reply".into(), false, false),
        make(LogWho::User, Some(200), "Meta prompt".into(), true, false),
        make(
            LogWho::User,
            Some(201),
            "Sidechain prompt".into(),
            false,
            true,
        ),
        make(
            LogWho::User,
            Some(205),
            long_build_task.clone(),
            false,
            false,
        ),
    ];
    for step in 1..=8 {
        entries.push(make(
            LogWho::User,
            Some(300 + step * 10),
            format!("User follow-up {step}"),
            false,
            false,
        ));
        entries.push(make(
            LogWho::Model,
            Some(305 + step * 10),
            format!("Model reply {step}"),
            false,
            false,
        ));
    }

    let prompt = Handover::prompt_from_entries(&rec, &entries);
    assert!(prompt.contains("Original task:"), "{prompt}");
    assert!(prompt.contains(&long_build_task), "{prompt}");
    assert!(!prompt.contains("Plan task for T-2"), "{prompt}");
    assert!(!prompt.contains("Meta prompt"), "{prompt}");
    assert!(!prompt.contains("Sidechain prompt"), "{prompt}");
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

    let dir = fresh_dir("prw-handover-wait");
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

#[cfg(unix)]
#[test]
fn continue_on_other_keeps_old_session_live_when_new_start_fails_or_program_is_missing() {
    use std::os::unix::fs::PermissionsExt;

    use prw_core::programs::MockPrograms;
    use prw_core::session::StartError;
    use prw_core::sessions::MockSessions;

    use crate::handover::Continued;
    use crate::launch::Launcher;
    use crate::record::Claim;
    use crate::Session;

    let (dir, state, mut conn) = starts_world(
        "continue-fail",
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    );
    let work = dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let prior = Record {
        kind: Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-41"),
        job: "build".into(),
        state: "starting".into(),
        cli: Cli::Claude,
        folder: work.display().to_string(),
        ..Record::new("PRJ-41-build".parse().unwrap())
    };
    assert_eq!(
        Record::claim(&mut conn, &prior, false).unwrap(),
        Claim::Placed(prior.id.clone())
    );
    Record::set_state(&mut conn, &prior.id, Session::Working).unwrap();
    let live_prior = Record::get(&conn, &prior.id).unwrap().unwrap();

    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let agy = bin.join("agy");
    std::fs::write(&agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
    std::fs::set_permissions(&agy, std::fs::Permissions::from_mode(0o755)).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    let mut sessions = MockSessions::new();
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("host boom".into())));
    sessions.expect_end().times(0);
    let programs = MockPrograms::new();
    let (claude, notifier) = mock_provider_and_notifier();
    let launcher = Launcher::of(&state, &sessions, &programs, &claude, &notifier);

    let outcome = Handover::continue_as(&launcher, &mut conn, &live_prior, &Pick::plain(Cli::Agy));
    match outcome {
        Continued::CouldNot { other, why } => {
            assert_eq!(other, Cli::Agy);
            assert!(why.contains("host boom"), "{why}");
        }
        other @ (Continued::As(_) | Continued::NotPossible) => {
            panic!("expected CouldNot, got {other:?}")
        }
    }
    assert_eq!(
        Record::get(&conn, &prior.id).unwrap().unwrap().state,
        "working"
    );
    assert!(Record::get(&conn, &"PRJ-41-build-agy".parse().unwrap())
        .unwrap()
        .is_none());

    let empty_bin = dir.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);
    let mut sessions_missing = MockSessions::new();
    sessions_missing.expect_start().times(0);
    sessions_missing.expect_end().times(0);
    let launcher_missing = Launcher::of(&state, &sessions_missing, &programs, &claude, &notifier);
    let missing_outcome = Handover::continue_as(
        &launcher_missing,
        &mut conn,
        &live_prior,
        &Pick::plain(Cli::Agy),
    );
    assert!(matches!(
        missing_outcome,
        Continued::CouldNot {
            other: Cli::Agy,
            ..
        }
    ));
    assert_eq!(
        Record::get(&conn, &prior.id).unwrap().unwrap().state,
        "working"
    );
    assert!(Record::get(&conn, &"PRJ-41-build-agy".parse().unwrap())
        .unwrap()
        .is_none());

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn continue_on_other_starts_new_session_before_closing_the_old_one() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Arc, Mutex};

    use prw_core::programs::MockPrograms;
    use prw_core::session::ClientError;
    use prw_core::sessions::MockSessions;

    use crate::handover::Continued;
    use crate::launch::Launcher;
    use crate::record::Claim;
    use crate::Session;

    let (dir, state, mut conn) = starts_world(
        "continue-order",
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    );
    let work = dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let prior = Record {
        kind: Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-42"),
        job: "build".into(),
        state: "starting".into(),
        cli: Cli::Claude,
        folder: work.display().to_string(),
        ..Record::new("PRJ-42-build".parse().unwrap())
    };
    assert_eq!(
        Record::claim(&mut conn, &prior, false).unwrap(),
        Claim::Placed(prior.id.clone())
    );
    Record::set_state(&mut conn, &prior.id, Session::Working).unwrap();
    let live_prior = Record::get(&conn, &prior.id).unwrap().unwrap();

    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let agy = bin.join("agy");
    std::fs::write(&agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
    std::fs::set_permissions(&agy, std::fs::Permissions::from_mode(0o755)).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    let order = Arc::new(Mutex::new(Vec::<String>::new()));
    let order_start = Arc::clone(&order);
    let order_end = Arc::clone(&order);
    let mut sessions = MockSessions::new();
    sessions
        .expect_start()
        .times(1)
        .returning(move |id, _, _, _| {
            order_start.lock().unwrap().push(format!("start:{id}"));
            Ok(())
        });
    sessions.expect_end().times(1).returning(move |id| {
        order_end.lock().unwrap().push(format!("end:{id}"));
        Ok(())
    });
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let (claude, notifier) = mock_provider_and_notifier();
    let launcher = Launcher::of(&state, &sessions, &programs, &claude, &notifier);

    let outcome = Handover::continue_as(&launcher, &mut conn, &live_prior, &Pick::plain(Cli::Agy));
    let next_id = match outcome {
        Continued::As(id) => id,
        other @ (Continued::CouldNot { .. } | Continued::NotPossible) => {
            panic!("expected As, got {other:?}")
        }
    };
    let next = Record::get(&conn, &next_id).unwrap().unwrap();
    assert_eq!(next.continued_from, Some(prior.id.clone()));
    assert_eq!(
        Record::get(&conn, &prior.id).unwrap().unwrap().state,
        "ended"
    );
    assert_eq!(
        *order.lock().unwrap(),
        vec![format!("start:{next_id}"), format!("end:{}", prior.id)]
    );

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn continue_on_other_fails_and_names_holder_when_unrelated_session_holds_place() {
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;

    use crate::handover::Continued;
    use crate::launch::Launcher;
    use crate::record::Claim;
    use crate::Session;

    let (dir, state, mut conn) = starts_world(
        "continue-held",
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    );
    let work = dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let prior = Record {
        kind: Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-43"),
        job: "build".into(),
        state: "starting".into(),
        cli: Cli::Claude,
        folder: work.display().to_string(),
        ..Record::new("PRJ-43-build".parse().unwrap())
    };
    assert_eq!(
        Record::claim(&mut conn, &prior, false).unwrap(),
        Claim::Placed(prior.id.clone())
    );
    Record::set_state(&mut conn, &prior.id, Session::Working).unwrap();
    let live_prior = Record::get(&conn, &prior.id).unwrap().unwrap();

    let holder = Record {
        kind: Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-43"),
        job: "build".into(),
        state: "starting".into(),
        cli: Cli::Claude,
        folder: work.display().to_string(),
        continued_from: Some(prior.id.clone()),
        ..Record::new("PRJ-43-other-holder".parse().unwrap())
    };
    assert_eq!(
        Record::claim(&mut conn, &holder, false).unwrap(),
        Claim::Placed(holder.id.clone())
    );
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'working', continued_from = '' WHERE id = ?1",
            [&holder.id],
        )
    })
    .unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_start().times(0);
    sessions.expect_end().times(0);
    let programs = MockPrograms::new();
    let (claude, notifier) = mock_provider_and_notifier();
    let launcher = Launcher::of(&state, &sessions, &programs, &claude, &notifier);

    let outcome = Handover::continue_as(&launcher, &mut conn, &live_prior, &Pick::plain(Cli::Agy));
    match outcome {
        Continued::CouldNot { other, why } => {
            assert_eq!(other, Cli::Agy);
            assert!(why.contains("PRJ-43-other-holder"), "{why}");
        }
        other @ (Continued::As(_) | Continued::NotPossible) => {
            panic!("expected CouldNot, got {other:?}")
        }
    }
    assert_eq!(
        Record::get(&conn, &prior.id).unwrap().unwrap().state,
        "working"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn agy_groups_reset_classifies_opus_sonnet_haiku_aliases_in_claude_pool() {
    use prw_core::cli::usagebucket::UsageBucket;
    use prw_core::cli::usagegroup::UsageGroup;

    let groups = vec![
        UsageGroup {
            name: "Gemini Models".into(),
            description: "Gemini".into(),
            buckets: vec![UsageBucket {
                id: "g-5h".into(),
                name: "5-hour".into(),
                window: "5h".into(),
                remaining_fraction: 0.83,
                reset_time: "2026-12-05T15:00:00Z".into(),
            }],
        },
        UsageGroup {
            name: "Claude and GPT models".into(),
            description: "Claude and GPT".into(),
            buckets: vec![UsageBucket {
                id: "c-5h".into(),
                name: "5-hour".into(),
                window: "5h".into(),
                remaining_fraction: 0.0,
                reset_time: "2026-12-05T15:00:00Z".into(),
            }],
        },
    ];
    for alias in ["opus", "sonnet", "haiku", "claude-opus-5-5", "gpt-5"] {
        assert!(
            Handover::agy_groups_reset(&groups, alias, 0).is_some(),
            "{alias} must map to the Claude/GPT pool"
        );
    }
    assert!(Handover::agy_groups_reset(&groups, "gemini-4-neon", 0).is_none());
}

#[test]
fn agy_claude_pool_out_with_gemini_quota_stays_on_agy_instead_of_claude() {
    let (dir, state, conn) = starts_world(
        "agy-pool-first",
        r#"{"sessions":{"cli":"agy","usage_fallback":true,"agy_models":{"building":{"model":"claude-opus-5-5","effort":"high"}}}}"#,
    );
    let now = 1_793_793_600;
    let cached = serde_json::json!({
        "at": now,
        "groups": [
            {
                "name": "Claude and GPT models",
                "description": "Claude and GPT",
                "buckets": [
                    {"id": "c-5h", "name": "5-hour", "window": "5h", "remaining_fraction": 0.0, "reset_time": "2099-01-01T00:00:00Z"},
                    {"id": "c-7d", "name": "Weekly", "window": "7d", "remaining_fraction": 0.0, "reset_time": "2099-01-05T00:00:00Z"}
                ]
            },
            {
                "name": "Gemini Models",
                "description": "Gemini",
                "buckets": [
                    {"id": "g-5h", "name": "5-hour", "window": "5h", "remaining_fraction": 0.83, "reset_time": "2099-01-01T00:00:00Z"},
                    {"id": "g-7d", "name": "Weekly", "window": "7d", "remaining_fraction": 0.83, "reset_time": "2099-01-05T00:00:00Z"}
                ]
            }
        ]
    });
    prw_store::keep::Keep::on(&conn)
        .note_put("usage-agy", "answer", &cached.to_string())
        .unwrap();

    let pick = Pick {
        model: "claude-opus-5-5".into(),
        effort: "high".into(),
        ..Pick::plain(Cli::Agy)
    };
    let chosen = Handover::starts_on_with(&conn, &state, pick, Kind::Build, now, &|_| true);

    assert_eq!(chosen.cli, Cli::Agy, "must stay on agy, got {chosen:?}");
    assert_eq!(
        Cli::Agy.provider().usage_pool(&chosen.model),
        "agy-gemini",
        "must pick a Gemini-pool model, got {chosen:?}"
    );
    assert!(!chosen.model.is_empty(), "{chosen:?}");
    assert!(!chosen.why.is_empty(), "{chosen:?}");

    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn both_agy_pools_out_with_refused_claude_holds_and_never_falls_back_to_claude() {
    use crate::planhold::PlanHold;

    let (dir, state, mut conn) = starts_world(
        "agy-both-out-claude-refused",
        r#"{"sessions":{"cli":"agy","usage_fallback":true,"agy_models":{"building":{"model":"claude-opus-5-5","effort":"high"}}}}"#,
    );
    let now = 1_793_793_600;
    let cached = serde_json::json!({
        "at": now,
        "groups": [
            {
                "name": "Claude and GPT models",
                "description": "Claude and GPT",
                "buckets": [
                    {"id": "c-5h", "name": "5-hour", "window": "5h", "remaining_fraction": 0.0, "reset_time": "2099-01-01T00:00:00Z"}
                ]
            },
            {
                "name": "Gemini Models",
                "description": "Gemini",
                "buckets": [
                    {"id": "g-5h", "name": "5-hour", "window": "5h", "remaining_fraction": 0.0, "reset_time": "2099-01-01T00:00:00Z"}
                ]
            }
        ]
    });
    prw_store::keep::Keep::on(&conn)
        .note_put("usage-agy", "answer", &cached.to_string())
        .unwrap();
    PlanHold::record_refusal(
        &conn,
        &state,
        Cli::Claude,
        "Claude Code can't use your Claude subscription",
        now,
    )
    .unwrap();

    let (claude, notifier) = mock_provider_and_notifier();
    let pick = Pick {
        model: "claude-opus-5-5".into(),
        effort: "high".into(),
        ..Pick::plain(Cli::Agy)
    };
    let res = Handover::before_start(
        &mut conn,
        &state,
        pick,
        Kind::Build,
        now,
        &claude,
        &notifier,
    );
    assert!(
        res.is_err(),
        "must hold instead of falling back to refused Claude: {res:?}"
    );

    let rec = Record {
        kind: Kind::Build,
        cli: Cli::Agy,
        cli_model: "claude-opus-5-5".into(),
        ..Record::new("PRJ-55-build".parse().unwrap())
    };
    assert_eq!(
        Handover::can_continue(&mut conn, &state, &rec, now, &claude, &notifier),
        None,
        "can_continue must not fall back to refused Claude"
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn plan_hold_for_one_agy_pool_does_not_block_the_other_pool() {
    use crate::planhold::PlanHold;

    let (dir, state, conn) = starts_world(
        "agy-pool-hold",
        r#"{"sessions":{"cli":"agy","usage_fallback":true}}"#,
    );
    let now = 1_793_793_600;
    PlanHold::set_pool(&conn, "agy-claude", now + 3600).unwrap();

    assert!(PlanHold::until_for(&conn, Cli::Agy, "claude-opus-5-5", now)
        .unwrap()
        .is_some());
    assert!(PlanHold::until_for(&conn, Cli::Agy, "opus", now)
        .unwrap()
        .is_some());
    assert_eq!(
        PlanHold::until_for(&conn, Cli::Agy, "gemini-4-neon", now).unwrap(),
        None
    );

    let pick = Pick {
        model: "claude-opus-5-5".into(),
        effort: "high".into(),
        ..Pick::plain(Cli::Agy)
    };
    let chosen = Handover::starts_on_with(&conn, &state, pick, Kind::Build, now, &|_| true);
    assert_eq!(chosen.cli, Cli::Agy);
    assert_eq!(Cli::Agy.provider().usage_pool(&chosen.model), "agy-gemini");

    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn gate_for_stays_held_when_plan_limit_is_active() {
    let (dir, state, mut conn) = starts_world(
        "gate-plan-limit",
        r#"{"sessions":{"cli":"claude","usage_fallback":false}}"#,
    );
    let now = 1_762_074_000;
    let reset = now + 3600;
    prw_store::keep::Keep::on(&conn)
        .note_put("plan-until", "claude", &reset.to_string())
        .unwrap();
    let (claude, notifier) = mock_provider_and_notifier();

    let held = Handover::gate_for(&mut conn, &state, Kind::Plan, now, &claude, &notifier).unwrap();

    let held = held.expect("plan limit must keep gate closed");
    assert_eq!(held.until, reset);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_chat_never_continues_on_the_other_provider_but_a_build_does() {
    let (dir, state, _conn) = starts_world(
        "chat-no-continue",
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    );
    let after = |kind: Kind| {
        let rec = Record {
            kind,
            cli: Cli::Claude,
            ..Record::new("T-2-session".parse().unwrap())
        };
        Handover::can_continue_in(
            &state,
            &rec,
            true,
            &|cli| (cli == Cli::Claude).then(|| "Claude Code reached its usage limit".into()),
            &mut |_, _| Ok(None),
            &|_| true,
        )
        .map(|pick| pick.cli)
    };
    assert_eq!(after(Kind::Chat), None, "a chat has no handover");
    assert_eq!(after(Kind::Build), Some(Cli::Agy));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_resume_starts_fresh_only_when_the_pick_moved_to_another_provider_and_never_for_a_chat() {
    let (dir, state, conn) = starts_world(
        "fresh-on-resume",
        r#"{"sessions":{"cli":"agy","usage_fallback":true}}"#,
    );
    let now = 1_800_000_000;
    let fresh = |kind: Kind, cli: Cli| {
        let rec = Record {
            kind,
            cli,
            ..Record::new("T-3-session".parse().unwrap())
        };
        Handover::should_start_fresh_on_resume(&conn, &state, &rec, now)
    };
    assert!(fresh(Kind::Build, Cli::Claude), "picked agy, was claude");
    assert!(!fresh(Kind::Build, Cli::Agy), "same provider resumes");
    assert!(!fresh(Kind::Chat, Cli::Claude), "a chat resumes as it was");
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_fresh_resume_prompt_keeps_the_task_and_progress_and_adds_the_words_given() {
    let rec = Record {
        kind: Kind::Build,
        cli: Cli::Claude,
        first: "Implement the retry handler.".into(),
        line: Line {
            doing: "writing unit tests".into(),
            ..Line::default()
        },
        ..Record::new("T-4-build".parse().unwrap())
    };
    for (input, tail) in [("", ""), ("  go on with the docs ", "go on with the docs")] {
        let prompt = Handover::resume_prompt(&rec, input);
        assert!(
            prompt.contains("Original task:\nImplement the retry handler."),
            "{prompt}"
        );
        assert!(
            prompt.contains("Last progress: writing unit tests"),
            "{prompt}"
        );
        assert!(prompt.ends_with(tail), "{prompt}");
    }
}
