use super::*;
use crate::parts::ReviewParts;
use crate::sessionworld::{Mocks, World};
use prw_core::git::{Git, MockGit};
use prw_core::githost::{GitHost, MockGitHost};

fn repo() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

fn at(head: &str) -> Picture {
    Picture {
        base: "main".into(),
        head: head.parse().ok(),
        ..Picture::default()
    }
}

fn with_review<T>(
    name: &str,
    host: Option<&MockGitHost>,
    git: Option<&MockGit>,
    act: impl FnOnce(&PrivateReview) -> T,
) -> T {
    let mut world = World::new(name);
    let mocks = Mocks::default();
    world.ctx(|state_dir, sessions, programs, _| {
        let close = Close::of(state_dir, sessions, programs);
        let parts = ReviewParts {
            host: host.map(|host| host as &dyn GitHost),
            git: git.map(|git| git as &dyn Git),
            ..mocks.reviews(state_dir, sessions, programs)
        };
        let review = parts.private(&close);
        act(&review)
    })
}

fn compared(status: &'static str) -> MockGitHost {
    let mut reads = MockGitHost::new();
    reads
        .expect_compare()
        .returning(move |_, _, _, _| Ok(status.into()));
    reads
}

#[test]
fn recheck_lines_with_rebased_head_names_git_range_diff_and_no_git_fetch() {
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(192));
    let reads = compared("diverged");
    let lines = with_review("recheck-rebased", Some(&reads), None, |review| {
        review.recheck_lines(&repo(), &pr, &at("abe13d0"), "9ef10c3", false, false)
    });
    let text = lines.join("\n");
    assert!(text.contains("git range-diff"), "{text}");
    assert!(!text.contains("git fetch"), "{text}");
}

#[test]
fn a_head_ahead_of_the_last_review_reads_the_range_of_the_pr() {
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(192));
    let reads = compared("ahead");
    let lines = with_review("recheck-ahead", Some(&reads), None, |review| {
        review.recheck_lines(&repo(), &pr, &at("abe13d0"), "9ef10c3", false, false)
    });
    assert_eq!(
        lines[1],
        "range: `pr-watch read pr orders 192 range 9ef10c3 abe13d0` (what changed since the last review)"
    );
}

#[test]
fn rechecks_matches_the_pass_line() {
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(192));
    let cases = [
        ("", "abe13d0", false, false),
        ("abe13d0", "abe13d0", false, false),
        ("abe13d0", "abe13d0", true, true),
        ("abe13d0", "9ef10c3", false, true),
    ];
    for (since, head, decided, recheck) in cases {
        let lines = with_review("recheck-cases", None, None, |review| {
            review.recheck_lines(&repo(), &pr, &at(head), since, decided, false)
        });
        assert_eq!(
            PrivateReview::rechecks(since, head, decided),
            recheck,
            "{since} {head} {decided}"
        );
        assert_eq!(
            lines[0].starts_with("pass: a recheck"),
            recheck,
            "{}",
            lines[0]
        );
    }
}

#[test]
fn staged_work_in_a_folder_is_its_diff_against_the_staged_head() {
    let folder = std::env::temp_dir();
    let place = folder.to_str().unwrap().to_string();
    let mut git = MockGit::new();
    let asked = folder.clone();
    git.expect_diff_working()
        .withf(move |dir, against| dir == asked && against == "h1")
        .times(1)
        .returning(|_, _| Ok("+a line\n".into()));
    let change = with_review("change-in", None, Some(&git), |review| {
        review.change_in(&place, Some("h1"))
    });
    assert_eq!(change, ("+a line\n".to_string(), false));
}

#[test]
fn with_no_git_the_staged_work_names_why() {
    let place = std::env::temp_dir().to_str().unwrap().to_string();
    let change = with_review("change-in-no-git", None, None, |review| {
        review.change_in(&place, None)
    });
    assert_eq!(
        change.0,
        "(git is not installed: PR Watch pushes through it)"
    );
}
