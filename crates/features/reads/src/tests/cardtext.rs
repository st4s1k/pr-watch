use mockall::predicate::eq;
use prw_answers::mineparts::{CardFold, FoldLine, FoldOwner, FoldRow};
use prw_answers::myprs::{
    Band, Card, CardAuto, CardMark, CardReview, CardStep, Fact, Group, MyPrs, PlanCriterion, Sub,
};
use prw_answers::queue::{QueueAnswer, QueueList, QueueMark, QueueRow};
use prw_types::clock;
use prw_types::failure::usage;

use super::*;
use crate::cardparts::MockCardParts;

const NOW: i64 = 1_793_610_000;

fn card(key: &str, ticket: &str, word: &str) -> Card {
    Card {
        key: key.into(),
        ticket: Some(ticket.into()),
        word: word.into(),
        mark: CardMark::Idle,
        fact: Some(Fact {
            text: format!("{key} waits on a person"),
            ..Fact::default()
        }),
        fold: Some(CardFold {
            line: FoldLine {
                state: "not".into(),
                left: Some(2),
                ..FoldLine::default()
            },
            rows: vec![FoldRow {
                title: format!("Retry cap of {key}"),
                owner: FoldOwner {
                    said: "your session · idle".into(),
                    ..FoldOwner::default()
                },
                ..FoldRow::default()
            }],
            ..CardFold::default()
        }),
        steps: vec![CardStep {
            name: "Review".into(),
            word: "Waiting".into(),
            doing: "reads the diff".into(),
            ..CardStep::default()
        }],
        review: Some(CardReview {
            count: "1 of 2 met".into(),
            ..CardReview::default()
        }),
        auto: CardAuto {
            auto_fix: true,
            auto_push: false,
        },
        plan: vec![PlanCriterion {
            text: "Retry is capped".into(),
            status: "done".into(),
            ..PlanCriterion::default()
        }],
        ..Card::default()
    }
}

fn my_prs_of(cards: Vec<Card>, groups: Vec<Group>) -> MyPrs {
    MyPrs {
        band: Band {
            cards,
            groups,
            ..Band::default()
        },
        ..MyPrs::default()
    }
}

fn bare(cards: Vec<Card>, actions: Vec<String>) -> MockCardParts {
    let mut parts = MockCardParts::new();
    parts
        .expect_my_prs()
        .returning(move || Ok(my_prs_of(cards.clone(), Vec::new())));
    parts.expect_actions().returning(move || actions.clone());
    parts
        .expect_queue()
        .returning(|| Ok(QueueAnswer::default()));
    parts
}

fn queue_of(rows: Vec<QueueRow>, notes: Vec<String>) -> QueueAnswer {
    QueueAnswer {
        queues: vec![QueueList {
            name: "mine".into(),
            rows,
            ..QueueList::default()
        }],
        notes,
        placed: false,
    }
}

fn queue_row(key: &str, mark: QueueMark, why: &str) -> QueueRow {
    QueueRow {
        key: key.into(),
        mark,
        why: why.into(),
        ..QueueRow::default()
    }
}

fn ready(cards: Vec<Card>, sessions: Vec<String>, actions: Vec<String>) -> MockCardParts {
    let mut parts = bare(cards, actions);
    parts
        .expect_sessions()
        .returning(move |_, _| Ok(sessions.clone()));
    parts
}

fn with_texts(parts: &mut MockCardParts, prs: &[(&'static str, &'static str)]) {
    parts
        .expect_ticket()
        .returning(|key| Ok(format!("{key} · Retry uploads\nstatus: In Progress\n")));
    for (repo, number) in prs {
        let key = prw_types::PrKey::new((*repo).parse().unwrap(), number.parse().unwrap());
        parts.expect_pr().with(eq(key)).returning(|pr| {
            Ok(format!(
                "{} #{} · Retry\nchecks:\n  failing: build (FAILURE)\n",
                pr.repo(),
                pr.number()
            ))
        });
    }
}

