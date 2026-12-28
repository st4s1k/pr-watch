use std::fs;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};
use testprograms::{sweep, Running};

#[test]
fn a_session_host_of_a_dead_sandbox_is_killed_on_sweep() {
    let temp = std::env::temp_dir().join(format!("prw-sweeptest-{}", std::process::id()));
    let state = temp.join("prw-sandbox-4000000000-1/state");
    fs::create_dir_all(&state).unwrap();
    let name = format!(
        "{}/pr-watch-session s1 --state-dir {} --",
        temp.display(),
        state.display()
    );
    let mut host = Command::new("bash")
        .args(["-c", "exec -a \"$0\" sleep 60", &name])
        .process_group(0)
        .spawn()
        .unwrap();
    let ends = Instant::now() + Duration::from_secs(5);
    let started = |pid: u32| {
        Running::read().is_some_and(|all| {
            all.0
                .iter()
                .any(|one| one.pid == pid && one.command.contains("--state-dir"))
        })
    };
    while !started(host.id()) && Instant::now() < ends {
        std::thread::sleep(Duration::from_millis(20));
    }
    sweep(&temp, Running::read);
    let died = (0..250).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        host.try_wait().unwrap().is_some()
    });
    let _ = host.kill();
    let _ = fs::remove_dir_all(&temp);
    assert!(died, "the host of the dead sandbox was killed");
}
