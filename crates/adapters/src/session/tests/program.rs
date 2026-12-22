#[cfg(unix)]
#[test]
fn a_program_whose_end_was_waited_for_keeps_its_pid_and_status_until_it_is_reaped() {
    use super::Program;

    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "sleep 0.2; exit 7"])
        .spawn()
        .unwrap();
    let pid = i32::try_from(child.id()).unwrap();

    Program::wait_for_end(&mut child);

    assert_eq!(unsafe { libc::kill(pid, 0) }, 0, "its pid is still its own");
    assert_eq!(child.try_wait().unwrap().unwrap().code(), Some(7));
    assert_ne!(unsafe { libc::kill(pid, 0) }, 0, "now it is reaped");
}
