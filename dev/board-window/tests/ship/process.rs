use prw_dev::ship::process::Process;
use std::process::Command;

#[test]
fn a_command_of_the_check_never_gets_the_named_dev_home() {
    let mut command = Command::new("true");
    command.env("PR_WATCH_DEV_HOME", "/h");
    Process::own_env(&mut command);
    assert!(command
        .get_envs()
        .any(|(key, value)| key == "PR_WATCH_DEV_HOME" && value.is_none()));
}

#[test]
fn a_command_of_the_check_never_gets_the_runners_queue_name_or_lift() {
    let mut command = Command::new("true");
    command.env("QUEUE_BY", "the runner").env("LIFTED", "1");
    Process::own_env(&mut command);
    for name in ["QUEUE_BY", "LIFTED"] {
        assert!(command
            .get_envs()
            .any(|(key, value)| key == name && value.is_none()));
    }
}

#[test]
fn a_command_of_the_check_says_its_caller_holds_a_cargo_slot() {
    let mut command = Command::new("true");
    Process::own_env(&mut command);
    assert!(command
        .get_envs()
        .any(|(key, value)| key == Process::SLOT_HELD && value.is_some()));
}

#[test]
fn fmt_runs_without_touching_builds_disk_aim() {
    let mut fmt = Command::new("cargo");
    fmt.args(["fmt", "--check"]);
    let mut aimed = false;
    Process::prepare_env(&mut fmt, |_| aimed = true);
    assert!(!aimed);

    let mut clippy = Command::new("cargo");
    clippy.args(["clippy"]);
    Process::prepare_env(&mut clippy, |_| aimed = true);
    assert!(aimed);
}

#[test]
fn a_command_of_the_check_asks_for_its_compilers_first() {
    let mut command = Command::new("true");
    Process::own_env(&mut command);
    assert!(command
        .get_envs()
        .any(|(key, value)| key == "PRW_FIRST" && value.is_some_and(|v| v == "1")));
}

#[test]
fn a_command_of_the_check_never_gets_the_standing_file() {
    let mut command = Command::new("true");
    command.env(prw_dev::standing::ENV_FILE, "/tmp/standing-tools.json");
    Process::prepare_env(&mut command, |_| {});
    assert!(command
        .get_envs()
        .any(|(key, value)| key == prw_dev::standing::ENV_FILE && value.is_none()));
}
