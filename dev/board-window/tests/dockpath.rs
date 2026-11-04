// A Dock start gets PATH=/usr/bin:/bin:/usr/sbin:/sbin; fixed() appends the missing folders of BIN_DIRS.
use prw_dev::dockpath::fixed;

#[test]
fn a_dock_path_gets_the_fixed_folders() {
    assert_eq!(
        fixed("/usr/bin:/bin:/usr/sbin:/sbin", "/Users/me"),
        "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin:/Users/me/.local/bin"
    );
    assert_eq!(
        fixed("", "/Users/me"),
        "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/Users/me/.local/bin"
    );
}

#[test]
fn a_terminal_path_is_kept() {
    let term = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/Users/me/.local/bin:/custom/bin";
    assert_eq!(fixed(term, "/Users/me"), term);
}
