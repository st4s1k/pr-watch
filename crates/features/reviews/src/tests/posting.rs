use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::time::Duration;

use prw_core::githost::MockGitHost;
use prw_core::githost::{Facts, HostReview, Inline, LineComment, Why, Wrote};
use prw_core::HostError;
use prw_types::footer::Footer;

use super::*;

const HEAD: &str = "aaaa111aaaa111";
const GONE: &str = "gh: end commit oid is not part of the pull request";
const LOST: &str = "timed out";

struct Sent {
    me: Option<&'static str>,
    body: &'static str,
    inline: Vec<Inline>,
}

impl Sent {
    fn text() -> Sent {
        Sent {
            me: Some("me"),
            body: "a finding",
            inline: Vec::new(),
        }
    }

    fn inline_only() -> Sent {
        Sent {
            me: Some("me"),
            body: "",
            inline: vec![Inline {
                path: "a.rs".into(),
                line: 3,
                body: "a finding".into(),
            }],
        }
    }

    fn post(&self, wrote: Wrote, mut host: MockGitHost) -> (Result<String, String>, Vec<Duration>) {
        let repo = Repo {
            repo: "acme/orders".parse().unwrap(),
            name: "orders".parse().unwrap(),
            host: String::new(),
            me: self.me.and_then(|me| me.parse().ok()),
            folder: String::new(),
        };
        host.expect_review()
            .times(1)
            .return_once(move |_, _, _, _, _, _| wrote);
        let waits = RefCell::new(Vec::new());
        let pause = |wait| waits.borrow_mut().push(wait);
        let said = Posting {
            host: &host,
            pause: &pause,
        }
        .send(
            &repo,
            &PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(7)),
            &HEAD.parse().unwrap(),
            self.body,
            &self.inline,
        )
        .map_err(|why| why.line);
        (said, waits.into_inner())
    }
}

fn send(wrote: Wrote, host: MockGitHost) -> Result<String, String> {
    Sent::text().post(wrote, host).0
}

fn unsure() -> Wrote {
    Wrote::Unsure(Why(LOST.into()))
}

fn moved_to(head: &str, status: &str) -> MockGitHost {
    let status = status.to_string();
    let mut host = now_at(head);
    host.expect_compare()
        .withf(|_, _, from, _| from.as_str() == HEAD)
        .times(1)
        .return_once(move |_, _, _, _| Ok(status));
    host
}

fn now_at(head: &str) -> MockGitHost {
    let facts = Facts {
        open: true,
        head: head.parse().unwrap(),
        author: "them".parse().unwrap(),
        base: "main".into(),
        default_branch: "main".into(),
    };
    let mut host = MockGitHost::new();
    host.expect_facts()
        .times(1)
        .return_once(move |_, _| Ok(facts));
    host
}

#[test]
fn a_post_refused_after_the_head_moved_says_it_moved() {
    let why = send(
        Wrote::Refused(Why(GONE.into())),
        moved_to("bbbb222bbbb222", "diverged"),
    )
    .unwrap_err();

    assert!(why.contains("moved from aaaa111 to bbbb222"), "{why}");
    assert!(
        why.contains("end-pass orders 7 --head aaaa111aaaa111 --no-mark"),
        "{why}"
    );
    assert!(why.contains("WORK.md"), "{why}");
}

#[test]
fn a_post_refused_at_the_current_head_passes_githubs_words_on() {
    let why = send(Wrote::Refused(Why(GONE.into())), now_at(HEAD)).unwrap_err();

    assert!(why.contains("end commit oid"), "{why}");
    assert!(!why.contains("moved"), "{why}");
}

#[test]
fn a_post_refused_after_a_plain_push_passes_githubs_words_on() {
    let host = moved_to("bbbb222bbbb222", "ahead");

    let why = send(
        Wrote::Refused(Why("gh: Line must be part of the diff".into())),
        host,
    )
    .unwrap_err();

    assert!(why.contains("Line must be part of the diff"), "{why}");
    assert!(!why.contains("moved"), "{why}");
}

