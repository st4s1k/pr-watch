use super::*;

#[test]
fn a_page_is_local_only_when_the_guard_said_so() {
    assert!(local(Some(Extension(Local(true)))));
    assert!(!local(Some(Extension(Local(false)))));
    assert!(!local(None), "a request the guard never saw is not local");
}
