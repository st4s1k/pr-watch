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
