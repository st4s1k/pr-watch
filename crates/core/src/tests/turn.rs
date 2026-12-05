use std::path::Path;
use std::time::Duration;

use serde_json::{json, Value};

use crate::cli::modelflags::ModelFlags;
use crate::cli::Cli;
use crate::turn::{agy_args, agy_response, Turn};

#[test]
fn agy_turn_args_pass_json_timeout_no_slash_and_read_only_settings() {
    let flags = ModelFlags {
        model: "gemini-4-neon".into(),
        effort: String::new(),
        orchestrator: Some(json!({"enabled": true, "executorModel": "gemini-4-neon"})),
    };
    let turn = Turn {
        cli: Cli::Agy,
        name: "PR Watch · sorting subtasks",
        prompt: "sort PRJ-11",
        folder: Path::new("/work/state"),
        flags: &flags,
        limit: Duration::from_secs(90),
    };
    let args = agy_args(&turn);
    assert!(args.windows(2).any(|w| w == ["-p", "sort PRJ-11"]));
    assert!(args.windows(2).any(|w| w == ["--output-format", "json"]));
    assert!(args.windows(2).any(|w| w == ["--print-timeout", "90s"]));
    assert!(args.contains(&"--disable-slash-commands".to_string()));
    assert!(args.windows(2).any(|w| w == ["--model", "gemini-4-neon"]));
    assert!(!args.contains(&"--effort".to_string()));
    let pos = args.iter().position(|a| a == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&args[pos + 1]).unwrap();
    assert_eq!(settings["trustedWorkspaces"], json!(["/work/state"]));
    assert_eq!(settings["permissions"]["deny"], json!(["command(*)"]));
    assert_eq!(settings["orchestrator"]["enabled"], true);
}

#[test]
fn agy_response_reads_the_json_response_field_or_falls_back_to_raw() {
    assert_eq!(
        agy_response(r#"{"response":"{\"PRJ-11\": {\"for\": \"you\"}}"}"#),
        r#"{"PRJ-11": {"for": "you"}}"#
    );
    assert_eq!(agy_response("plain text"), "plain text");
}
