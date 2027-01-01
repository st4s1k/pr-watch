use super::super::Cli;
use super::*;

fn at(text: &str) -> i64 {
    clock::parse(text).unwrap()
}

fn reset_at(said: &str, written: i64) -> Reset {
    let hit = LimitHit {
        text: said.into(),
        at: Some(written),
    };
    hit.reset_at(written + 5 * clock::DAY)
}

#[test]
fn a_reset_of_the_hour_is_the_next_time_it_names_in_this_zone() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "120");
    let said = "You've hit your session limit · resets 9pm (Europe/Athens)";
    assert_eq!(
        reset_at(said, at("2026-11-05T10:00:00Z")),
        Reset::Named(at("2026-11-05T19:00:00Z"))
    );
    assert_eq!(
        reset_at(said, at("2026-11-05T20:00:00Z")),
        Reset::Named(at("2026-11-06T19:00:00Z"))
    );
}

#[test]
fn a_reset_with_a_date_and_minutes_reads_and_a_misread_one_is_an_hour_on() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let since = at("2026-10-08T10:00:00Z");
    assert_eq!(
        reset_at(
            "You've hit your weekly limit · resets Oct 12 at 8:30am (UTC)",
            since
        ),
        Reset::Named(at("2026-10-12T08:30:00Z"))
    );
    assert_eq!(
        reset_at("Claude AI usage limit reached|1791000000", since),
        Reset::Guessed(since + NO_TIME),
        "an epoch past a week is misread"
    );
    assert_eq!(
        reset_at(
            "Claude AI usage limit reached|1791000000",
            at("2026-10-03T00:00:00Z")
        ),
        Reset::Named(1_791_000_000)
    );
    assert_eq!(
        reset_at("You've reached your Fable limit.", since),
        Reset::Guessed(since + NO_TIME)
    );
    assert_eq!(
        reset_at("resets Feb 30 at 8am", since),
        Reset::Guessed(since + NO_TIME)
    );
}

#[test]
fn a_hit_with_no_time_of_its_own_counts_from_when_it_was_seen() {
    let hit = LimitHit {
        text: "You've reached your Fable limit.".into(),
        at: None,
    };
    let seen = at("2026-10-08T10:00:00Z");
    assert_eq!(
        hit.reset_at(seen),
        Reset::Guessed(at("2026-10-08T11:00:00Z"))
    );
}

