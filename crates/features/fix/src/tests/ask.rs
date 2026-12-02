use prw_pr::picture::Say;

use super::*;

fn say(text: &str, mine: bool) -> Say {
    Say {
        text: text.into(),
        mine,
        ..Say::default()
    }
}

fn thread(body: &str, comments: Vec<Say>) -> Thread {
    Thread {
        body: body.into(),
        comments,
        ..Thread::default()
    }
}

#[test]
fn each_word_of_a_message_ask_is_found_in_the_body_in_any_case() {
    for body in [
        "Please fix the commit message",
        "The COMMIT MSG is wrong",
        "reword this",
        "The squash message says it too",
    ] {
        assert!(Ask::about_message(&thread(body, Vec::new())), "{body}");
    }
}

#[test]
fn a_later_comment_of_a_teammate_counts_and_my_own_does_not() {
    let reviewer = vec![say("why?", false), say("and the commit message", false)];
    assert!(Ask::about_message(&thread("move the enum", reviewer)));
    let mine = vec![say("I will fix the commit message", true)];
    assert!(!Ask::about_message(&thread("move the enum", mine)));
}

#[test]
fn a_thread_with_no_such_ask_is_not_one() {
    assert!(!Ask::about_message(&thread("move the enum", Vec::new())));
}
