use testprograms::ProcessGroup;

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
fn processgroup_uses_safe_getpid_and_ignores_own_pid() {
    let source = include_str!("../src/processgroup.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("getpid") && has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "processgroup.rs must not call unsafe getpid, found: {hits:?}"
    );
    assert!(
        !source.contains("libc::getpid"),
        "processgroup.rs must not call libc::getpid"
    );
    ProcessGroup(0).kill();
    ProcessGroup(1).kill();
    ProcessGroup(std::process::id()).kill();
}
