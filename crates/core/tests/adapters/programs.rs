#![cfg(unix)]

use std::time::Duration;

use prw_core::programs::{HostPrograms, Programs, SignatureFault};

#[test]
fn a_check_command_runs_in_its_folder_and_gives_its_exit_and_output() {
    let s = testkit::Sandbox::new("");
    let folder = s.root().join("checked-here");
    std::fs::create_dir_all(&folder).expect("a folder");
    let limit = Duration::from_secs(60);
    let (passed, output) = HostPrograms
        .run_check(&folder, "pwd; exit 3", limit)
        .expect("it ran");
    assert!(!passed);
    assert!(output.trim().ends_with("checked-here"), "{output}");
    let (passed, _) = HostPrograms
        .run_check(&folder, "true", limit)
        .expect("it ran");
    assert!(passed);
}

#[cfg(target_os = "macos")]
#[test]
fn an_unsigned_app_has_no_team_and_its_signature_is_the_problem() {
    let s = testkit::Sandbox::new("");
    let app = s.root().join("Unsigned.app");
    std::fs::create_dir_all(app.join("Contents")).expect("a folder");
    assert_eq!(HostPrograms.team_of(&app), None);
    assert!(matches!(
        HostPrograms.verify_signature(&app),
        Err(SignatureFault::Unverified(Some(_)))
    ));
}
