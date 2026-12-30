use super::*;

#[test]
fn alive_is_true_for_the_current_process() {
    assert!(Computer::alive(std::process::id()));
}

#[test]
fn alive_rejects_zero_and_out_of_range_pids() {
    assert!(!Computer::alive(0));
    assert!(!Computer::alive(u32::MAX));
    assert!(!Computer::alive(i32::MAX.cast_unsigned() + 1));
}

#[test]
#[allow(clippy::disallowed_methods)]
fn alive_is_false_for_a_child_that_ended() {
    #[cfg(unix)]
    let mut child = std::process::Command::new("sh")
        .args(["-c", "exit 0"])
        .spawn()
        .unwrap();
    #[cfg(windows)]
    let mut child = std::process::Command::new("cmd")
        .args(["/C", "exit", "0"])
        .spawn()
        .unwrap();
    let pid = child.id();
    let status = child.wait().unwrap();
    assert!(status.success());
    assert!(!Computer::alive(pid));
}

#[test]
#[cfg(windows)]
#[allow(clippy::disallowed_methods)]
fn alive_is_false_for_a_child_that_ended_with_code_259() {
    let mut child = std::process::Command::new("cmd")
        .args(["/C", "exit", "259"])
        .spawn()
        .unwrap();
    let pid = child.id();
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(259));
    assert!(!Computer::alive(pid));
}

#[test]
#[cfg(unix)]
fn the_own_cpu_grows_while_the_process_works() {
    let before = Computer::own_cpu().unwrap();
    let mut sum = 0u64;
    while Computer::own_cpu().unwrap() <= before {
        for step in 0..100_000u64 {
            sum = std::hint::black_box(sum.wrapping_add(step));
        }
    }
    assert!(Computer::own_cpu().unwrap() > before, "{sum}");
}

#[test]
fn the_time_since_an_unknown_reading_is_unknown() {
    assert_eq!(Computer::thread_cpu_since(None), None);
}

#[test]
#[cfg(unix)]
fn a_sleeping_thread_uses_less_processor_time_than_it_sleeps() {
    let began = Computer::thread_cpu();
    std::thread::sleep(Duration::from_millis(50));
    assert!(Computer::thread_cpu_since(began).unwrap() < Duration::from_millis(50));
}

#[test]
#[cfg(unix)]
#[allow(clippy::disallowed_methods)]
fn the_child_cpu_grows_after_a_child_program_works() {
    let before = Computer::child_cpu().unwrap();
    let status = std::process::Command::new("awk")
        .arg("BEGIN { for (i = 0; i < 1000000; i++) s += i }")
        .status()
        .unwrap();
    assert!(status.success());
    assert!(Computer::child_cpu().unwrap() > before);
}

#[test]
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn the_own_memory_is_there_and_not_nothing() {
    assert!(Computer::own_footprint().unwrap() > 0);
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

fn fn_slice<'a>(source: &'a str, needle: &str) -> &'a str {
    let Some(start) = source.find(needle) else {
        panic!("missing {needle} in computer.rs");
    };
    let tail = &source[start..];
    let mut depth = 0usize;
    let mut opened = false;
    for (idx, ch) in tail.char_indices() {
        if ch == '{' {
            depth += 1;
            opened = true;
        } else if ch == '}' {
            depth -= 1;
            if opened && depth == 0 {
                return &tail[..=idx];
            }
        }
    }
    panic!("unclosed block for {needle} in computer.rs");
}

#[test]
#[cfg(unix)]
fn user_id_matches_current_user_uid() {
    use std::os::unix::fs::MetadataExt;

    let path = std::env::temp_dir().join(format!("prw-types-uid-{}", std::process::id()));
    if let Err(err) = std::fs::File::create(&path) {
        panic!("create temp file {}: {err}", path.display());
    }
    let meta = match std::fs::metadata(&path) {
        Ok(meta) => meta,
        Err(err) => {
            let _ = std::fs::remove_file(&path);
            panic!("metadata {}: {err}", path.display());
        }
    };
    if let Err(err) = std::fs::remove_file(&path) {
        panic!("remove temp file {}: {err}", path.display());
    }
    assert_eq!(Computer::user_id(), meta.uid());

    let source = include_str!("../computer.rs");
    let slice = fn_slice(source, "#[cfg(unix)]\n    pub fn user_id() -> u32");
    assert!(
        !slice.lines().any(has_unsafe_token),
        "user_id must not use unsafe code"
    );
}

#[test]
fn unix_alive_has_no_unsafe_code() {
    let source = include_str!("../computer.rs");
    let slice = fn_slice(source, "#[cfg(unix)]\n    pub fn alive(pid: u32) -> bool");
    assert!(
        !slice.lines().any(has_unsafe_token),
        "unix alive must not use unsafe code"
    );
}

#[test]
fn windows_alive_has_no_unsafe_code() {
    let source = include_str!("../computer.rs");
    let slice = fn_slice(
        source,
        "#[cfg(windows)]\n    pub fn alive(pid: u32) -> bool",
    );
    assert!(
        !slice.lines().any(has_unsafe_token),
        "windows alive must not use unsafe code"
    );
    assert!(
        !source.contains("CloseHandle"),
        "computer.rs must not call CloseHandle directly"
    );
}

#[test]
fn cpu_used_has_no_unsafe_code() {
    let source = include_str!("../computer.rs");
    let slice = fn_slice(source, "fn cpu_used(");
    assert!(
        !slice.lines().any(has_unsafe_token),
        "cpu_used must not use unsafe code"
    );
    assert!(
        !source.contains("libc::getrusage") && !source.contains("libc::rusage"),
        "computer.rs must not reference libc::getrusage or libc::rusage"
    );
}

#[test]
fn thread_cpu_used_has_no_unsafe_code() {
    let source = include_str!("../computer.rs");
    let slice = fn_slice(source, "fn thread_cpu_used()");
    assert!(
        !slice.lines().any(has_unsafe_token),
        "thread_cpu_used must not use unsafe code"
    );
    assert!(
        !source.contains("libc::clock_gettime") && !source.contains("libc::timespec"),
        "computer.rs must not reference libc::clock_gettime or libc::timespec"
    );
}

#[test]
#[cfg(unix)]
fn thread_cpu_grows_while_thread_works() {
    let Some(before) = Computer::thread_cpu() else {
        panic!("thread_cpu returned None on unix");
    };
    let mut sum = 0u64;
    let now = loop {
        for step in 0..100_000u64 {
            sum = std::hint::black_box(sum.wrapping_add(step));
        }
        let Some(current) = Computer::thread_cpu() else {
            panic!("thread_cpu returned None on unix");
        };
        if current > before {
            break current;
        }
    };
    assert!(now > before, "{sum}");
}

#[test]
fn footprint_bytes_has_no_unsafe_code() {
    let source = include_str!("../computer.rs");
    let slice = fn_slice(
        source,
        "#[cfg(target_os = \"macos\")]\nfn footprint_bytes()",
    );
    assert!(
        !slice.lines().any(has_unsafe_token),
        "footprint_bytes must not use unsafe code"
    );
    assert!(
        !source.contains("libc::proc_pid_rusage") && !source.contains("libc::rusage_info_v2"),
        "computer.rs must not reference libc::proc_pid_rusage or libc::rusage_info_v2"
    );
}