#[test]
fn a_ticket_with_two_prs_holds_the_ticket_each_prs_checks_the_state_word_the_fold_and_the_sessions()
{
    let mut parts = ready(
        vec![
            card("orders#186", "API-8120", "Not ready"),
            card("orders#187", "API-8120", "Needs rebase"),
        ],
        vec![
            "fix#186  API-8120-orders-186-fix  working  since 2026-11-02T08:00:00Z".into(),
            "review#187  API-8120-orders-187-review  ended  since 2026-11-02T08:00:00Z".into(),
        ],
        vec![],
    );
    with_texts(&mut parts, &[("orders", "186"), ("orders", "187")]);
    let text = CardText::of(&parts).text("API-8120", NOW).unwrap();
    assert!(
        text.starts_with(&format!(
            "Card API-8120, read {}. `ticket-workflow read card API-8120` reads it again.\n",
            clock::stamp(NOW)
        )),
        "{text}"
    );
    assert!(
        text.contains("Jira API-8120\nAPI-8120 · Retry uploads"),
        "{text}"
    );
    assert_eq!(
        text.matches("failing: build (FAILURE)").count(),
        2,
        "{text}"
    );
    assert!(text.contains("PR orders#186\n") && text.contains("PR orders#187\n"));
    assert!(text.contains("PR Watch: Not ready · idle"), "{text}");
    assert!(text.contains("PR Watch: Needs rebase · idle"), "{text}");
    assert!(text.contains("ready: not · 2 left"), "{text}");
    assert!(
        text.contains("not ready:\n  Retry cap of orders#186 · your session · idle"),
        "{text}"
    );
    assert!(text.contains("Review Waiting · reads the diff"), "{text}");
    assert!(text.contains("review: 1 of 2 met"), "{text}");
    assert!(text.contains("Auto-fix on · Auto-push off"), "{text}");
    assert!(
        text.contains("plan criteria:\n  Retry is capped · done"),
        "{text}"
    );
    assert!(!text.contains("a long body"), "{text}");
    assert!(
        text.contains(concat!(
            "\nSessions\n",
            "  fix#186  API-8120-orders-186-fix  working  since 2026-11-02T08:00:00Z\n",
            "  review#187  API-8120-orders-187-review  ended  since 2026-11-02T08:00:00Z\n"
        )),
        "{text}"
    );
}

#[test]
fn the_sessions_are_asked_for_by_the_tickets_and_prs_of_the_cards() {
    let mut parts = MockCardParts::new();
    parts.expect_my_prs().returning(|| {
        Ok(my_prs_of(
            vec![
                card("orders#186", "API-8121", "Not ready"),
                card("orders#187", "API-8121", "Not ready"),
            ],
            vec![Group {
                key: "API-8120".into(),
                subs: vec![Sub {
                    key: "API-8121".into(),
                    ..Sub::default()
                }],
                ..Group::default()
            }],
        ))
    });
    parts.expect_actions().returning(Vec::new);
    parts
        .expect_queue()
        .returning(|| Ok(queue_of(Vec::new(), Vec::new())));
    parts
        .expect_sessions()
        .withf(|keys, prs| keys == ["API-8121", "API-8120"] && prs == ["orders#186", "orders#187"])
        .times(1)
        .returning(|_, _| Ok(vec![]));
    with_texts(&mut parts, &[("orders", "186"), ("orders", "187")]);
    CardText::of(&parts).text("API-8120", NOW).unwrap();
}

#[test]
fn a_sessions_read_that_fails_says_not_read_and_the_rest_stays() {
    let mut parts = bare(vec![card("orders#186", "API-8120", "Not ready")], vec![]);
    parts
        .expect_sessions()
        .returning(|_, _| Err(usage("pr-watch.db is locked")));
    with_texts(&mut parts, &[("orders", "186")]);
    let text = CardText::of(&parts).text("orders#186", NOW).unwrap();
    assert!(
        text.contains("\nSessions\nnot read: pr-watch.db is locked"),
        "{text}"
    );
    assert!(text.contains("PR orders#186\n"), "{text}");
}

#[test]
fn a_pr_target_reads_its_own_card_and_that_cards_ticket() {
    let mut parts = ready(
        vec![
            card("orders#186", "API-8135", "Not ready"),
            card("orders#187", "API-8136", "Not ready"),
        ],
        vec![],
        vec![],
    );
    parts
        .expect_ticket()
        .with(eq("API-8135"))
        .times(1)
        .returning(|key| Ok(format!("{key} · Retry\n")));
    parts
        .expect_pr()
        .with(eq(prw_types::PrKey::new(
            "orders".parse().unwrap(),
            prw_types::PrNumber::new(186),
        )))
        .times(1)
        .returning(|_| Ok("orders #186 · Retry\n".into()));
    let text = CardText::of(&parts).text("orders#186", NOW).unwrap();
    assert!(text.contains("Jira API-8135\nAPI-8135 · Retry"), "{text}");
    assert!(!text.contains("orders#187"), "{text}");
    assert!(text.contains("No session on this card yet"), "{text}");
}

