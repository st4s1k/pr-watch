use super::*;
use crate::picture::Say;

fn said(by: &str, mine: bool) -> Say {
    Say {
        by: by.into(),
        mine,
        ..Say::default()
    }
}

fn thread(opener: &str, comments: Vec<Say>) -> Thread {
    Thread {
        by: opener.into(),
        comments,
        ..Thread::default()
    }
}

#[test]
fn the_reader_is_the_author_of_the_latest_comment_that_is_not_yours() {
    let both = thread(
        "ann",
        vec![said("ann", false), said("bob", false), said("me", true)],
    );
    assert_eq!(Readers::reader(&both), Some("bob"));
}

#[test]
fn a_thread_with_no_comments_listed_is_read_by_who_opened_it() {
    assert_eq!(Readers::reader(&thread("ann", Vec::new())), Some("ann"));
}

#[test]
fn nobody_reads_for_a_bot_a_missing_login_or_a_left_account() {
    for login in ["ci-helper[bot]", "CI-Helper[BOT]", "", "ghost"] {
        let one = thread(login, vec![said(login, false), said("me", true)]);
        assert_eq!(Readers::reader(&one), None, "{login}");
    }
    let flagged = Thread {
        bot: true,
        ..thread("ci", vec![said("ci", false)])
    };
    assert_eq!(Readers::reader(&flagged), None);
}
