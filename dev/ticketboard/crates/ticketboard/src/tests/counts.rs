use super::*;
use crate::acceptance::AccGroup;
use crate::model::Tone;
use crate::stack::StackNode;

#[test]
fn the_share_rounds_half_up_and_nothing_of_nothing_is_zero() {
    let got =
        [(11, 18), (15, 24), (1, 8), (0, 0), (18, 18)].map(|(done, total)| percent(done, total));
    assert_eq!(got, [61, 63, 13, 0, 100]);
}

#[test]
fn a_story_that_is_its_own_subtask_has_none_and_a_key_in_two_repos_counts_once() {
    let count = |story: &str, keys: &[&str]| subtasks(story, keys.iter().copied());
    assert_eq!(count("ABC-500", &["ABC-500"]), 0);
    assert_eq!(
        count("ABC-100", &["ABC-101", "ABC-102", "ABC-102", "ABC-103"]),
        3
    );
    assert_eq!(count("ABC-100", &[]), 0);
}

fn node(number: Option<u64>) -> StackNode {
    StackNode {
        branch: format!("feature/{}", number.unwrap_or(0)),
        number,
        url: number.map_or(String::new(), |n| {
            format!("https://github.example/acme/pull/{n}")
        }),
        key: "ABC-100".into(),
        id: String::new(),
        mine: true,
        title: String::new(),
    }
}

fn chain(nodes: Vec<StackNode>) -> Chain {
    Chain {
        repo: "acme-invoices".into(),
        base: "main".into(),
        nodes,
    }
}

#[test]
fn a_pr_under_two_chains_counts_once_and_a_branch_with_no_pr_does_not() {
    let both = [chain(vec![node(Some(149)), node(Some(150))])];
    assert_eq!(open_prs(&both), 2);
    let shared = [
        chain(vec![node(Some(149)), node(Some(150))]),
        chain(vec![node(Some(149)), node(None)]),
    ];
    assert_eq!(open_prs(&shared), 2);
}

fn ticket(key: &str, rel: &str, status: &str) -> Ticket {
    Ticket {
        key: key.into(),
        rel: rel.into(),
        summary: String::new(),
        status: status.into(),
        via: String::new(),
        how: String::new(),
        assignee: String::new(),
        updated: String::new(),
        closed: status == "Closed",
        url: String::new(),
        prs: None,
    }
}

#[test]
fn the_jira_card_counts_its_open_tickets_and_the_blocked_among_them() {
    let tickets = [
        ticket("ABC-100", "story", "Pending"),
        ticket("ABC-102", "subtask", "Pending"),
        ticket("ABC-300", "linked", "Blocked"),
        ticket("ABC-101", "subtask", "Closed"),
        ticket("XY-17", "linked", "In Progress"),
        ticket("ABC-298", "linked", "Closed"),
        ticket("ABC-332", "linked", "Testing"),
        ticket("ABC-334", "linked", "To Do"),
        ticket("ABC-331", "linked", "Closed"),
    ];
    assert_eq!(jira(&tickets), (5, 1));
    assert_eq!(jira(&[]), (0, 0));
    assert_eq!(Tone::Red, tickets[2].tone().expect("a colour"));
}

fn group(state: &str, acs: &str) -> AccGroup {
    AccGroup {
        state: state.into(),
        mark: String::new(),
        tone: Tone::Dim,
        acs: acs.into(),
        what: String::new(),
        need: String::new(),
    }
}

fn acc(total: u32, met: usize, groups: Vec<AccGroup>) -> Acceptance {
    Acceptance {
        total,
        met,
        groups,
        table: false,
    }
}

#[test]
fn the_acceptance_line_says_each_state_or_all_met_with_the_nfrs_apart() {
    let said = [
        acc(6, 0, vec![group("review", "AC 1–6")]),
        acc(
            7,
            5,
            vec![group("met", "AC 1–4, 7"), group("loose", "AC 5–6")],
        ),
        acc(6, 6, vec![group("met", "AC 1–6")]),
        acc(
            5,
            0,
            vec![
                group("running", "AC 2–3"),
                group("missing", "AC 5"),
                group("drafted", "AC 1"),
                group("untested", "AC 4"),
                group("ignored", "AC 6"),
            ],
        ),
        acc(
            1,
            1,
            vec![group("met", "AC 1"), group("tested", "NFR latency")],
        ),
    ]
    .map(|a| acceptance(&a));
    assert_eq!(
        said,
        [
            "6 in review",
            "5 met · 2 untracked",
            "6 of 6 met",
            "2 CI running · 1 test not found · 1 drafted · 1 untested · 1 ignored",
            "1 of 1 met · NFR 0 of 1 met",
        ]
    );
}
