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
        id: "orders-12-review".into(),
        kind: Kind::Review,
        cli: Cli::Claude,
        ..Record::default()
    };
    assert_eq!(
        Handover::can_continue_with(&rec, true, &mut |_| false, &|_| true),
        Some(Cli::Agy)
    );
    assert_eq!(
        Handover::can_continue_with(&rec, false, &mut |_| false, &|_| true),
        None
    );

    rec.continued_from = "orders-12-review-0".into();
    assert_eq!(
        Handover::can_continue_with(&rec, true, &mut |_| false, &|_| true),
        None,
        "a continuation session never hands back"
    );
}

#[test]
fn handover_prompt_carries_original_task_progress_and_recent_turns() {
    let rec = Record {
        id: "T-1-build".into(),
        kind: Kind::Build,
        cli: Cli::Claude,
        first: "Implement the retry handler.".into(),
        line: Line {
            doing: "writing unit tests".into(),
            ..Line::default()
        },
        ..Record::default()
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