#[test]
fn a_post_that_lands_reads_no_facts() {
    let mut host = reads_back(Vec::new());
    host.expect_facts().times(0);

    assert_eq!(send(Wrote::Done("7".into()), host), Ok("7".into()));
}

fn review(id: u64, by: &str, commit: &str, body: &str) -> HostReview {
    HostReview {
        id,
        by: Some(by.into()),
        state: "COMMENTED".into(),
        commit: commit.into(),
        body: if body.is_empty() {
            String::new()
        } else {
            Footer::Short.add(body)
        },
        ..HostReview::default()
    }
}

fn reads_back(answers: Vec<Result<Vec<HostReview>, HostError>>) -> MockGitHost {
    let reads = answers.len();
    reading(answers, reads..=reads)
}

fn reading(
    answers: Vec<Result<Vec<HostReview>, HostError>>,
    reads: RangeInclusive<usize>,
) -> MockGitHost {
    let mut host = MockGitHost::new();
    let mut answers = answers.into_iter();
    host.expect_reviews()
        .withf(|_, number| *number == prw_types::PrNumber::new(7))
        .times(reads)
        .returning(move |_, _| answers.next().expect("one answer per read"));
    host
}

fn holding(mut host: MockGitHost, comments: Vec<LineComment>) -> MockGitHost {
    host.expect_line_comments()
        .withf(|_, number| *number == prw_types::PrNumber::new(7))
        .returning(move |_, _| Ok(comments.clone()));
    host
}

fn inline(review: u64, body: &str) -> LineComment {
    LineComment {
        id: review * 10,
        review,
        path: "a.rs".into(),
        line: 3,
        by: "me".into(),
        body: Footer::Inline.add(body),
    }
}

fn twice(listed: Vec<HostReview>) -> Vec<Result<Vec<HostReview>, HostError>> {
    vec![Ok(listed.clone()), Ok(listed)]
}

#[test]
fn a_post_github_did_not_answer_that_landed_is_posted_with_its_id() {
    let host = holding(
        reads_back(vec![Ok(vec![
            review(40, "them", HEAD, "a finding"),
            review(41, "me", "bbbb222bbbb222", "a finding"),
            review(42, "me", HEAD, "another finding"),
            review(43, "me", HEAD, "a finding"),
        ])]),
        vec![inline(42, "a note")],
    );

    assert_eq!(
        Sent::text().post(unsure(), host),
        (Ok("43".into()), Vec::new())
    );
}

#[test]
fn a_post_github_did_not_answer_is_found_whatever_the_case_of_the_login() {
    let host = holding(
        reads_back(vec![Ok(vec![review(43, "Me", HEAD, "a finding")])]),
        Vec::new(),
    );

    assert_eq!(Sent::text().post(unsure(), host).0, Ok("43".into()));
}

#[test]
fn a_post_github_did_not_answer_that_is_not_on_the_pr_after_two_reads_says_posting_again_is_safe() {
    let host = reads_back(twice(vec![
        review(41, "me", "bbbb222bbbb222", "a finding"),
        review(42, "me", HEAD, "another finding"),
        review(43, "them", HEAD, "a finding"),
    ]));

    let (said, waits) = Sent::text().post(unsure(), host);

    let why = said.unwrap_err();
    assert!(why.contains("GitHub did not answer"), "{why}");
    assert!(why.contains("nothing of it is on the PR"), "{why}");
    assert!(why.contains("posting again is safe"), "{why}");
    assert_eq!(waits, [Duration::from_secs(5)]);
}

#[test]
fn a_post_github_was_still_writing_is_found_by_the_second_read() {
    let host = holding(
        reads_back(vec![
            Ok(vec![review(42, "me", HEAD, "another finding")]),
            Ok(vec![
                review(42, "me", HEAD, "another finding"),
                review(43, "me", HEAD, "a finding"),
            ]),
        ]),
        Vec::new(),
    );

    assert_eq!(
        Sent::text().post(unsure(), host),
        (Ok("43".into()), vec![Duration::from_secs(5)])
    );
}

