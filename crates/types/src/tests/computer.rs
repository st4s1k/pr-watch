#[cfg(any(target_os = "macos", target_os = "linux"))]
use super::*;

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
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn the_own_memory_is_there_and_not_nothing() {
    assert!(Computer::own_footprint().unwrap() > 0);
}