#[test]
fn a_pr_with_no_card_says_so_and_reads_no_ticket() {
    let mut parts = ready(
        vec![card("orders#187", "API-8136", "Not ready")],
        vec![],
        vec![],
    );
    parts
        .expect_pr()
        .with(eq(prw_types::PrKey::new(
            "orders".parse().unwrap(),
            prw_types::PrNumber::new(186),
        )))
        .times(1)
        .returning(|_| Ok("orders #186 · Retry\n".into()));
    let text = CardText::of(&parts).text("orders#186", NOW).unwrap();
    assert!(
        text.contains("PR Watch keeps no My PRs card for it"),
        "{text}"
    );
    assert!(!text.contains("Jira "), "{text}");
}

#[test]
fn a_story_takes_the_cards_of_its_subtasks() {
    let mut parts = MockCardParts::new();
    parts.expect_my_prs().returning(|| {
        Ok(my_prs_of(
            vec![
                card("orders#186", "API-8121", "Not ready"),
                card("orders#190", "API-7000", "Not ready"),
            ],
            vec![Group {
                key: "API-8120".into(),
                subs: vec![Sub {
                    key: "API-8121".into(),
                    ..Sub::default()
                }],
                ..Group::default()
            }],
        ))
    });
    parts.expect_sessions().returning(|_, _| Ok(vec![]));
    parts.expect_actions().returning(Vec::new);
    parts
        .expect_queue()
        .returning(|| Ok(queue_of(Vec::new(), Vec::new())));
    with_texts(&mut parts, &[("orders", "186")]);
    let text = CardText::of(&parts).text("API-8120", NOW).unwrap();
    assert!(text.contains("PR orders#186\n"), "{text}");
    assert!(!text.contains("orders#190"), "{text}");
}

#[test]
fn the_newest_five_action_lines_of_the_pr_show_under_it() {
    let ours = [
        "orders#186: the review session orders-186-review started",
        "orders#186: rebased",
        "pr orders#186: reminded in waits_for_github after 4 h",
        "orders#186: description edited, asked by API-8120-orders-186-fix",
        "orders PR 186: folded away 2 old comments",
        "orders#186: private review out of date (API-8120 new comment)",
        "orders#186: orders-186-review closed: replaced by a newer review",
    ];
    let others = [
        "orders#187: rebased",
        "pr orders#187: reminded in waits_for_github after 4 h",
        "orders#1860: rebased",
        "accounts#186: rebased",
        "orders PR 1860: folded away 1 old comment",
        "tickets: API-8120 started in orders",
    ];
    let actions: Vec<String> = ours
        .iter()
        .chain(&others)
        .enumerate()
        .map(|(n, said)| format!("2026-11-02T09:{n:02}:00Z {said}"))
        .collect();
    let mut parts = ready(
        vec![card("orders#186", "API-8120", "Not ready")],
        vec![],
        actions,
    );
    with_texts(&mut parts, &[("orders", "186")]);
    let text = CardText::of(&parts).text("orders#186", NOW).unwrap();
    let (_, lately) = text.split_once("lately:\n").expect("a lately part");
    let lately = lately.split("\nSessions").next().unwrap();
    assert_eq!(lately.lines().count(), 5, "{text}");
    for kept in &ours[2..] {
        assert!(lately.contains(kept), "{text}");
    }
    for gone in ours[..2].iter().chain(&others) {
        assert!(!lately.contains(gone), "{text}");
    }
}

#[test]
fn a_pr_with_no_action_line_says_nothing_today() {
    let mut parts = ready(
        vec![card("orders#186", "API-8120", "Not ready")],
        vec![],
        vec!["2026-11-02T09:00:00Z orders#187: rebased".into()],
    );
    with_texts(&mut parts, &[("orders", "186")]);
    let text = CardText::of(&parts).text("orders#186", NOW).unwrap();
    assert!(text.contains("lately: nothing today"), "{text}");
}

#[test]
fn a_pr_targets_sessions_are_asked_for_by_its_ticket_and_itself() {
    let mut parts = bare(vec![card("orders#186", "API-8135", "Not ready")], vec![]);
    parts
        .expect_sessions()
        .withf(|keys, prs| keys == ["API-8135"] && prs == ["orders#186"])
        .times(1)
        .returning(|_, _| Ok(vec![]));
    with_texts(&mut parts, &[("orders", "186")]);
    CardText::of(&parts).text("orders#186", NOW).unwrap();
}

#[test]
fn a_part_that_fails_says_not_read_and_the_rest_stays() {
    let mut parts = ready(
        vec![card("orders#186", "API-8120", "Not ready")],
        vec![],
        vec![],
    );
    parts
        .expect_ticket()
        .returning(|key| Ok(format!("{key} · Retry uploads\n")));
    parts
        .expect_pr()
        .returning(|_| Err(usage("gh is not signed in")));
    let text = CardText::of(&parts).text("API-8120", NOW).unwrap();
    assert!(text.contains("not read: gh is not signed in"), "{text}");
    assert!(
        text.contains("Jira API-8120\nAPI-8120 · Retry uploads"),
        "{text}"
    );
    assert!(text.contains("Sessions"), "{text}");
    assert!(text.contains("PR Watch: Not ready · idle"), "{text}");
}

