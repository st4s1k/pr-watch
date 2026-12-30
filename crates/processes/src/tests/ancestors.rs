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
