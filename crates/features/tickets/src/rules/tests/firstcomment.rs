use prw_core::jira::adf;
use prw_types::PrNumber;

use super::FirstComment;
use crate::rules::dev::Dev;
use crate::rules::drawing::Drawing;
use crate::rules::known::Known;
use crate::rules::part::Part;
use crate::rules::pull::Pull;
use crate::rules::pullstate::PullState;
use crate::rules::storyfacts::StoryFacts;

fn part(key: &str, mine: bool, over: bool) -> Part {
    Part {
        key: key.into(),
        status: "In Progress".into(),
        mine,
        over,
        ..Part::default()
    }
}

fn pull(ticket: &str, state: PullState, mine: bool) -> Pull {
    Pull {
        repo: "shop".into(),
        number: PrNumber::new(7),
        url: "https://github.com/acme/shop/pull/7".into(),
        ticket: ticket.into(),
        title: "ABC-13 Adds the price".into(),
        state,
        mine,
        ..Pull::default()
    }
}

fn story(parts: Vec<Part>, pulls: Vec<Pull>) -> StoryFacts {
    StoryFacts {
        key: "ABC-12".into(),
        parts,
        pulls,
        ..StoryFacts::default()
    }
}

#[test]
fn it_is_due_at_the_first_ready_pull_or_when_a_part_with_no_code_ends() {
    let merged = PullState::Merged {
        sha: "abc1234".into(),
        dev: Dev::Unknown,
    };
    let open = || vec![part("ABC-13", true, false)];
    let cases = [
        (
            "open",
            story(open(), vec![pull("ABC-13", PullState::Open, true)]),
            true,
        ),
        (
            "merged",
            story(open(), vec![pull("ABC-13", merged, true)]),
            true,
        ),
        (
            "draft",
            story(open(), vec![pull("ABC-13", PullState::Draft, true)]),
            false,
        ),
        (
            "closed",
            story(open(), vec![pull("ABC-13", PullState::Closed, true)]),
            false,
        ),
        (
            "a teammate's pull",
            story(open(), vec![pull("ABC-13", PullState::Open, false)]),
            false,
        ),
        (
            "no code, over",
            story(vec![part("ABC-13", true, true)], vec![]),
            true,
        ),
        ("no code, open", story(open(), vec![]), false),
        (
            "a teammate's part over",
            story(vec![part("ABC-14", false, true)], vec![]),
            false,
        ),
    ];
    for (name, facts, want) in cases {
        assert_eq!(FirstComment { facts: &facts }.due(), want, "{name}");
    }
}

#[test]
fn the_first_comment_has_no_summary_and_for_qa_not_yet() {
    let facts = story(
        vec![part("ABC-13", true, false)],
        vec![pull("ABC-13", PullState::Open, true)],
    );
    let drawing = Drawing {
        facts: &facts,
        before: None,
        known: &Known {
            statuses: Vec::new(),
            people: Vec::new(),
        },
        make: true,
    };
    let nodes = drawing.of(&FirstComment { facts: &facts }.nodes()).unwrap();
    let kinds: Vec<String> = nodes
        .iter()
        .map(|node| {
            if node["type"] == "table" {
                format!("table of {}", node["content"].as_array().unwrap().len())
            } else {
                adf::plain(node).trim().to_string()
            }
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "Status",
            "Pull requests",
            "table of 2",
            "Waiting on",
            "Review and merge of shop#7.",
            "For QA",
            "No: not yet"
        ]
    );
    let again = Drawing {
        make: false,
        ..drawing
    };
    assert_eq!(again.of(&nodes), None);
}
