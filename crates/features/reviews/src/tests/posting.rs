use prw_core::githost::MockGitHost;
use prw_core::githost::{Facts, Why, Wrote};
use prw_core::prwrites::MockPrWrites;

use super::*;

const HEAD: &str = "aaaa111aaaa111";
const GONE: &str = "gh: end commit oid is not part of the pull request";

fn send(wrote: Wrote, reads: &MockGitHost) -> Result<String, String> {
    let repo = Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    };
    let mut writes = MockPrWrites::new();
    writes
        .expect_review()
        .times(1)
        .return_once(move |_, _, _, _, _, _| wrote);
    Posting {
        writes: &writes,
        reads,
    }
    .send(
        &repo,
        &PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(7)),
        &HEAD.parse().unwrap(),
        "a finding",
        &[],
    )
    .map_err(|why| why.line)
}

fn moved_to(head: &str, status: &str) -> MockGitHost {
    let status = status.to_string();
    let mut reads = now_at(head);
    reads
        .expect_compare()
        .withf(|_, _, from, _| from.as_str() == HEAD)
        .times(1)
        .return_once(move |_, _, _, _| Ok(status));
    reads
}

fn now_at(head: &str) -> MockGitHost {
    let facts = Facts {
        open: true,
        head: head.parse().unwrap(),
        author: "them".parse().unwrap(),
        base: "main".into(),
        default_branch: "main".into(),
    };
    let mut reads = MockGitHost::new();
    reads
        .expect_facts()
        .times(1)
        .return_once(move |_, _| Ok(facts));
    reads
}

#[test]
fn a_post_refused_after_the_head_moved_says_it_moved() {
    let why = send(
        Wrote::Refused(Why(GONE.into())),
        &moved_to("bbbb222bbbb222", "diverged"),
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
    let why = send(Wrote::Refused(Why(GONE.into())), &now_at(HEAD)).unwrap_err();

    assert!(why.contains("end commit oid"), "{why}");
    assert!(!why.contains("moved"), "{why}");
}

#[test]
fn a_post_refused_after_a_plain_push_passes_githubs_words_on() {
    let reads = moved_to("bbbb222bbbb222", "ahead");

    let why = send(
        Wrote::Refused(Why("gh: Line must be part of the diff".into())),
        &reads,
    )
    .unwrap_err();

    assert!(why.contains("Line must be part of the diff"), "{why}");
    assert!(!why.contains("moved"), "{why}");
}

#[test]
fn a_post_that_lands_reads_no_facts() {
    let mut reads = MockGitHost::new();
    reads.expect_facts().times(0);

    assert_eq!(send(Wrote::Done("7".into()), &reads), Ok("7".into()));
}
