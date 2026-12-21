use super::*;
use prw_core::git::MockGit;

fn here() -> &'static Path {
    Path::new("acme-orders")
}

fn git_listing(answer: fn(&str) -> Result<bool, Failed>) -> MockGit {
    let mut git = MockGit::new();
    git.expect_has_merge()
        .returning(move |_, _, head| answer(head));
    git
}

#[test]
fn a_span_git_cannot_list_is_unknown_not_merged() {
    let git = git_listing(|_| Err(Failed::TimedOut));
    let nowhere = Span {
        base: "no-such-base",
        head: "no-such-head",
    };
    assert_eq!(Compared::merges(&git, here(), nowhere), None);
}

#[test]
fn an_empty_span_holds_no_merge() {
    let git = git_listing(|_| Ok(false));
    let empty = Span {
        base: "HEAD",
        head: "HEAD",
    };
    assert_eq!(Compared::merges(&git, here(), empty), Some(false));
}

const OLD: Span = Span {
    base: "aaaa001",
    head: "bbbb002",
};
const NEW: Span = Span {
    base: "cccc003",
    head: "dddd004",
};

fn git_comparing_same(answer: fn(&str) -> Result<bool, Failed>) -> MockGit {
    let mut git = git_listing(answer);
    git.expect_range_diff()
        .returning(|_, _, _, _, _| Ok("1:  bbbb002 = 1:  dddd004 Add the field\n".into()));
    git.expect_cherry().returning(|_, _, _, _| Ok(Vec::new()));
    git.expect_changed().returning(|_, _, _| Ok(Vec::new()));
    git
}

#[test]
fn the_same_commits_with_a_merge_in_the_new_span_are_not_the_same() {
    let git = git_comparing_same(|head| Ok(head == NEW.head));
    assert_eq!(Compared::compare(&git, here(), OLD, NEW).same, Some(false));
}

#[test]
fn the_same_commits_where_git_cannot_list_merges_are_unknown() {
    let git = git_comparing_same(|head| {
        if head == OLD.head {
            Err(Failed::TimedOut)
        } else {
            Ok(false)
        }
    });
    assert_eq!(Compared::compare(&git, here(), OLD, NEW).same, None);
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::Compared;

    proptest! {
        #[test]
        fn a_range_diff_text_is_read_without_stopping(
            out in Texts::new()
                .pieces(&["1:  abc1234 = 1:  def5678 subject\n", "2:  abc1234 ! 2:  def5678 subject\n", "    @@ src/a.rs\n", "    ## src/b.rs ##\n", "    +", "    -", "    @@", " ## ", " ##", "!", "<", ">", "\u{e9}", "\t"])
                .samples(&[
                    "1:  abc1234 ! 1:  def5678 Fix the feed\n    @@ src/a.rs\n    +added\n    ## src/b.rs ##\n    -gone\n2:  1111111 < -:  ------- Old\n",
                    "1:  abc1234 = 1:  def5678 Same\n",
                ])
                .strategy(),
            touched in Texts::new().samples(&["src/a.rs", "src/b.rs"]).strategy()
        ) {
            let touched = [touched, "src/a.rs".to_string()];
            let _ = Compared::read(&out, &touched, None);
            let kept = ["abc1234".to_string()];
            let _ = Compared::read(&out, &touched, Some(&kept));
        }
    }
}
