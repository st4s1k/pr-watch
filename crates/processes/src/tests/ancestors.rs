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
