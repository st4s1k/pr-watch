use super::*;

fn shell(script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]);
    command
}

#[test]
fn a_call_past_its_limit_is_killed_and_a_failed_one_says_its_first_line() {
    let slow = run(shell("sleep 5"), "sh", Duration::from_millis(100));
    assert_eq!(slow, Err(Failed("sh took too long".into())));
    let said = run(
        shell("echo 'no way' >&2; exit 3"),
        "sh",
        Duration::from_secs(5),
    );
    assert_eq!(said, Err(Failed("no way".into())));
    let fine = run(shell("echo hello"), "sh", Duration::from_secs(5));
    assert_eq!(fine, Ok("hello\n".into()));
}

#[test]
fn a_read_answers_an_allowed_code_and_ends_at_its_limit() {
    let allowed = read(
        shell("echo out; exit 1"),
        "sh",
        Duration::from_secs(5),
        &[1],
    );
    assert_eq!(allowed, Ok((1, "out\n".into())));
    let refused = read(shell("echo out; exit 1"), "sh", Duration::from_secs(5), &[]);
    assert!(refused.is_err());
    let slow = read(shell("sleep 5"), "sh", Duration::from_millis(100), &[1]);
    assert_eq!(slow, Err(Failed("sh took too long".into())));
}

#[test]
fn non_utf8_output_is_kept_lossily() {
    let out = run(shell("printf 'a\\377b\\n'"), "sh", Duration::from_secs(5));
    assert_eq!(out, Ok("a\u{fffd}b\n".into()));
}
