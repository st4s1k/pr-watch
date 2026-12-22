use prw_dev::cmds::devsetup::compilers::CompilerLimit;
use std::fs;
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("prw-compilers-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_config_names_the_wrapper_and_no_job_count() {
    let text = CompilerLimit::config_text(Path::new("/h/.pr-watch-dev/bin/prw-cargo-slot"));
    assert!(text.contains("[build]\nrustc-wrapper = \"/h/.pr-watch-dev/bin/prw-cargo-slot\"\n"));
    assert!(!text.contains("jobs"));
}

#[test]
fn the_wrapper_is_read_back_from_the_config() {
    let text = CompilerLimit::config_text(Path::new("/h/bin/prw-cargo-slot"));
    assert_eq!(
        CompilerLimit::wrapper_in(&text),
        Some(PathBuf::from("/h/bin/prw-cargo-slot"))
    );
    assert_eq!(CompilerLimit::wrapper_in("[build]\njobs = 1\n"), None);
}

#[test]
fn switching_on_replaces_the_stopgap_and_a_second_run_changes_nothing() {
    let work = folder("on");
    fs::create_dir_all(work.join(".cargo")).unwrap();
    fs::write(
        CompilerLimit::config_in(&work),
        "# stopgap\n[build]\njobs = 1\n",
    )
    .unwrap();
    let wrapper = work.join("prw-cargo-slot");
    assert!(CompilerLimit::switch_on(&work, &wrapper).unwrap());
    let text = fs::read_to_string(CompilerLimit::config_in(&work)).unwrap();
    assert!(!text.contains("jobs") && text.contains(&wrapper.display().to_string()));
    let first = fs::metadata(CompilerLimit::config_in(&work))
        .unwrap()
        .modified()
        .unwrap();
    assert!(!CompilerLimit::switch_on(&work, &wrapper).unwrap());
    assert_eq!(
        fs::metadata(CompilerLimit::config_in(&work))
            .unwrap()
            .modified()
            .unwrap(),
        first
    );
    let _ = fs::remove_dir_all(&work);
}

#[test]
fn switching_on_makes_a_missing_config_folder() {
    let work = folder("fresh");
    assert!(CompilerLimit::switch_on(&work, Path::new("/x/prw-cargo-slot")).unwrap());
    assert!(CompilerLimit::config_in(&work).is_file());
    let _ = fs::remove_dir_all(&work);
}

#[test]
fn a_config_naming_a_missing_program_is_gone() {
    let work = folder("gone");
    assert_eq!(CompilerLimit::gone(&work), None, "no config at all");
    let wrapper = work.join("prw-cargo-slot");
    CompilerLimit::switch_on(&work, &wrapper).unwrap();
    assert_eq!(CompilerLimit::gone(&work), Some(wrapper.clone()));
    fs::write(&wrapper, "").unwrap();
    assert_eq!(CompilerLimit::gone(&work), None);
    let _ = fs::remove_dir_all(&work);
}

#[test]
fn the_environment_names_the_program_only_when_it_is_there() {
    let home = folder("env");
    let tools = home.join("dev");
    assert_eq!(CompilerLimit::present(&tools), None);
    let program = CompilerLimit::installed(&tools);
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(&program, "").unwrap();
    assert_eq!(CompilerLimit::present(&tools), Some(program));
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn the_config_runs_test_binaries_in_the_utility_class() {
    let text = CompilerLimit::config_text(Path::new("/h/bin/prw-cargo-slot"));
    assert!(text.contains(
        "[target.aarch64-apple-darwin]\nrunner = [\"/usr/sbin/taskpolicy\", \"-c\", \"utility\"]\n"
    ));
    assert_eq!(
        CompilerLimit::wrapper_in(&text),
        Some(PathBuf::from("/h/bin/prw-cargo-slot"))
    );
}
