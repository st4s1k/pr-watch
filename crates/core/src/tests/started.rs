use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

static READS: AtomicUsize = AtomicUsize::new(0);

fn old_then_new() -> String {
    if READS.fetch_add(1, Ordering::SeqCst) == 0 {
        "v1.442.1".into()
    } else {
        "v1.442.2".into()
    }
}

fn unknown() -> String {
    "unknown".into()
}

#[test]
fn the_version_is_read_once_and_kept_for_the_process() {
    assert_eq!(Started::version(), None);
    Started::keep(old_then_new);
    Started::keep(old_then_new);
    assert_eq!(Started::version(), Some("v1.442.1"));
    assert_eq!(READS.load(Ordering::SeqCst), 1);
}

#[test]
fn an_unknown_version_is_no_version() {
    Started::keep(unknown);
    assert_eq!(Started::version(), None);
}

#[test]
fn resolve_prefers_env_then_kept_then_fallback() {
    assert_eq!(
        Started::resolve(Some("v1.9.0".into()), Some("v1.465.0"), || {
            "v1.466.0".into()
        }),
        "v1.9.0"
    );
    assert_eq!(
        Started::resolve(None, Some("v1.465.0"), || "v1.466.0".into()),
        "v1.465.0"
    );
    assert_eq!(
        Started::resolve(Some(String::new()), Some("v1.465.0"), || {
            "v1.466.0".into()
        }),
        "v1.465.0"
    );
    assert_eq!(
        Started::resolve(None, None, || "v1.466.0".into()),
        "v1.466.0"
    );
}
