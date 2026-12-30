use super::Handles;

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
fn handles_has_no_unsafe_code_and_forbids_unsafe_code() {
    let source = include_str!("../handles.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "handles.rs must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "handles.rs must forbid unsafe_code"
    );
}

#[test]
fn uninherit_std_succeeds_without_panicking() {
    Handles::uninherit_std();
}

#[cfg(windows)]
#[test]
fn uninherit_clears_inherit_flag_on_an_open_handle() {
    use std::fs::File;
    use std::os::windows::io::AsHandle;
    use win_handles_sys::{get_handle_information, set_handle_information, HandleFlags};

    let path = std::env::temp_dir().join(format!("prw-handles-test-{}.tmp", std::process::id()));
    let file = match File::create(&path) {
        Ok(file) => file,
        Err(why) => panic!("create temp file {}: {why}", path.display()),
    };
    if let Err(why) = set_handle_information(&file, HandleFlags::INHERIT, HandleFlags::INHERIT) {
        panic!("set inherit flag: {why}");
    }
    let before = match get_handle_information(&file) {
        Ok(flags) => flags,
        Err(why) => panic!("read inherit flag before: {why}"),
    };
    assert!(before.contains(HandleFlags::INHERIT));

    Handles::uninherit(file.as_handle());

    let after = match get_handle_information(&file) {
        Ok(flags) => flags,
        Err(why) => panic!("read inherit flag after: {why}"),
    };
    drop(file);
    let _ = std::fs::remove_file(&path);
    assert!(!after.contains(HandleFlags::INHERIT));
}
