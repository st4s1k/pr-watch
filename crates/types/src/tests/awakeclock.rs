use std::time::Duration;

use super::AwakeClock;

fn has_unsafe_token(line: &str) -> bool {
    let mut rest = line;
    while let Some(pos) = rest.find("unsafe") {
        let before_ok = pos == 0
            || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric()
                && rest.as_bytes()[pos - 1] != b'_';
        let after = &rest[pos + "unsafe".len()..];
        let after_ok = after
            .as_bytes()
            .first()
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
        if before_ok && after_ok {
            let trimmed_after = after.trim_start();
            if trimmed_after.starts_with('{')
                || trimmed_after.starts_with("fn ")
                || trimmed_after.starts_with("impl ")
                || trimmed_after.starts_with("trait ")
            {
                return true;
            }
        }
        rest = after;
    }
    false
}

#[test]
fn awakeclock_has_no_unsafe_code_and_forbids_unsafe_code() {
    let source = include_str!("../awakeclock.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "awakeclock.rs must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "awakeclock.rs must forbid unsafe_code"
    );
}

#[test]
fn awakeclock_now_is_monotonic() {
    let first = AwakeClock::now();
    let second = AwakeClock::now();
    assert!(
        second >= first,
        "awake clock moved backwards: {first:?} -> {second:?}"
    );
    #[cfg(windows)]
    assert!(
        first > Duration::ZERO,
        "Windows awake clock should return non-zero unbiased interrupt time"
    );
}

#[test]
fn awakeclock_from_100ns_converts_ticks_to_duration() {
    assert_eq!(AwakeClock::from_100ns(0), Duration::ZERO);
    assert_eq!(AwakeClock::from_100ns(10_000_000), Duration::from_secs(1));
    assert_eq!(
        AwakeClock::from_100ns(12_345_678),
        Duration::new(1, 234_567_800)
    );
    assert_eq!(
        AwakeClock::from_100ns(u64::MAX),
        Duration::new(u64::MAX / 10_000_000, 955_161_500)
    );
}
