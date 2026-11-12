//! A word about one PR is parsed in prw-core, and its owner still runs its own checks first: a call in a wrong shape
//! outside a session is told it is for a session, and only a session reads the line of the shape. `prw` runs as a
//! program.
use crate::common;

use testkit::Sandbox;

const CONFIG: &str =
    r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const SESSION: (&str, &str) = ("PR_WATCH_BACKGROUND", "ORD-5-orders-168-fix");

#[test]
fn a_word_for_a_session_says_so_before_the_line_of_its_wrong_shape() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    for words in [&["now"][..], &["pr-edit", "orders"]] {
        let run = s.prw(words);
        assert_eq!(run.code, 1, "{words:?}: {}", run.err);
        assert!(
            run.err.contains("is for a session PR Watch started"),
            "{words:?}: {}",
            run.err
        );
    }
    let in_session = |words: &[&str]| s.prw_with(&[SESSION], "", words);
    for (words, code, line) in [
        (
            &["now", "--waits", "the review"][..],
            2,
            "--waits and --on go together",
        ),
        (&["now"], 2, "usage: prw now <repo> <pr>"),
        (
            &["pr-edit", "orders"],
            1,
            "orders is not a PR (repo#number)",
        ),
    ] {
        let run = in_session(words);
        assert_eq!(run.code, code, "{words:?}: {}", run.err);
        assert!(run.err.contains(line), "{words:?}: {}", run.err);
    }
}
