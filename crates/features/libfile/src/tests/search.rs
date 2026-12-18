use std::time::{Duration, Instant};

use super::glob_matches;

#[test]
#[allow(clippy::disallowed_methods)]
fn glob_with_many_stars_ends_at_once() {
    let start = Instant::now();
    let matched = glob_matches("a*a*a*a*a*a*a*a*a*a*b", &"a".repeat(60));
    let elapsed = start.elapsed();
    assert!(!matched);
    assert!(
        elapsed < Duration::from_millis(50),
        "glob_matches took {elapsed:?}"
    );
}

#[test]
fn glob_matches_keeps_the_same_rules() {
    assert!(glob_matches("*.rs", "a.rs"));
    assert!(glob_matches("*.rs", ".rs"));
    assert!(!glob_matches("*.rs", "a.rss"));

    assert!(glob_matches("a?c", "abc"));
    assert!(!glob_matches("a?c", "ac"));
    assert!(!glob_matches("a?c", "abbc"));

    assert!(glob_matches("*", ""));
    assert!(glob_matches("*", "anything"));

    assert!(glob_matches("a*b*c", "aXbYc"));
    assert!(glob_matches("a*b*c", "abc"));
    assert!(!glob_matches("a*b*c", "aXbY"));

    assert!(glob_matches("*ab", "abab"));
    assert!(glob_matches("a*", "aa"));

    assert!(glob_matches("?", "é"));
    assert!(!glob_matches("??", "é"));
}