#[test]
fn an_agy_logs_last_answer_is_its_quota_error() {
    let dir = prw_types::fresh_dir("prw-limit-agy");
    let path = dir.join("transcript_full.jsonl");
    std::fs::write(
        &path,
        r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"ERROR","error":"RESOURCE_EXHAUSTED: quota exceeded","created_at":"2026-12-04T23:26:51Z","content":""}"#,
    )
    .unwrap();
    let hit = LimitHit::last_in(&SessionLog::at(Cli::Agy, path)).expect("agy limit found");
    assert!(hit.text.contains("RESOURCE_EXHAUSTED"), "{}", hit.text);
    assert_eq!(hit.at, Some(at("2026-12-04T23:26:51Z")));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn agy_log_limit_matches_http_429_and_ignores_ticket_key_429() {
    let dir = prw_types::fresh_dir("prw-limit-agy-429");
    let http_429 = dir.join("http_429.jsonl");
    std::fs::write(
        &http_429,
        r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"ERROR","error":"HTTP 429","created_at":"2026-12-31T20:00:00Z","content":""}"#,
    )
    .unwrap();
    let hit =
        LimitHit::last_in(&SessionLog::at(Cli::Agy, http_429)).expect("HTTP 429 error must match");
    assert_eq!(hit.text, "HTTP 429");

    let ticket_err = dir.join("ticket_err.jsonl");
    std::fs::write(
        &ticket_err,
        r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"ERROR","error":"command failed for ABC-4291","created_at":"2026-12-31T20:01:00Z","content":""}"#,
    )
    .unwrap();
    assert_eq!(
        LimitHit::last_in(&SessionLog::at(Cli::Agy, ticket_err)),
        None
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn agy_screen_limit_ignores_tui_chrome_and_numbers_but_matches_real_banners() {
    let provider = Cli::Agy.provider();
    for ignored in [
        "● Running (pr-watch jira changes ABC-4291) (ctrl+o to expand)",
        "● Read(crates/core/src/cli/agy.rs) quota rate limit 429",
        "○ Thinking about quota and rate limit for #4290",
        "… checking port :4291 and HTTP 429 handling",
        "└ Error: 429 Too Many Requests: quota exceeded",
        "├ RESOURCE_EXHAUSTED: quota exceeded",
        "│ HTTP 429 Too Many Requests",
        "> check quota and rate limit on ABC-4291",
        "❯ fix #4290 and :4291",
        "⠋ Running tests for HTTP 429",
        "Check the quota before starting another pass",
        "This PR touches rate limit config for issue #4290",
        "Listening on :4291 with 429 items queued",
        "Error: failed to load ticket ABC-4291",
    ] {
        let lines = vec![ignored.to_string()];
        assert_eq!(
            provider.limit_hit(&LimitSource::Screen(&lines)),
            None,
            "must ignore: {ignored}"
        );
    }

    for banner in [
        "Error: 429 Too Many Requests: quota exceeded",
        "RESOURCE_EXHAUSTED: quota exceeded",
        "You've hit your usage limit",
        "API error: HTTP 429",
        "429 Too Many Requests",
        "Quota exceeded for model",
        "Rate limit exceeded",
    ] {
        let lines = vec![banner.to_string()];
        assert!(
            provider.limit_hit(&LimitSource::Screen(&lines)).is_some(),
            "must match: {banner}"
        );
    }
}

#[test]
fn claude_subscription_refusal_matches_screen_and_ignores_tool_output() {
    let refusal_screen: Vec<String> = [
        "Claude Code can't use your Claude subscription",
        "Your subscription has ended or payment is past due.",
        "> Once fixed, send a message",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let hit = LimitHit::refusal_on_screen(Cli::Claude, &refusal_screen)
        .expect("must detect Claude subscription refusal");
    assert!(hit.to_lowercase().contains("subscription"), "{hit}");
    assert_eq!(LimitHit::refusal_on_screen(Cli::Agy, &refusal_screen), None);

    let paired_screen: Vec<String> = [
        "Your Claude subscription has ended.",
        "> Once fixed, send a message",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert!(LimitHit::refusal_on_screen(Cli::Claude, &paired_screen).is_some());

    let tool_output: Vec<String> = [
        "● Read(crates/core/src/cli/claude.rs)",
        "  ⎿  let msg = \"Claude Code can't use your Claude subscription\";",
        "     assert!(msg.contains(\"Once fixed, send a message\"));",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(
        LimitHit::refusal_on_screen(Cli::Claude, &tool_output),
        None,
        "must not false-positive on code or tool output"
    );
}

#[test]
fn claude_login_answer_marks_inactive_subscription_signed_out() {
    use crate::cli::claude::Claude;
    use crate::cli::loginstatus::LoginStatus;

    for raw in [
        r#"{"loggedIn":true,"subscriptionStatus":"past_due"}"#,
        r#"{"loggedIn":true,"subscriptionStatus":"canceled"}"#,
        r#"{"loggedIn":true,"hasActiveSubscription":false}"#,
        r#"{"loggedIn":true,"authMethod":"claudeai","subscriptionType":null}"#,
        r#"{"loggedIn":true,"authMethod":"claudeai","subscriptionType":"free"}"#,
    ] {
        assert!(
            matches!(Claude::login_answer(raw), LoginStatus::SignedOut(_)),
            "{raw}"
        );
    }
    assert!(matches!(
        Claude::login_answer(r#"{"loggedIn":true,"subscriptionType":"max"}"#),
        LoginStatus::SignedIn(_, _)
    ));
    assert!(matches!(
        Claude::login_answer(r#"{"loggedIn":true}"#),
        LoginStatus::SignedIn(_, _)
    ));
}
