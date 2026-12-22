use std::fs;
use testprograms::{AccountHome, RunHome};

#[test]
fn the_account_home_comes_from_the_account_not_from_home() {
    let Some(real) = AccountHome::path() else {
        return;
    };
    assert!(real.is_absolute(), "{}", real.display());
    assert!(real.is_dir(), "{}", real.display());
}

#[test]
fn a_run_home_is_named_by_its_owner_and_holds_a_git_identity() {
    let temp = std::env::temp_dir().join(format!("prw-home-run-{}", std::process::id()));
    fs::create_dir_all(&temp).unwrap();
    let home = RunHome::make(&temp, 4242).unwrap();
    assert_eq!(home.dir(), temp.join("prw-run-home-4242"));
    let config = fs::read_to_string(home.dir().join(".gitconfig")).unwrap();
    assert!(config.contains("email"), "{config}");
    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn a_run_home_sets_home_and_keeps_the_toolchain_homes_of_the_real_one() {
    let temp = std::env::temp_dir().join(format!("prw-home-env-{}", std::process::id()));
    fs::create_dir_all(&temp).unwrap();
    let home = RunHome::make(&temp, 1).unwrap();
    let real = std::path::Path::new("/real/me");
    let pairs = home.env(Some(real), None, Some("/set/rustup".into()));
    let get = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(get("HOME"), Some(home.dir().into()));
    assert_eq!(get("USERPROFILE"), Some(home.dir().into()));
    assert_eq!(get("CARGO_HOME"), Some(real.join(".cargo").into()));
    assert_eq!(get("RUSTUP_HOME"), Some("/set/rustup".into()));
    let _ = fs::remove_dir_all(&temp);
}
