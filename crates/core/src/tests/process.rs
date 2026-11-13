use super::{reason, run};
use std::process::Command;
use std::time::Duration;

#[test]
fn the_reason_is_the_error_line_not_the_blank_line_or_usage_after_it() {
    let err = "unknown flag: --hostname\n\nUsage:  gh release download [<tag>] [flags]\n\nFlags:\n  -D, --dir string\n\n";
    assert_eq!(reason(err, "", "gh"), "unknown flag: --hostname");
}

#[test]
fn a_refused_push_keeps_its_to_line_the_bang_line_and_the_remote_lines_on_one_line() {
    let err = "To https://github.com/acme/orders.git\n ! [remote rejected] HEAD -> feature/ABC-5370 (refusing to allow an OAuth App to update workflow `ci.yml` without `workflow` scope)\nerror: failed to push some refs\nremote: error: GH013\nhint: nothing\n";
    let line = reason(err, "", "git");
    assert!(!line.contains('\n'), "{line}");
    assert!(
        line.starts_with("To https://github.com/acme/orders.git ! [remote rejected] HEAD"),
        "{line}"
    );
    assert!(line.ends_with("remote: error: GH013"), "{line}");
    assert!(
        !line.contains("hint:") && !line.contains("failed to push"),
        "{line}"
    );
}

#[test]
fn a_refused_push_is_cut_at_300_characters() {
    let err = format!("To https://x\n ! [remote rejected] {}\n", "a".repeat(400));
    assert_eq!(reason(&err, "", "git").chars().count(), 300);
}

#[test]
fn a_silent_failure_says_the_program_failed() {
    assert_eq!(reason("\n  \n", "", "gh"), "gh failed");
}

#[test]
fn a_422_answer_body_gives_its_message_and_errors() {
    let mut command = Command::new("sh");
    command.args([
            "-c",
            r#"echo '{"message":"Unprocessable Entity","errors":["Line must be part of the diff","Path is invalid"]}'; echo 'gh: Unprocessable Entity (HTTP 422)' >&2; exit 1"#,
        ]);
    let said = match run(command, "gh", Duration::from_secs(10)) {
        Err(super::Failed::Said(line)) => line,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert_eq!(
            said,
            "gh: Unprocessable Entity (HTTP 422): Unprocessable Entity (Line must be part of the diff; Path is invalid)"
        );
}
