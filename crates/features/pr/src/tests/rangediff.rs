use super::*;
use prw_core::git::MockGit;

fn here() -> &'static Path {
    Path::new("acme-orders")
}

fn git_listing(answer: fn() -> Result<bool, Failed>) -> MockGit {
    let mut git = MockGit::new();
    git.expect_has_merge().returning(move |_, _, _| answer());
    git
}

#[test]
fn a_span_git_cannot_list_is_unknown_not_merged() {
    let git = git_listing(|| Err(Failed::TimedOut));
    let nowhere = Span {
        base: "no-such-base",
        head: "no-such-head",
    };
    assert_eq!(Compared::merges(&git, here(), nowhere), None);
}

#[test]
fn an_empty_span_holds_no_merge() {
    let git = git_listing(|| Ok(false));
    let empty = Span {
        base: "HEAD",
        head: "HEAD",
    };
    assert_eq!(Compared::merges(&git, here(), empty), Some(false));
}
