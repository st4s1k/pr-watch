use super::*;

#[test]
#[ignore = "the child of the_ancestors_start_with_the_parent_and_go_further_up"]
fn a_child_that_waits() {
    let _ = std::io::Read::read(&mut std::io::stdin(), &mut [0u8; 1]);
}

#[test]
#[allow(clippy::disallowed_methods)]
fn the_ancestors_start_with_the_parent_and_go_further_up() {
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "ancestors::tests::a_child_that_waits",
            "--exact",
            "--ignored",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let found = Ancestors::of(child.id());
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(found.first(), Some(&std::process::id()));
    assert!(found.len() > 1, "{found:?}");
}

#[test]
fn peer_pids_excludes_zero_and_self_without_duplicates() {
    let own = std::process::id();
    let peers = Ancestors::peer_pids(own);
    assert!(!peers.contains(&0), "{peers:?}");
    assert!(!peers.contains(&own), "{peers:?}");
    let unique: std::collections::HashSet<u32> = peers.iter().copied().collect();
    assert_eq!(unique.len(), peers.len(), "{peers:?}");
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
fn macos_parent_avoids_unsafe_zeroed_init() {
    let source = include_str!("../ancestors.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("mem::zeroed") && has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "ancestors.rs must not use unsafe std::mem::zeroed, found: {hits:?}"
    );
    let own_ancestors = Ancestors::of(std::process::id());
    assert!(!own_ancestors.is_empty(), "{own_ancestors:?}");
}

fn fn_blocks<'a>(source: &'a str, signature: &str) -> Vec<&'a str> {
    let mut blocks = Vec::new();
    let mut rest = source;
    while let Some(from) = rest.find(signature) {
        let slice = &rest[from..];
        let to = slice[1..]
            .find("\n    #[")
            .or_else(|| slice[1..].find("\n    fn "))
            .or_else(|| slice[1..].find("\n    pub fn "))
            .or_else(|| slice[1..].find("\n}"))
            .map_or(slice.len(), |at| at + 1);
        blocks.push(&slice[..to]);
        rest = &slice[to..];
    }
    blocks
}

#[test]
fn macos_parent_has_no_unsafe_code() {
    let source = include_str!("../ancestors.rs");
    let parents = fn_blocks(source, "fn parent(");
    assert!(!parents.is_empty(), "ancestors.rs must define fn parent");
    let hits: Vec<(usize, &str)> = parents
        .into_iter()
        .flat_map(str::lines)
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "Ancestors::parent must have no unsafe code, found: {hits:?}"
    );
    #[cfg(unix)]
    {
        let own_ancestors = Ancestors::of(std::process::id());
        assert_eq!(
            own_ancestors.first(),
            Some(&std::os::unix::process::parent_id())
        );
    }
    assert_eq!(Ancestors::of(u32::MAX), Vec::<u32>::new());
}

#[test]
fn unix_peer_pids_has_no_unsafe_code_and_forbids_unsafe_on_non_windows() {
    let source = include_str!("../ancestors.rs");
    let unix_section = source
        .split("#[cfg(unix)]")
        .nth(1)
        .and_then(|rest| rest.split("#[cfg(windows)]").next())
        .expect("ancestors.rs must define #[cfg(unix)] peer_pids");
    let hits: Vec<(usize, &str)> = unix_section
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "unix peer_pids must have no unsafe code, found: {hits:?}"
    );
    assert!(
        source.contains("#![cfg_attr(not(windows), forbid(unsafe_code))]"),
        "ancestors.rs must forbid unsafe_code on non-Windows targets"
    );
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let all = Ancestors::peer_pids(u32::MAX);
        let pgid = u32::try_from(
            rustix::process::getpgid(None)
                .unwrap()
                .as_raw_nonzero()
                .get(),
        )
        .unwrap();
        let sid = u32::try_from(
            rustix::process::getsid(None)
                .unwrap()
                .as_raw_nonzero()
                .get(),
        )
        .unwrap();
        assert!(all.contains(&pgid), "{all:?} missing pgid {pgid}");
        assert!(all.contains(&sid), "{all:?} missing sid {sid}");
        assert!(!Ancestors::peer_pids(pgid).contains(&pgid));
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "the child of linux_peer_pids_handles_zero_namespace_ids_without_rustix_ub"]
fn linux_peer_pids_in_namespace_child() {
    let peers = Ancestors::peer_pids(std::process::id());
    assert!(!peers.contains(&0), "{peers:?}");
}

#[test]
#[allow(clippy::disallowed_methods)]
fn linux_peer_pids_handles_zero_namespace_ids_without_rustix_ub() {
    assert_eq!(
        Ancestors::peer_pids_from_proc_stat(1, "1 (pr-watch) R 0 0 0 0 -1\n"),
        Vec::<u32>::new()
    );
    assert_eq!(
        Ancestors::peer_pids_from_proc_stat(42, "42 (a) b) S 10 20 30 0 -1\n"),
        vec![20, 30]
    );
    assert_eq!(
        Ancestors::peer_pids_from_proc_stat(20, "42 (a) b) S 10 20 30 0 -1\n"),
        vec![30]
    );
    assert_eq!(
        Ancestors::peer_pids_from_proc_stat(42, "42 (a) b) S 10 20 20 0 -1\n"),
        vec![20]
    );

    #[cfg(target_os = "linux")]
    {
        let probe = std::process::Command::new("unshare")
            .args(["-Urpf", "true"])
            .output();
        if let Ok(out) = probe {
            if out.status.success() {
                let exe = std::env::current_exe().unwrap();
                let child = std::process::Command::new("unshare")
                    .arg("-Urpf")
                    .arg(&exe)
                    .args([
                        "ancestors::tests::linux_peer_pids_in_namespace_child",
                        "--exact",
                        "--ignored",
                    ])
                    .output()
                    .unwrap();
                assert!(
                    child.status.success(),
                    "unshare child failed: {}",
                    String::from_utf8_lossy(&child.stderr)
                );
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_responsible_process_is_found_for_a_live_process() {
    let own = std::process::id();
    let responsible = crate::responsible::Responsible::of(own);
    assert!(responsible.is_some(), "no responsible process for {own}");
    assert_eq!(crate::responsible::Responsible::of(u32::MAX), None);
}
