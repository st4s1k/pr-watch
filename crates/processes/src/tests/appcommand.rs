use std::path::Path;

use super::AppCommand;

const PROGRAM: &str = "/Applications/PR Watch.app/Contents/MacOS/PR Watch";

fn starts(arguments: &str) -> bool {
    AppCommand::starts(&format!("{PROGRAM}{arguments}"), Path::new(PROGRAM))
}

#[test]
fn the_app_and_the_waiter_that_opens_it_again_are_the_app() {
    for arguments in [
        "",
        " --relaunched hidden",
        " -psn_0_12345",
        " window",
        " window --app",
        " window --after-pid 40 --relaunched hidden --state-dir /work/second copy",
    ] {
        assert!(starts(arguments), "{arguments}");
    }
}

#[test]
fn a_short_command_of_the_same_program_is_not_the_app() {
    for arguments in [
        " window notify {}",
        " window icon /x/icon.png",
        " git-credential get",
    ] {
        assert!(!starts(arguments), "{arguments}");
    }
}

#[test]
fn another_program_is_not_the_app() {
    let program = Path::new(PROGRAM);
    for command in [
        "/Applications/PR Watch.app/Contents/MacOS/PR Watch Plus --relaunched hidden",
        "/Applications/PR Watch.app/Contents/MacOS/PR Watcher",
        "/Applications/PR Watch Plus.app/Contents/MacOS/PR Watch",
        "/Applications/PR Watch.app/Contents/Resources/bin/pr-watch-session fix-1",
        "grep /Applications/PR Watch.app/Contents/MacOS/PR Watch",
        "",
    ] {
        assert!(!AppCommand::starts(command, program), "{command}");
    }
}

#[test]
fn a_folder_with_two_spaces_in_a_row_is_found_in_the_process_list() {
    assert!(AppCommand::starts(
        "/My Apps/PR Watch",
        Path::new("/My  Apps/PR Watch")
    ));
}
