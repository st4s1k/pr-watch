use std::fs;

use prw_core::cli::Cli;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::SessionLog;

#[test]
fn export_redacts_secrets_in_title_facts_commands_and_turns() {
    let dir = fresh_dir("prw-sessionlog-redact");
    let state_dir = StateDir::new(&dir);
    let log_file = dir.join("transcript.jsonl");

    let gh_tok = concat!("ghp_", "abcdefghijklmnopqrstuvwx");
    let atctt = concat!("ATCTT", "3xFfGF0aBcDeFgHiJkLmNoPqR==");
    let jwt = concat!(
        "eyJ",
        "hbGciOiJIUzI1NiJ9.",
        "eyJ",
        "zdWIiOiIxMjM0NTY3ODkwIn0.",
        "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"
    );
    let bearer_tok = "tokValue1234567890";
    let basic_b64 = "dXNlcjpwYXNz";
    let pem_key = concat!(
        "-----BEGIN ",
        "PRIVATE KEY-----\n",
        "MIIEvQIBADANBgkqhkiG9w0BAQ\n",
        "-----END ",
        "PRIVATE KEY-----"
    );

    let entries = [
        json!({
            "step_index": 0,
            "source": "USER_EXPLICIT",
            "type": "USER_INPUT",
            "status": "DONE",
            "created_at": "2026-12-04T23:26:39Z",
            "content": format!("<USER_REQUEST>\nCheck {gh_tok} and https://host.test/x?api_key=k999\n</USER_REQUEST>")
        }),
        json!({
            "step_index": 1,
            "source": "MODEL",
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": "2026-12-04T23:26:51Z",
            "tool_calls": [
                {
                    "name": "read_file",
                    "args": {"Path": "https://host.test/file?Token=tok123"}
                },
                {
                    "name": "run_command",
                    "args": {
                        "CommandLine": format!("curl -H \"Authorization: Basic {basic_b64}\" https://host.test"),
                        "toolSummary": format!("Call with Authorization: Bearer {bearer_tok}")
                    }
                }
            ]
        }),
        json!({
            "step_index": 2,
            "source": "MODEL",
            "type": "GENERIC",
            "status": "DONE",
            "created_at": "2026-12-04T23:26:59Z",
            "content": format!("key output:\n{pem_key}\nref {atctt}")
        }),
        json!({
            "step_index": 3,
            "source": "MODEL",
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": "2026-12-04T23:27:10Z",
            "content": format!("Returned {jwt}.")
        }),
    ];
    let raw = entries
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&log_file, raw).unwrap();

    let title = format!("Review with {atctt}");
    let facts = vec![
        ("Token", "raw-fact-token".to_string()),
        ("Repo", "https://me:hunter2@host.test/org/repo".to_string()),
    ];
    let out = SessionLog {
        name: "sess",
        cli: Cli::Agy,
        log: &log_file,
        title: &title,
        facts: &facts,
    }
    .export(&state_dir, 1_800_000_000)
    .unwrap();

    let md = fs::read_to_string(&out).unwrap();
    for secret in [
        gh_tok,
        atctt,
        jwt,
        bearer_tok,
        basic_b64,
        "k999",
        "tok123",
        "raw-fact-token",
        "hunter2",
        "MIIEvQIBADANBgkqhkiG9w0BAQ",
    ] {
        assert!(
            !md.contains(secret),
            "exported markdown leaked {secret}:\n{md}"
        );
    }
    assert!(md.contains("# Review with <secret>"), "{md}");
    assert!(md.contains("- **Token:** <secret>"), "{md}");
    assert!(
        md.contains("- **Repo:** https://<secret>@host.test/org/repo"),
        "{md}"
    );
    assert!(
        md.contains("**read_file** `https://host.test/file?Token=<secret>`"),
        "{md}"
    );
    assert!(
        md.contains("**Command**: Call with Authorization: Bearer <secret>"),
        "{md}"
    );
    assert!(
        md.contains("```sh\ncurl -H \"Authorization: Basic <secret>\" https://host.test\n```"),
        "{md}"
    );
    assert!(md.contains("Returned <secret>."), "{md}");
}
