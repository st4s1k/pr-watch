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