#[test]
fn a_post_github_did_not_answer_and_a_failed_read_says_to_check_the_pr_first() {
    let host = reads_back(vec![Err(HostError::TimedOut)]);

    let (said, waits) = Sent::text().post(unsure(), host);

    let why = said.unwrap_err();
    assert!(
        why.contains("GitHub did not answer; check the PR before posting again"),
        "{why}"
    );
    assert!(!why.contains("posting again is safe"), "{why}");
    assert_eq!(waits, []);
}

#[test]
fn a_post_github_did_not_answer_with_your_login_unknown_says_to_check_the_pr_first() {
    let host = holding(
        reading(vec![Ok(vec![review(43, "me", HEAD, "a finding")])], 0..=1),
        Vec::new(),
    );
    let mut sent = Sent::text();
    sent.me = None;

    let why = sent.post(unsure(), host).0.unwrap_err();

    assert!(
        why.contains("GitHub did not answer; check the PR before posting again"),
        "{why}"
    );
    assert!(!why.contains("posting again is safe"), "{why}");
}

#[test]
fn a_post_that_never_left_is_refused_as_before_and_reads_nothing() {
    let host = reads_back(Vec::new());

    assert_eq!(
        send(Wrote::Unreached(Why("cannot reach GitHub".into())), host),
        Err("cannot reach GitHub".into())
    );
}

#[test]
fn a_post_of_inline_comments_alone_github_did_not_answer_is_found_by_its_comments() {
    let host = holding(
        reads_back(vec![Ok(vec![
            review(42, "me", HEAD, "a finding"),
            review(43, "me", HEAD, ""),
        ])]),
        vec![inline(43, "a finding")],
    );

    assert_eq!(Sent::inline_only().post(unsure(), host).0, Ok("43".into()));
}

#[test]
fn a_post_whose_inline_comment_starts_with_an_empty_line_is_found_however_github_keeps_it() {
    for kept in ["\n a finding", "a finding"] {
        let host = holding(
            reading(twice(vec![review(43, "me", HEAD, "")]), 1..=2),
            vec![inline(43, kept)],
        );
        let mut sent = Sent::inline_only();
        sent.inline[0].body = "\n a finding".into();

        assert_eq!(
            sent.post(unsure(), host),
            (Ok("43".into()), Vec::new()),
            "{kept:?}"
        );
    }
}

#[test]
fn a_post_whose_text_starts_with_an_empty_line_is_found_however_github_keeps_it() {
    for kept in ["\n a finding", "a finding"] {
        let host = holding(
            reading(twice(vec![review(43, "me", HEAD, kept)]), 1..=2),
            Vec::new(),
        );
        let sent = Sent {
            body: "\n a finding",
            ..Sent::text()
        };

        assert_eq!(
            sent.post(unsure(), host),
            (Ok("43".into()), Vec::new()),
            "{kept:?}"
        );
    }
}

#[test]
fn an_earlier_review_of_other_inline_comments_at_the_head_is_not_taken_for_this_post() {
    let host = holding(
        reads_back(twice(vec![review(42, "me", HEAD, "")])),
        vec![inline(42, "an older finding")],
    );

    let why = Sent::inline_only().post(unsure(), host).0.unwrap_err();

    assert!(why.contains("nothing of it is on the PR"), "{why}");
}

#[test]
fn two_reviews_at_the_head_with_the_same_inline_comments_say_to_check_the_pr_first() {
    let host = holding(
        reads_back(vec![Ok(vec![
            review(42, "me", HEAD, ""),
            review(43, "me", HEAD, ""),
        ])]),
        vec![inline(42, "a finding"), inline(43, "a finding")],
    );

    let why = Sent::inline_only().post(unsure(), host).0.unwrap_err();

    assert!(
        why.contains("GitHub did not answer; check the PR before posting again"),
        "{why}"
    );
}
