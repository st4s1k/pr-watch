use prw_core::githost::MockGitHost;
use prw_core::githost::{Facts, HostReview, Why, Wrote};
use prw_core::HostError;
use prw_types::footer::Footer;

use super::*;

const HEAD: &str = "aaaa111aaaa111";
const GONE: &str = "gh: end commit oid is not part of the pull request";

fn send(wrote: Wrote, host: MockGitHost) -> Result<String, String> {
    send_text(wrote, host, "a finding")
}

fn send_text(wrote: Wrote, mut host: MockGitHost, body: &str) -> Result<String, String> {
    let repo = Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    };
    host.expect_review()
        .times(1)
        .return_once(move |_, _, _, _, _, _| wrote);
    Posting { host: &host }
        .send(
            &repo,
            &PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(7)),
            &HEAD.parse().unwrap(),
            body,
            &[],
        )
        .map_err(|why| why.line)
}

fn untouched() -> MockGitHost {
    MockGitHost::new()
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
    let mut host = untouched();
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
    let mut host = untouched();
    host.expect_facts().times(0);

    assert_eq!(send(Wrote::Done("7".into()), host), Ok("7".into()));
}

const LOST: &str = "timed out";

fn review(id: u64, by: &str, commit: &str, body: &str) -> HostReview {
    HostReview {
        id,
        by: Some(by.into()),
        state: "COMMENTED".into(),
        commit: commit.into(),
        body: Footer::Short.add(body),
        ..HostReview::default()
    }
}

fn reads_back(listed: Result<Vec<HostReview>, HostError>) -> MockGitHost {
    let mut host = untouched();
    host.expect_reviews()
        .withf(|_, number| *number == prw_types::PrNumber::new(7))
        .times(1)
        .return_once(move |_, _| listed);
    host
}

#[test]
fn a_post_github_did_not_answer_that_landed_is_posted_with_its_id() {
    let host = reads_back(Ok(vec![
        review(40, "them", HEAD, "a finding"),
        review(41, "me", "bbbb222bbbb222", "a finding"),
        review(42, "me", HEAD, "another finding"),
        review(43, "me", HEAD, "a finding"),
    ]));

    assert_eq!(send(Wrote::Unsure(Why(LOST.into())), host), Ok("43".into()));
}

#[test]
fn a_post_github_did_not_answer_that_is_not_on_the_pr_says_posting_again_is_safe() {
    let host = reads_back(Ok(vec![
        review(41, "me", "bbbb222bbbb222", "a finding"),
        review(42, "me", HEAD, "another finding"),
        review(43, "them", HEAD, "a finding"),
    ]));

    let why = send(Wrote::Unsure(Why(LOST.into())), host).unwrap_err();

    assert!(why.contains("GitHub did not answer"), "{why}");
    assert!(why.contains("nothing of it is on the PR"), "{why}");
    assert!(why.contains("posting again is safe"), "{why}");
}

#[test]
fn a_post_github_did_not_answer_and_a_failed_read_says_to_check_the_pr_first() {
    let host = reads_back(Err(HostError::TimedOut));

    let why = send(Wrote::Unsure(Why(LOST.into())), host).unwrap_err();

    assert!(
        why.contains("GitHub did not answer; check the PR before posting again"),
        "{why}"
    );
    assert!(!why.contains("posting again is safe"), "{why}");
}

#[test]
fn a_post_that_never_left_is_refused_as_before_and_reads_nothing() {
    let mut host = untouched();
    host.expect_reviews().times(0);
    host.expect_facts().times(0);

    assert_eq!(
        send(Wrote::Unreached(Why("cannot reach GitHub".into())), host),
        Err("cannot reach GitHub".into())
    );
}

#[test]
fn a_post_of_inline_comments_alone_github_did_not_answer_is_found_by_its_empty_body() {
    let mut inline_only = review(43, "me", HEAD, "");
    inline_only.body = String::new();
    let host = reads_back(Ok(vec![review(42, "me", HEAD, "a finding"), inline_only]));

    assert_eq!(
        send_text(Wrote::Unsure(Why(LOST.into())), host, ""),
        Ok("43".into())
    );
}
