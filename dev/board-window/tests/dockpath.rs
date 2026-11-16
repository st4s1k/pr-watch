// A Dock start gets PATH=/usr/bin:/bin:/usr/sbin:/sbin; DockPath::fixed() appends the missing folders of BIN_DIRS.
use prw_dev::dockpath::DockPath;

#[test]
fn a_dock_path_gets_the_fixed_folders() {
    assert_eq!(
        DockPath::fixed("/usr/bin:/bin:/usr/sbin:/sbin", "/Users/me"),
        "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin:/Users/me/.local/bin"
    );
    assert_eq!(
        DockPath::fixed("", "/Users/me"),
        "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/Users/me/.local/bin"
    );
}

#[test]
fn a_terminal_path_is_kept() {
    let term = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/Users/me/.local/bin:/custom/bin";
    assert_eq!(DockPath::fixed(term, "/Users/me"), term);
}
