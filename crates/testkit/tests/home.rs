use std::fs;
use std::panic::catch_unwind;
use testkit::{RealHome, RunHome};

#[test]
fn the_real_home_is_refused_as_a_home_and_another_folder_is_not() {
    let Some(real) = RealHome::path() else {
        return;
    };
    assert!(catch_unwind(|| RealHome::refuse(&real)).is_err());
    let other = std::env::temp_dir().join(format!("prw-home-other-{}", std::process::id()));
    fs::create_dir_all(&other).unwrap();
    RealHome::refuse(&other);
    let _ = fs::remove_dir_all(&other);
}

#[test]
fn the_real_home_comes_from_the_account_not_from_home() {
    let Some(real) = RealHome::path() else {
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

#[test]
fn the_suite_gives_every_test_a_run_home_with_the_toolchain_and_git_identity_in_reach() {
    let home = prw_types::computer::Computer::user_dir().unwrap();
    let name = home.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.starts_with(RunHome::PREFIX),
        "HOME is {}",
        home.display()
    );
    assert!(home.join(".gitconfig").is_file());
    assert_ne!(
        home.parent(),
        Some(std::env::temp_dir().as_path()),
        "the temp folder holds other tests' own folders"
    );
    for toolchain in ["CARGO_HOME", "RUSTUP_HOME"] {
        let set = std::env::var_os(toolchain).unwrap_or_else(|| panic!("{toolchain} is set"));
        assert!(std::path::Path::new(&set).is_dir(), "{toolchain}");
    }
}
