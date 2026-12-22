use super::*;
use crate::reports::one_pr;
use prw_pr::picture::{PrFlags, Review, Said, Say, Thread};

fn at(minute: u32) -> String {
    format!("2026-11-02T10:{minute:02}:00Z")
}

fn url(minute: u32) -> String {
    format!("https://github.com/acme/orders/pull/1#discussion_r{minute}")
}

fn reply(by: &str, minute: u32) -> Said {
    Said {
        by: by.into(),
        at: at(minute),
        kind: Said::REPLY.into(),
        url: url(minute),
    }
}

fn thread_of(by: &str) -> Thread {
    Thread {
        id: format!("t-{by}"),
        by: by.into(),
        ..Thread::default()
    }
}

fn summary_by(by: &str, minute: u32) -> Said {
    Said {
        kind: "review".into(),
        ..reply(by, minute)
    }
}

fn thread_of_summary(summary: &Said) -> Thread {
    Thread {
        id: "R-1".into(),
        url: summary.url.clone(),
        ..thread_of(&summary.by)
    }
}

fn your_pr() -> Picture {
    Picture {
        mine: true,
        ..Picture::default()
    }
}

fn told(before: Picture, found: Picture) -> Vec<(&'static str, String)> {
    of(&one_pr(before, found))
        .into_iter()
        .map(|event| (event.kind, event.text))
        .collect()
}

fn comment_from(by: &str) -> (&'static str, String) {
    ("comment", format!("orders #1: comment from {by}"))
}

#[test]
fn an_answer_in_a_thread_already_there_on_your_pr_is_a_comment() {
    let before = Picture {
        threads: vec![thread_of("dana")],
        ..your_pr()
    };
    let found = Picture {
        said: vec![reply("omar", 5)],
        ..before.clone()
    };

    assert_eq!(told(before, found), [comment_from("omar")]);
}

#[test]
fn an_answer_to_your_own_comment_on_a_teammates_pr_is_a_comment() {
    let before = Picture {
        reviews: vec![Review {
            mine: true,
            ..Review::default()
        }],
        ..Picture::default()
    };
    let found = Picture {
        said: vec![reply("dana", 5)],
        ..before.clone()
    };

    assert_eq!(told(before, found), [comment_from("dana")]);
}

#[test]
fn a_thread_opened_again_is_no_new_comment() {
    let before = Picture {
        resolved_threads: vec![thread_of("dana")],
        said: vec![reply("dana", 5)],
        ..your_pr()
    };
    let found = Picture {
        threads: vec![thread_of("dana")],
        resolved_threads: Vec::new(),
        ..before.clone()
    };

    assert_eq!(told(before, found), []);
}

#[test]
fn an_answer_already_read_is_told_once() {
    let picture = Picture {
        threads: vec![thread_of("dana")],
        said: vec![reply("omar", 5)],
        ..your_pr()
    };

    assert_eq!(told(picture.clone(), picture), []);
}

#[test]
fn each_new_answer_is_told_and_the_ones_before_are_not() {
    let before = Picture {
        said: vec![reply("dana", 1)],
        ..your_pr()
    };
    let found = Picture {
        said: vec![reply("dana", 1), reply("omar", 2), reply("dana", 3)],
        ..your_pr()
    };

    assert_eq!(
        told(before, found),
        [comment_from("omar"), comment_from("dana")]
    );
}

#[test]
fn a_new_thread_that_already_has_an_answer_is_told_once() {
    let found = Picture {
        threads: vec![Thread {
            comments: vec![Say {
                url: url(5),
                ..Say::default()
            }],
            ..thread_of("dana")
        }],
        said: vec![reply("omar", 5)],
        ..your_pr()
    };

    assert_eq!(told(your_pr(), found), [comment_from("dana")]);
}

#[test]
fn an_older_answer_that_a_deleted_one_uncovers_is_not_new() {
    let with = |minutes: [u32; 3]| Picture {
        said: minutes.map(|minute| reply("dana", minute)).into(),
        ..your_pr()
    };

    assert_eq!(told(with([1, 2, 3]), with([0, 1, 2])), []);
}

#[test]
fn an_answer_sent_after_the_newest_one_read_is_told_and_that_one_is_not() {
    let read = reply("omar", 15);
    let sent_late = reply("dana", 30);
    let before = Picture {
        said: vec![read.clone()],
        ..your_pr()
    };
    let found = Picture {
        said: vec![read, sent_late],
        ..your_pr()
    };

    assert_eq!(told(before, found), [comment_from("dana")]);
}

#[test]
fn an_answer_already_read_is_not_told_again_when_its_time_moves_to_when_it_was_sent() {
    let written = reply("dana", 0);
    let before = Picture {
        said: vec![written.clone()],
        ..your_pr()
    };
    let found = Picture {
        said: vec![Said {
            at: at(30),
            ..written
        }],
        ..your_pr()
    };

    assert_eq!(told(before, found), []);
}

#[test]
fn an_answer_on_a_pr_you_are_not_in_is_no_news() {
    let found = Picture {
        said: vec![reply("dana", 5)],
        ..Picture::default()
    };

    assert_eq!(told(Picture::default(), found.clone()), []);
    let asked = PrFlags {
        review_requested: true,
        ..PrFlags::default()
    };
    assert_eq!(
        told(
            Picture::default(),
            Picture {
                flags: asked,
                ..found
            }
        ),
        [comment_from("dana")]
    );
}

#[test]
fn an_answer_that_brings_an_approvals_summary_back_is_told_once() {
    let summary = summary_by("ann", 1);
    let before = Picture {
        said: vec![summary.clone()],
        ..your_pr()
    };
    let found = Picture {
        threads: vec![thread_of_summary(&summary)],
        said: vec![summary, reply("ann", 5)],
        ..your_pr()
    };

    assert_eq!(told(before, found), [comment_from("ann")]);
}

#[test]
fn an_approvals_summary_that_comes_back_with_no_new_word_is_no_news() {
    let summary = summary_by("ann", 1);
    let before = Picture {
        said: vec![summary.clone()],
        ..your_pr()
    };
    let found = Picture {
        threads: vec![thread_of_summary(&summary)],
        ..before.clone()
    };

    assert_eq!(told(before, found), []);
}
