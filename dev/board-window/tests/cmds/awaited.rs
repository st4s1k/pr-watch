use prw_dev::cmds::systemtest::awaited::named;
use prw_dev::control::HostSessions;
use std::path::{Path, PathBuf};

const LINUX: &str = "prw-linux-test-";
const WINDOWS: &str = "prw-windows-test-";

fn long_folder(letter: char, tail: &str) -> PathBuf {
    let head: String = std::iter::repeat_n(letter, 40).collect();
    PathBuf::from(format!("/w/{head}{tail}"))
}

#[test]
fn a_long_folder_name_keeps_its_session_socket_under_the_limit() {
    let sessions = HostSessions::direct_at(PathBuf::from("/Users/developer/.pr-watch-dev/h"));
    for lane in ["tools", "refactor"] {
        let name = named(WINDOWS, lane, &long_folder('a', ""));
        assert_eq!(sessions.sock_path_refusal(&name), None, "{name}");
    }
}

#[test]
fn folders_that_share_their_first_letters_get_different_names() {
    let one = named(LINUX, "tools", &long_folder('a', "-one"));
    let two = named(LINUX, "tools", &long_folder('a', "-two"));
    assert_ne!(one, two);
}

#[test]
fn a_short_folder_name_stays_whole_in_the_name() {
    let name = named(LINUX, "tools", Path::new("/w/mac-halves"));
    assert!(
        name.starts_with("prw-linux-test-tools-mac-halves-"),
        "{name}"
    );
}
