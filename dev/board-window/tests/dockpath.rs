use std::fs;
use std::path::{Path, PathBuf};

use prw_dev::dockpath::DockPath;

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("prw-dockpath-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).ok();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn a_dock_path_gets_the_fixed_folders() {
    assert_eq!(
        DockPath::fixed("/usr/bin:/bin:/usr/sbin:/sbin", "/Users/me", None),
        "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin:/Users/me/.local/bin"
    );
    assert_eq!(
        DockPath::fixed("", "/Users/me", None),
        "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/Users/me/.local/bin"
    );
}

#[test]
fn a_terminal_path_is_kept() {
    let term = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/Users/me/.local/bin:/custom/bin";
    assert_eq!(DockPath::fixed(term, "/Users/me", None), term);
}

#[test]
fn dock_path_appends_nvm_bin_when_set_and_existing() {
    let tmp = TempDir::new("nvm-bin");
    let nvm_bin = tmp.path().join("nvm-active-bin");
    fs::create_dir_all(&nvm_bin).ok();
    let nvm_str = nvm_bin.to_string_lossy();

    let got = DockPath::fixed("/usr/bin:/bin", "/Users/me", Some(&nvm_str));
    assert!(got.split(':').any(|p| p == nvm_str.as_ref()), "got: {got}");
}

#[test]
fn dock_path_falls_back_to_newest_nvm_version_bin() {
    let tmp = TempDir::new("nvm-versions");
    let home = tmp.path().to_string_lossy();
    let v18 = tmp.path().join(".nvm/versions/node/v18.20.4/bin");
    let v22_2 = tmp.path().join(".nvm/versions/node/v22.2.0/bin");
    let v22_10 = tmp.path().join(".nvm/versions/node/v22.10.0/bin");
    let no_bin = tmp.path().join(".nvm/versions/node/v99.0.0");
    fs::create_dir_all(&v18).ok();
    fs::create_dir_all(&v22_2).ok();
    fs::create_dir_all(&v22_10).ok();
    fs::create_dir_all(&no_bin).ok();

    let got = DockPath::fixed("/usr/bin:/bin", &home, Some("/nonexistent/nvm/bin"));
    let expected = v22_10.to_string_lossy();
    assert!(
        got.split(':').any(|p| p == expected.as_ref()),
        "expected {expected} in {got}"
    );
    assert!(!got.contains("v22.2.0"), "got: {got}");
    assert!(!got.contains("v18.20.4"), "got: {got}");
}

#[test]
fn dock_path_skips_nvm_when_node_and_tsc_are_already_on_path() {
    let tmp = TempDir::new("already-on-path");
    let existing_bin = tmp.path().join("existing-bin");
    let nvm_bin = tmp.path().join("nvm-bin");
    fs::create_dir_all(&existing_bin).ok();
    fs::create_dir_all(&nvm_bin).ok();
    fs::write(existing_bin.join("node"), "").ok();
    fs::write(existing_bin.join("tsc"), "").ok();

    let path = existing_bin.to_string_lossy();
    let nvm_str = nvm_bin.to_string_lossy();
    let got = DockPath::fixed(&path, "/Users/me", Some(&nvm_str));
    assert!(
        !got.split(':').any(|p| p == nvm_str.as_ref()),
        "did not expect {nvm_str} in {got}"
    );
}

#[test]
fn dock_path_appends_nvm_when_only_node_is_on_path() {
    let tmp = TempDir::new("only-node");
    let existing_bin = tmp.path().join("existing-bin");
    let nvm_bin = tmp.path().join("nvm-bin");
    fs::create_dir_all(&existing_bin).ok();
    fs::create_dir_all(&nvm_bin).ok();
    fs::write(existing_bin.join("node"), "").ok();

    let path = existing_bin.to_string_lossy();
    let nvm_str = nvm_bin.to_string_lossy();
    let got = DockPath::fixed(&path, "/Users/me", Some(&nvm_str));
    assert!(
        got.split(':').any(|p| p == nvm_str.as_ref()),
        "expected {nvm_str} in {got}"
    );
}
