use super::*;
use serde_json::json;

fn week() -> Value {
    json!({"utilization": 99, "resets_at": "2026-11-09T07:00:00+00:00"})
}

#[test]
fn a_period_the_answer_lacks_is_a_limit_the_plan_does_not_have() {
    let named = |body: &Value| parse(body, Some("ultra".into())).unwrap();
    let missing = named(&json!({"seven_day": week()}));
    assert_eq!((missing.window, missing.window_reset), (None, None));
    assert_eq!(missing.kind.as_deref(), Some("ultra"));
    let null = named(&json!({"five_hour": null, "seven_day": week()}));
    assert_eq!(null.window, None);
    let idle =
        named(&json!({"five_hour": {"utilization": null, "resets_at": null}, "seven_day": week()}));
    assert_eq!((idle.window, idle.window_reset), (Some(0.0), None));
    assert_eq!(parse(&json!({"five_hour": null}), None), None);
}

#[cfg(target_os = "macos")]
fn stand_in(dir: &std::path::Path, body: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("security");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.to_str().unwrap().to_string()
}

#[cfg(target_os = "macos")]
#[test]
fn on_macos_the_login_is_read_through_the_security_command() {
    let dir = std::env::temp_dir().join(format!("prw-security-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ok = stand_in(
        &dir,
        r#"[ "$*" = "find-generic-password -s Claude Code-credentials -w" ] && echo '{"claudeAiOauth": {"accessToken": "t1", "subscriptionType": "max"}}'"#,
    );
    let raw = security_item(&ok, Duration::from_secs(60)).unwrap();
    assert_eq!(token_in(&raw).as_deref(), Some("t1"));
    assert_eq!(kind_in(&raw).as_deref(), Some("max"));
    let failing = stand_in(&dir, "exit 44");
    assert_eq!(security_item(&failing, Duration::from_secs(60)), None);
    assert_eq!(
        security_item("/nonexistent/security", Duration::from_secs(60)),
        None
    );
    let waiting = stand_in(&dir, "sleep 30");
    let at = Instant::now();
    assert_eq!(security_item(&waiting, Duration::from_millis(300)), None);
    assert!(at.elapsed() < Duration::from_secs(20), "ended at its limit");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_plan_type_is_the_logins_subscription_type() {
    let login = r#"{"claudeAiOauth": {"accessToken": "t", "subscriptionType": "max"}}"#;
    assert_eq!(kind_in(login).as_deref(), Some("max"));
    assert_eq!(kind_in("a-bare-token"), None);
    assert_eq!(kind_in(r#"{"claudeAiOauth": {"accessToken": "t"}}"#), None);
    let tiered = |tier: &str| {
        kind_in(&format!(
            r#"{{"claudeAiOauth": {{"subscriptionType": "max", "rateLimitTier": "{tier}"}}}}"#
        ))
    };
    assert_eq!(tiered("default_claude_max_20x").as_deref(), Some("ultra"));
    assert_eq!(tiered("default_claude_max_5x").as_deref(), Some("max"));
    assert_eq!(tiered("default_claude_max").as_deref(), Some("max"));
    assert_eq!(tiered("").as_deref(), Some("max"));
}

fn answering(status: &'static str, headers: &'static str) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let _request = stream.read(&mut [0; 2048]);
            let answer = format!(
                "HTTP/1.1 {status}\r\n{headers}Content-Length: 0\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(answer.as_bytes()).ok();
        }
    });
    address
}

#[test]
fn a_retry_after_in_seconds_or_as_a_date_is_the_time_to_wait_until() {
    assert_eq!(retry_after("120", 1_000), Some(1_120));
    assert_eq!(
        retry_after("Wed, 21 Oct 2015 07:28:00 GMT", 1_000),
        Some(1_445_412_480)
    );
    assert_eq!(retry_after("soon", 1_000), None);
}

#[test]
fn a_429_keeps_its_wait_between_five_minutes_and_two_hours() {
    std::env::set_var("PRW_NOW", "2026-12-02T10:00:00Z");
    let now = clock::now();
    let until = |headers| {
        std::env::set_var(
            "PRW_PLAN_ADDRESS",
            answering("429 Too Many Requests", headers),
        );
        match read() {
            Err(PlanError::Limited { until }) => until,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(until("Retry-After: 1200\r\n"), Some(now + 1200));
    assert_eq!(until("Retry-After: 100000\r\n"), Some(now + LONGEST_WAIT));
    assert_eq!(until("Retry-After: 1\r\n"), Some(now + SHORTEST_WAIT));
    assert_eq!(until(""), None);
    assert_eq!(PlanError::Limited { until: None }.to_string(), "HTTP 429");
}
