use super::*;
use crate::action::Action;
use prw_types::binary::Binary;
use prw_types::failure::refused;

fn parsed<'a>(words: &'a [&'a str], flags: &[&str]) -> Action<'a> {
    let flags: Vec<String> = flags.iter().map(std::string::ToString::to_string).collect();
    Action::parse(words, &Args::parse(&flags).expect("the flags")).expect("a word of prw")
}

fn orders(number: u64) -> PrKey {
    PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(number))
}

#[test]
fn a_pr_word_parses_into_its_pr_and_its_own_fields() {
    assert_eq!(
        parsed(&["settled", "orders", "#7", "1,2", "fixed"], &[]),
        Action::Fix(Ok(Fix::Settled {
            pr: orders(7),
            ids: "1,2",
            outcome: "fixed",
            why: ""
        }))
    );
    assert_eq!(
        parsed(&["ack", "orders", "7", "1", "2"], &[]),
        Action::Fix(Ok(Fix::Ack {
            pr: orders(7),
            ids: &["1", "2"]
        }))
    );
    assert_eq!(
        parsed(&["resolve", "orders", "T_1"], &[]),
        Action::Fix(Ok(Fix::Resolve {
            repo: "orders",
            thread: "T_1"
        }))
    );
    assert_eq!(
        parsed(&["conflicts-call", "orders", "7", "two ways"], &[]),
        Action::Conflict(Ok(Conflict::Call {
            pr: orders(7),
            why: "two ways"
        }))
    );
    assert_eq!(
        parsed(&["wait", "orders", "7", "the", "release"], &[]),
        Action::Merge(Ok(Merge::Wait {
            pr: orders(7),
            said: &["the", "release"]
        }))
    );
    assert_eq!(
        parsed(&["review-mine", "orders", "7"], &[]),
        Action::ReviewQueue(Ok(ReviewQueue::Now {
            pr: orders(7),
            auto: false
        }))
    );
    assert_eq!(
        parsed(&["checkout-keep", "orders", "7"], &[]),
        Action::CheckoutKeep(Ok(orders(7)))
    );
    assert_eq!(
        parsed(&["pr-edit", "orders#7"], &[]),
        Action::PrEdit(Ok(orders(7)))
    );
}

#[test]
fn pr_comment_takes_a_pr_and_optional_id() {
    assert_eq!(
        parsed(&["pr-comment", "orders#7"], &[]),
        Action::PrComment {
            pr: Ok(orders(7)),
            id: None
        }
    );
    assert_eq!(
        parsed(&["pr-comment", "orders#7", "123"], &[]),
        Action::PrComment {
            pr: Ok(orders(7)),
            id: Some("123")
        }
    );
    assert_eq!(
        parsed(&["pr-create", "orders"], &[]),
        Action::PrCreate("orders")
    );
    assert_eq!(
        parsed(&["pr-base", "orders#7", "main"], &[]),
        Action::PrBase {
            pr: Ok(orders(7)),
            base: "main"
        }
    );
    assert_eq!(
        parsed(&["comment-edit", "orders", "99"], &["--inline"]),
        Action::CommentEdit {
            repo: "orders",
            id: "99"
        }
    );
    assert_eq!(
        parsed(&["comment-delete", "orders", "99"], &[]),
        Action::CommentDelete {
            repo: "orders",
            id: "99"
        }
    );
}

#[test]
fn the_queue_order_and_the_live_line_read_their_flag() {
    assert_eq!(
        parsed(&["queue-order"], &["--auto"]),
        Action::ReviewQueue(Ok(ReviewQueue::Reset))
    );
    assert_eq!(
        parsed(&["queue-order"], &[]),
        Action::ReviewQueue(Ok(ReviewQueue::Listed))
    );
    assert_eq!(
        parsed(&["queue-order", "orders#7", "orders#3"], &["--auto"]),
        Action::ReviewQueue(Ok(ReviewQueue::Order(&["orders#7", "orders#3"])))
    );
    assert_eq!(
        parsed(&["now", "orders", "7", "reads the diff"], &[]),
        Action::Fix(Ok(Fix::Now(Ok("reads the diff"))))
    );
    assert_eq!(
        parsed(&["now", "SHOP-12", "writes the plan"], &[]),
        Action::Fix(Ok(Fix::Now(Ok("writes the plan"))))
    );
    assert_eq!(
        parsed(&["now", "orders", "7"], &["--clear"]),
        Action::Fix(Ok(Fix::Now(Ok(""))))
    );
}

#[test]
fn a_pr_word_in_a_wrong_shape_parses_into_its_own_line_and_exit_code() {
    let no_number = || refused("x is not a PR number");
    let not_how = |word: &str, how: &str| {
        usage(format!(
            "that is not how ticket-workflow {word} is written: {}",
            Binary::said(how)
        ))
    };
    assert_eq!(
        parsed(&["open", "orders"], &[]),
        Action::Fix(Err(usage("usage: ticket-workflow open <repo> <pr> ...")))
    );
    assert_eq!(
        parsed(&["open", "orders", "x", "more"], &[]),
        Action::Fix(Err(no_number()))
    );
    assert_eq!(
        parsed(&["open", "orders", "7", "more"], &[]),
        Action::Fix(Err(not_how("open", "see ticket-workflow guard words fix")))
    );
    assert_eq!(
        parsed(&["resolve", "orders"], &[]),
        Action::Fix(Err(usage(
            "usage: ticket-workflow resolve <repo> <thread id>"
        )))
    );
    assert_eq!(
        parsed(&["conflicts-solved", "orders", "x", "more"], &[]),
        Action::Conflict(Err(not_how(
            "conflicts-solved",
            "see ticket-workflow guard words conflict"
        )))
    );
    assert_eq!(
        parsed(&["conflicts-solved", "orders", "x"], &[]),
        Action::Conflict(Err(no_number()))
    );
    assert_eq!(
        parsed(&["unwait", "orders"], &[]),
        Action::Merge(Err(not_how(
            "unwait",
            "see ticket-workflow guard words fix"
        )))
    );
    assert_eq!(
        parsed(&["check-call", "orders", "x", "why"], &[]),
        Action::Merge(Err(no_number()))
    );
    assert_eq!(
        parsed(&["review-stop", "orders"], &[]),
        Action::ReviewQueue(Err(not_how("review-stop", QUEUE_WORDS)))
    );
    assert_eq!(
        parsed(&["review-now", "orders", "x"], &[]),
        Action::ReviewQueue(Err(no_number()))
    );
    for words in [
        &["now"][..],
        &["now", "orders", "7"],
        &["now", "SHOP-12", "7"],
        &["now", "orders", "x", "reads the diff"],
    ] {
        assert_eq!(
            parsed(words, &[]),
            Action::Fix(Ok(Fix::Now(Err(usage(
                "usage: ticket-workflow now <repo> <pr> \"<doing>\" [--waits <what> --on <who>] | --clear"
            )))))
        );
    }
    assert_eq!(
        parsed(&["checkout", "orders", "x"], &[]),
        Action::Checkout(Err(no_number()))
    );
    assert_eq!(
        parsed(&["reply", "orders", "x", "12", "done"], &[]),
        Action::Reply {
            pr: Err(no_number()),
            id: "12",
            text: &["done"]
        }
    );
    assert_eq!(
        parsed(&["pr-edit", "orders"], &[]),
        Action::PrEdit(Err(refused("orders is not a PR (repo#number)")))
    );
}
