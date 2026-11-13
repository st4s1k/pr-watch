use super::*;

#[test]
fn a_mark_names_the_newest_teammate_comment() {
    let say = |id, mine| Say {
        id,
        mine,
        ..Say::default()
    };
    let mut thread = Thread {
        id: "t-1".into(),
        ..Thread::default()
    };
    assert_eq!(thread.mark(), "t-1");
    thread.comments = vec![say(101, false), say(103, false), say(104, true)];
    assert_eq!(thread.mark(), "t-1@103");
    assert!(thread.named("t-1") && thread.named("103") && thread.named("c101"));
    assert!(!thread.named("999") && !thread.named("0"));
}

fn reviewed_at_nine() -> Picture {
    Picture {
        head: "h1".into(),
        reviews: vec![Review {
            mine: true,
            head: "h1".into(),
            at: "2026-11-02T09:00:00Z".into(),
            ..Review::default()
        }],
        ..Picture::default()
    }
}

fn said(by: &str, at: &str) -> Said {
    Said {
        by: by.into(),
        at: at.into(),
    }
}

#[test]
fn a_word_after_your_review_is_news_and_one_before_it_is_not() {
    let mut picture = reviewed_at_nine();
    picture.said = vec![
        said("eve", "2026-11-02T08:59:00Z"),
        said("bob", "2026-11-02T09:30:00Z"),
    ];
    assert_eq!(picture.news(), ["bob"]);
    assert!(!picture.reviewed());
    picture.said = vec![said("eve", "2026-11-02T08:59:00Z")];
    assert!(picture.news().is_empty());
    assert!(picture.reviewed());
}

#[test]
fn the_pass_that_began_moves_the_line_and_lists_the_threads_it_found_resolved() {
    let mut picture = reviewed_at_nine();
    picture.said = vec![said("eve", "2026-11-02T09:30:00Z")];
    picture.resolved = vec![
        Resolved {
            id: "a".into(),
            by: "eve".into(),
            ..Default::default()
        },
        Resolved {
            id: "b".into(),
            by: "bob".into(),
            ..Default::default()
        },
    ];
    picture.marked = Mark {
        head: "h1".into(),
        at: "2026-11-02T10:00:00Z".into(),
        resolved: vec!["a".into()],
    };
    assert_eq!(
        picture.news(),
        ["bob"],
        "a is listed by the mark, eve's word is older than it"
    );
}

#[test]
fn your_own_pr_and_a_head_never_reviewed_have_no_news() {
    let mut picture = reviewed_at_nine();
    picture.said = vec![said("eve", "2026-11-02T09:30:00Z")];
    picture.mine = true;
    assert!(picture.news().is_empty());
    picture.mine = false;
    picture.reviews.clear();
    assert!(picture.news().is_empty());
}
