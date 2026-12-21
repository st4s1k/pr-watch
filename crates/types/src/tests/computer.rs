use super::*;

#[test]
fn alive_is_true_for_the_current_process() {
    assert!(Computer::alive(std::process::id()));
}

#[test]
#[allow(clippy::disallowed_methods)]
fn alive_is_false_for_a_child_that_ended() {
    #[cfg(unix)]
    let mut child = std::process::Command::new("sh")
        .args(["-c", "exit 0"])
        .spawn()
        .unwrap();
    #[cfg(windows)]
    let mut child = std::process::Command::new("cmd")
        .args(["/C", "exit", "0"])
        .spawn()
        .unwrap();
    let pid = child.id();
    let status = child.wait().unwrap();
    assert!(status.success());
    assert!(!Computer::alive(pid));
}

#[test]
#[cfg(windows)]
#[allow(clippy::disallowed_methods)]
fn alive_is_false_for_a_child_that_ended_with_code_259() {
    let mut child = std::process::Command::new("cmd")
        .args(["/C", "exit", "259"])
        .spawn()
        .unwrap();
    let pid = child.id();
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(259));
    assert!(!Computer::alive(pid));
}

#[test]
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn the_ancestors_start_with_the_parent_and_go_further_up() {
    let found = Computer::ancestors(std::process::id());
    assert_eq!(found.first(), Some(&std::os::unix::process::parent_id()));
    assert!(found.len() > 1, "{found:?}");
}

#[test]
#[cfg(unix)]
fn the_own_cpu_grows_while_the_process_works() {
    let before = Computer::own_cpu().unwrap();
    let mut sum = 0u64;
    while Computer::own_cpu().unwrap() <= before {
        for step in 0..100_000u64 {
            sum = std::hint::black_box(sum.wrapping_add(step));
        }
    }
    assert!(Computer::own_cpu().unwrap() > before, "{sum}");
}

#[test]
#[cfg(unix)]
#[allow(clippy::disallowed_methods)]
fn the_child_cpu_grows_after_a_child_program_works() {
    let before = Computer::child_cpu().unwrap();
    let status = std::process::Command::new("awk")
        .arg("BEGIN { for (i = 0; i < 1000000; i++) s += i }")
        .status()
        .unwrap();
    assert!(status.success());
    assert!(Computer::child_cpu().unwrap() > before);
}

#[test]
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn the_own_memory_is_there_and_not_nothing() {
    assert!(Computer::own_footprint().unwrap() > 0);
}
