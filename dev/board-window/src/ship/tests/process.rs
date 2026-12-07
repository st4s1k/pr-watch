use super::*;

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
