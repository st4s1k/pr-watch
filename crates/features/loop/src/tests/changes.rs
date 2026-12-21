use super::*;
use prw_pr::picture::{Checks, FailedCheck};

fn red(names: &[&str]) -> Checks {
    Checks {
        failing: u32::try_from(names.len()).unwrap(),
        rows: names
            .iter()
            .map(|name| FailedCheck {
                name: name.to_string(),
                ..FailedCheck::default()
            })
            .collect(),
        ..Checks::default()
    }
}

fn said(old: &Picture, new: &Picture) -> Vec<String> {
    Changes { old, new }
        .moved()
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn a_push_a_check_a_review_a_conflict_and_an_end_each_have_their_words() {
    let old = Picture {
        head: "aaaaaaa1".parse().ok(),
        checks: red(&["lint"]),
        ..Picture::default()
    };
    let new = Picture {
        head: "bbbbbbb2".parse().ok(),
        checks: red(&["unit"]),
        approvals: 1,
        waits: vec!["changes requested".into()],
        main_diff: prw_pr::picture::MainDiff {
            conflicts: true,
            ..Default::default()
        },
        merged: true,
        ..Picture::default()
    };
    assert_eq!(
        said(&old, &new),
        [
            "pushed bbbbbbb",
            "lint passed",
            "unit failed",
            "approved",
            "changes requested",
            "conflict with its base",
            "closed or merged"
        ]
    );
    assert!(
        Changes {
            old: &old,
            new: &new
        }
        .moved()[2]
            .1,
        "a check that failed needs a look"
    );
    assert_eq!(said(&new, &new), Vec::<String>::new());
}

#[test]
fn a_pr_is_a_first_look_opened_not_read_or_no_change_and_the_news_follows() {
    let key = |number: u64| format!("orders#{number}");
    let pic = |number: u64| Picture {
        key: key(number),
        ..Picture::default()
    };
    let report = Report {
        repos: 1,
        calls: 0,
        names: 0,
        read: Vec::new(),
        unread: vec![(
            "web".into(),
            prw_types::PrNumber::new(4),
            "took too long".into(),
        )],
        seen: ["orders".to_string()].into(),
        failed: Vec::new(),
        slow: Vec::new(),
        stuck: Vec::new(),
        worked: Vec::new(),
        prs: Vec::new(),
        found: vec![pic(1), pic(2)],
        before: [(key(1), pic(1))].into(),
        jira: prw_tickets::Step {
            state: "done",
            summary: String::new(),
            lines: Vec::new(),
            seconds: 0.0,
        },
        main: Vec::new(),
        gone_servers: Vec::new(),
    };
    let news = [Event {
        kind: "comment",
        key: key(1),
        text: "orders #1: comment from dana".into(),
    }];
    let told = Changes::of(&report, &news);
    let said = |at: usize| {
        told[at]["said"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["text"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(said(0), ["comment from dana"]);
    assert_eq!(said(1), ["opened"]);
    assert_eq!(said(2), ["not read: took too long"]);
    assert_eq!(told[2]["said"][0]["amber"], true);
    let fresh = Report {
        seen: std::collections::HashSet::new(),
        before: std::collections::HashMap::new(),
        unread: Vec::new(),
        ..report
    };
    assert_eq!(Changes::of(&fresh, &[])[0]["said"][0]["text"], "first look");
}

#[test]
fn a_cut_pr_with_its_kept_card_shows_once_as_not_read() {
    let pic = |number: u64| Picture {
        key: format!("orders#{number}"),
        ..Picture::default()
    };
    let report = Report {
        repos: 1,
        calls: 0,
        names: 0,
        read: Vec::new(),
        unread: vec![(
            "orders".into(),
            prw_types::PrNumber::new(1),
            "GitHub's read is cut".into(),
        )],
        seen: ["orders".to_string()].into(),
        failed: Vec::new(),
        slow: Vec::new(),
        stuck: Vec::new(),
        worked: Vec::new(),
        prs: Vec::new(),
        found: vec![pic(1), pic(2)],
        before: [
            ("orders#1".to_string(), pic(1)),
            ("orders#2".to_string(), pic(2)),
        ]
        .into(),
        jira: prw_tickets::Step {
            state: "done",
            summary: String::new(),
            lines: Vec::new(),
            seconds: 0.0,
        },
        main: Vec::new(),
        gone_servers: Vec::new(),
    };

    let told = Changes::of(&report, &[]);

    let rows: Vec<(u64, &str)> = told
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["number"].as_u64().unwrap(),
                row["said"][0]["text"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [(2, "no change"), (1, "not read: GitHub's read is cut")]
    );
}

fn one_pr(before: Picture, found: Picture) -> Report {
    Report {
        repos: 1,
        calls: 0,
        names: 0,
        read: Vec::new(),
        unread: Vec::new(),
        seen: ["orders".to_string()].into(),
        failed: Vec::new(),
        slow: Vec::new(),
        stuck: Vec::new(),
        worked: Vec::new(),
        prs: Vec::new(),
        found: vec![Picture {
            key: "orders#1".into(),
            ..found
        }],
        before: [(
            "orders#1".to_string(),
            Picture {
                key: "orders#1".into(),
                ..before
            },
        )]
        .into(),
        jira: prw_tickets::Step {
            state: "done",
            summary: String::new(),
            lines: Vec::new(),
            seconds: 0.0,
        },
        main: Vec::new(),
        gone_servers: Vec::new(),
    }
}

fn told(report: &Report, news: &[Event]) -> Vec<String> {
    Changes::of(report, news)[0]["said"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["text"].as_str().unwrap().to_string())
        .collect()
}

fn news(kind: &'static str, text: &str) -> [Event; 1] {
    [Event {
        kind,
        key: "orders#1".into(),
        text: text.into(),
    }]
}

#[test]
fn an_approval_the_event_also_names_is_said_once() {
    let report = one_pr(
        Picture::default(),
        Picture {
            approvals: 1,
            ..Picture::default()
        },
    );

    let said = told(&report, &news("approval", "orders #1: approved"));

    assert_eq!(said, ["approved"]);
}

#[test]
fn a_merge_the_event_names_says_merged_in_place_of_closed_or_merged() {
    let report = one_pr(
        Picture::default(),
        Picture {
            merged: true,
            ..Picture::default()
        },
    );

    let said = told(&report, &news("merge", "orders #1: merged"));

    assert_eq!(said, ["merged"]);
}

#[test]
fn a_close_the_event_names_says_closed_in_place_of_closed_or_merged() {
    let report = one_pr(
        Picture::default(),
        Picture {
            closed: true,
            ..Picture::default()
        },
    );

    let said = told(&report, &news("closed", "orders #1: closed"));

    assert_eq!(said, ["closed"]);
}

#[test]
fn a_merge_with_no_event_still_says_closed_or_merged() {
    let report = one_pr(
        Picture::default(),
        Picture {
            merged: true,
            ..Picture::default()
        },
    );

    let said = told(&report, &[]);

    assert_eq!(said, ["closed or merged"]);
}

#[test]
fn a_red_check_the_event_also_names_is_said_once_by_its_name() {
    let report = one_pr(
        Picture::default(),
        Picture {
            checks: red(&["unit"]),
            ..Picture::default()
        },
    );
    let event = news("red-check", "orders #1: a required check failed");

    let said = told(&report, &event);
    let lines = Changes::of(&report, &event)[0]["said"].clone();

    assert_eq!(said, ["unit failed"]);
    assert_eq!(lines[0], line("unit failed", true));
}

#[test]
fn two_red_checks_the_event_also_names_are_said_by_their_names_only() {
    let report = one_pr(
        Picture::default(),
        Picture {
            checks: red(&["lint", "unit"]),
            ..Picture::default()
        },
    );

    let said = told(
        &report,
        &news("red-check", "orders #1: a required check failed"),
    );

    assert_eq!(said, ["lint failed", "unit failed"]);
}

#[test]
fn a_red_check_with_no_named_row_keeps_the_event_words() {
    let report = one_pr(
        Picture::default(),
        Picture {
            checks: Checks {
                failing: 1,
                ..Checks::default()
            },
            ..Picture::default()
        },
    );

    let said = told(
        &report,
        &news("red-check", "orders #1: a required check failed"),
    );

    assert_eq!(said, ["a required check failed"]);
}
