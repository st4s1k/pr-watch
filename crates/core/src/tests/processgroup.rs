use super::*;

#[test]
fn target_pgid_rejects_zero_one_overflow_and_own_pgrp_and_allows_other_valid_pgid() {
    let own = 42;
    assert_eq!(ProcessGroup::target_pgid(0, own), None);
    assert_eq!(ProcessGroup::target_pgid(1, own), None);
    assert_eq!(ProcessGroup::target_pgid(u32::MAX, own), None);
    assert_eq!(
        ProcessGroup::target_pgid(i32::MAX.cast_unsigned() + 1, own),
        None
    );
    assert_eq!(ProcessGroup::target_pgid(42, own), None);
    assert_eq!(ProcessGroup::target_pgid(43, own), Some(43));
}

#[test]
fn force_ignores_zero_one_overflow_and_own_pgrp() {
    let own = u32::try_from(rustix::process::getpgrp().as_raw_pid()).unwrap();
    ProcessGroup::force(0);
    ProcessGroup::force(1);
    ProcessGroup::force(u32::MAX);
    ProcessGroup::force(own);
}

#[test]
fn processgroup_does_not_call_libc_getpgrp() {
    let source = include_str!("../processgroup.rs");
    assert!(
        !source.contains("libc::getpgrp"),
        "processgroup.rs must not call unsafe libc::getpgrp"
    );
}