#[test]
fn a_card_list_that_fails_says_not_read_and_the_ticket_stays() {
    let mut parts = MockCardParts::new();
    parts
        .expect_my_prs()
        .returning(|| Err(usage("prw serve is not running")));
    parts.expect_sessions().returning(|_, _| Ok(vec![]));
    parts.expect_actions().returning(Vec::new);
    parts
        .expect_ticket()
        .returning(|key| Ok(format!("{key} · Retry uploads\n")));
    let text = CardText::of(&parts).text("API-8120", NOW).unwrap();
    assert!(
        text.contains("PR Watch: not read: prw serve is not running"),
        "{text}"
    );
    assert!(text.contains("Jira API-8120"), "{text}");
}

#[test]
fn a_target_that_is_no_key_is_refused() {
    let parts = MockCardParts::new();
    let refused = CardText::of(&parts).text("orders", 0).unwrap_err();
    assert_eq!(refused.code, 2);
    assert!(
        refused
            .line
            .contains("neither a ticket key nor <repo>#<number>"),
        "{}",
        refused.line
    );
}

#[test]
fn a_review_that_waits_says_why_from_the_queue_and_the_notes_stand_under_it() {
    let mut parts = MockCardParts::new();
    parts.expect_my_prs().returning(|| {
        Ok(my_prs_of(
            vec![
                card("orders#186", "API-8120", "Not ready"),
                card("orders#187", "API-8120", "Not ready"),
                card("orders#188", "API-8120", "Not ready"),
            ],
            Vec::new(),
        ))
    });
    parts.expect_actions().returning(Vec::new);
    parts.expect_sessions().returning(|_, _| Ok(vec![]));
    parts.expect_queue().returning(|| {
        Ok(queue_of(
            vec![
                queue_row(
                    "orders#186",
                    QueueMark::Place,
                    "Queued · starts after api #90 · private",
                ),
                queue_row(
                    "orders#187",
                    QueueMark::Running,
                    "Reviewing now · step 2 of 5",
                ),
                queue_row("orders#1860", QueueMark::Place, "Queued · another PR"),
            ],
            vec!["Can't start yet: no Claude login".into()],
        ))
    });
    with_texts(
        &mut parts,
        &[("orders", "186"), ("orders", "187"), ("orders", "188")],
    );
    let text = CardText::of(&parts).text("API-8120", NOW).unwrap();
    assert!(
        text.contains(concat!(
            "review waits: Queued · starts after api #90 · private\n",
            "  Can't start yet: no Claude login\n"
        )),
        "{text}"
    );
    assert_eq!(text.matches("review waits").count(), 1, "{text}");
    assert!(!text.contains("another PR"), "{text}");
    assert!(!text.contains("step 2 of 5"), "{text}");
}

#[test]
fn a_queue_read_that_fails_says_not_read_and_the_rest_stays() {
    let mut parts = MockCardParts::new();
    parts.expect_my_prs().returning(|| {
        Ok(my_prs_of(
            vec![card("orders#186", "API-8120", "Not ready")],
            Vec::new(),
        ))
    });
    parts.expect_actions().returning(Vec::new);
    parts.expect_sessions().returning(|_, _| Ok(vec![]));
    parts
        .expect_queue()
        .returning(|| Err(usage("/api/queue answered 500: boom")));
    with_texts(&mut parts, &[("orders", "186")]);
    let text = CardText::of(&parts).text("orders#186", NOW).unwrap();
    assert!(
        text.contains("review waits: not read: /api/queue answered 500: boom"),
        "{text}"
    );
    assert!(text.contains("PR Watch: Not ready · idle"), "{text}");
    assert!(text.contains("lately: nothing today"), "{text}");
}

#[test]
fn a_card_with_no_pr_reads_no_queue() {
    let mut parts = MockCardParts::new();
    parts.expect_my_prs().returning(|| Ok(MyPrs::default()));
    parts.expect_actions().returning(Vec::new);
    parts.expect_sessions().returning(|_, _| Ok(vec![]));
    parts.expect_queue().never();
    parts
        .expect_ticket()
        .returning(|key| Ok(format!("{key} · Retry uploads\n")));
    CardText::of(&parts).text("API-8120", NOW).unwrap();
}
