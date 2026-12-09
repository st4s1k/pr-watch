use super::dev_path;

#[test]
fn dev_path_adds_homebrew_to_launchd_path() {
    let fixed = dev_path("/usr/bin:/bin:/usr/sbin:/sbin", "/Users/tester");
    assert!(
        fixed.split(':').any(|p| p == "/opt/homebrew/bin"),
        "{fixed}"
    );
}
