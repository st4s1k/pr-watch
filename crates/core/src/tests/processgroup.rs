use super::*;

#[test]
fn target_pgid_rejects_zero_one_overflow_and_own_pgrp_and_allows_other_valid_pgid() {
    let own = Pid::from_raw(42).unwrap();
    assert_eq!(ProcessGroup::target_pgid(0, own), None);
    assert_eq!(ProcessGroup::target_pgid(1, own), None);
    assert_eq!(ProcessGroup::target_pgid(u32::MAX, own), None);
    assert_eq!(
        ProcessGroup::target_pgid(i32::MAX.cast_unsigned() + 1, own),
        None
    );
    assert_eq!(ProcessGroup::target_pgid(42, own), None);
    assert_eq!(ProcessGroup::target_pgid(43, own), Pid::from_raw(43));
}

#[test]
fn force_ignores_zero_one_overflow_and_own_pgrp() {
    let own = u32::try_from(rustix::process::getpgrp().as_raw_pid()).unwrap();
    ProcessGroup::force(0);
    ProcessGroup::force(1);
    ProcessGroup::force(u32::MAX);
    ProcessGroup::force(own);
}

#[test]
fn processgroup_does_not_call_libc_getpgrp() {
    let source = include_str!("../processgroup.rs");
    assert!(
        !source.contains("libc::getpgrp"),
        "processgroup.rs must not call unsafe libc::getpgrp"
    );
}

#[test]
#[allow(clippy::disallowed_methods)]
fn force_terminates_child_in_its_own_process_group() {
    use std::os::unix::process::{CommandExt, ExitStatusExt};

    let mut child = std::process::Command::new("sleep")
        .arg("60")
        .process_group(0)
        .spawn()
        .unwrap();
    let pid = child.id();
    ProcessGroup::force(pid);
    let status = child.wait().unwrap();
    assert_eq!(
        status.signal(),
        Some(rustix::process::Signal::KILL.as_raw())
    );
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
fn processgroup_has_no_unsafe_code_and_forbids_unsafe_code() {
    let source = include_str!("../processgroup.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "processgroup.rs must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "processgroup.rs must forbid unsafe_code"
    );
}
