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
