#[cfg(unix)]
#[test]
fn a_program_whose_end_was_waited_for_keeps_its_pid_and_status_until_it_is_reaped() {
    use rustix::process::{test_kill_process, Pid};

    use super::Program;

    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "sleep 0.2; exit 7"])
        .spawn()
        .unwrap();
    let pid = Pid::from_raw(i32::try_from(child.id()).unwrap()).unwrap();

    Program::wait_for_end(&mut child);

    assert!(test_kill_process(pid).is_ok(), "its pid is still its own");
    assert_eq!(child.try_wait().unwrap().unwrap().code(), Some(7));
    assert!(test_kill_process(pid).is_err(), "now it is reaped");
}

#[cfg(unix)]
#[test]
fn ended_and_not_reaped_returns_false_for_zero_pid() {
    assert!(!super::ended_and_not_reaped(0));
}

fn has_unsafe_token(line: &str) -> bool {
    let mut rest = line;
    while let Some(pos) = rest.find("unsafe") {
        let before_ok = pos == 0
            || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric()
                && rest.as_bytes()[pos - 1] != b'_';
        let after = &rest[pos + "unsafe".len()..];
        let after_ok = after
            .as_bytes()
            .first()
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
        if before_ok && after_ok {
            let trimmed_after = after.trim_start();
            if trimmed_after.starts_with('{')
                || trimmed_after.starts_with("fn ")
                || trimmed_after.starts_with("impl ")
                || trimmed_after.starts_with("trait ")
            {
                return true;
            }
        }
        rest = after;
    }
    false
}

#[test]
fn program_has_no_unsafe_code_and_forbids_unsafe_code() {
    let source = include_str!("../program.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "program.rs must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "program.rs must forbid unsafe_code"
    );
}
