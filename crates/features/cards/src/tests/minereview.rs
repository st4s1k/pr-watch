use std::collections::BTreeMap;

use prw_answers::cardrun::{ReviewedRun, RunStepInfo};
use prw_answers::cardsessions::PastSession;
use prw_answers::mineparts::AutoReviewLine;
use prw_answers::reviewnote::{BackgroundActivity, BackgroundNote};
use prw_types::{clock, PrNumber};
use serde_json::{json, Value};

use crate::cardthread::{CardThread, ThreadAnswer, ThreadAnswerPart};
use crate::items::{
    FixedFinding, HandedChange, HandedDone, ListedFinding, SettleKind, SettleLine, SettleState,
};
use crate::minereview::MineReview;
use crate::minestate::{Kind, MineState};
use crate::owncard::{OwnCard, OwnReview};
use crate::pageheader::PageHeader;
use crate::push_notes::CarriedReview;
use crate::review_notes::{CriteriaState, CriterionRow};
use crate::team::{FromReviewers, ReviewerThread, ThreadComment, ThreadLifecycle};

const NOW: &str = "2026-11-02T10:00:00Z";

fn row_with(pr: &OwnCard, header: &PageHeader) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    serde_json::to_value(MineReview::of(pr, header, clock::parse(NOW).unwrap())).unwrap()
}

fn row(pr: &OwnCard) -> Value {
    row_with(pr, &PageHeader::default())
}

fn card(edit_review: impl FnOnce(&mut OwnReview), edit_card: impl FnOnce(&mut OwnCard)) -> OwnCard {
    let mut review = OwnReview {
        head: Some("abc1234".into()),
        ..OwnReview::default()
    };
    edit_review(&mut review);
    let mut pr = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        current: true,
        head: "abcdef0123".into(),
        url: "https://github.example/12".into(),
        mine_state: Some(MineState {
            kind: Kind::Clean,
            ..MineState::default()
        }),
        review: Some(review),
        ..OwnCard::default()
    };
    edit_card(&mut pr);
    pr
}

fn finding(id: &str, edit: impl FnOnce(&mut ListedFinding)) -> ListedFinding {
    let mut found = ListedFinding {
        id: id.into(),
        severity: Some("major".into()),
        problem: Some(format!("Problem {id}. More words.")),
        file: Some("src/limits.rs".into()),
        line: Some(25),
        link: Some("https://github.example/12/files#L25".into()),
        ..ListedFinding::default()
    };
    edit(&mut found);
    found
}

fn fixed_row(id: &str, edit: impl FnOnce(&mut FixedFinding)) -> FixedFinding {
    let mut found = FixedFinding {
        id: id.into(),
        problem: Some(format!("Problem {id}. More words.")),
        file: Some("src/limits.rs".into()),
        line: Some(25),
        link: Some("https://github.example/12/files#L25".into()),
        ..FixedFinding::default()
    };
    edit(&mut found);
    found
}

fn criterion(ac: &str, verdict: &str) -> CriterionRow {
    CriterionRow {
        ac: ac.into(),
        says: format!("Says {ac}."),
        verdict: verdict.into(),
        ..CriterionRow::default()
    }
}

fn said(line: &Value) -> Vec<String> {
    let facts = line["facts"].as_array().unwrap();
    facts
        .iter()
        .map(|fact| {
            let pieces = fact["pieces"].as_array().unwrap();
            pieces
                .iter()
                .map(|piece| {
                    let text = piece["text"].as_str().unwrap();
                    if piece["b"] == true {
                        format!("*{text}*")
                    } else {
                        text.to_string()
                    }
                })
                .collect::<String>()
        })
        .collect()
}

#[test]
fn the_count_says_met_and_out_of_scope_else_summary() {
    let rows = vec![
        criterion("1", "met"),
        criterion("2", "met"),
        criterion("3", "out of scope"),
    ];
    let named = card(
        |r| {
            r.criteria = CriteriaState {
                has_acs: true,
                acs: rows,
                acs_from: Some("Acceptance criteria".into()),
                acs_numbered: Some(true),
                ..CriteriaState::default()
            };
        },
        |_| {},
    );
    assert_eq!(row(&named)["count"], "2 of 3 met · 1 out of scope");

    let done = vec![criterion("a", "met"), criterion("b", "met")];
    for from in ["Acceptance criteria", "Definition of done"] {
        let listed = card(
            |r| {
                r.criteria = CriteriaState {
                    has_acs: true,
                    acs: done.clone(),
                    acs_from: Some(from.into()),
                    acs_key: Some("ABC-7559".into()),
                    ..CriteriaState::default()
                };
            },
            |_| {},
        );
        assert_eq!(row(&listed)["count"], "2 of 2 met", "{from}");
    }
    let before = card(
        |r| {
            r.criteria = CriteriaState {
                has_acs: true,
                acs: done,
                ..CriteriaState::default()
            };
        },
        |_| {},
    );
    assert_eq!(row(&before)["count"], "2 of 2 met");

    let plain = card(|r| r.summary = "It retries.".into(), |_| {});
    assert_eq!(row(&plain)["count"], "Summary");
    assert_eq!(row(&plain)["summary"], "It retries.");
}

#[test]
fn criteria_list_in_scope_first_with_their_number_or_a_bullet() {
    let rows = vec![
        criterion("1", "met"),
        criterion("2", "out of scope"),
        criterion("3", "missed"),
        criterion("4", "partly"),
    ];
    let pr = card(
        |r| {
            r.criteria = CriteriaState {
                has_acs: true,
                acs: rows,
                acs_from: Some("Acceptance criteria".into()),
                acs_numbered: Some(true),
                ..CriteriaState::default()
            };
        },
        |_| {},
    );
    let criteria = &row(&pr)["criteria"];
    let order: Vec<&str> = criteria["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["n"].as_str().unwrap())
        .collect();
    assert_eq!(order, ["1", "3", "4", "2"], "out of scope last");

    let named = card(
        |r| {
            r.criteria = CriteriaState {
                has_acs: true,
                acs: vec![criterion("Metric", "partly")],
                acs_from: Some("Acceptance criteria".into()),
                acs_numbered: Some(false),
                ..CriteriaState::default()
            };
        },
        |_| {},
    );
    assert_eq!(row(&named)["criteria"]["rows"][0]["n"], "•");

    let before = card(
        |r| {
            r.criteria = CriteriaState {
                has_acs: true,
                acs: vec![criterion("5", "met")],
                ..CriteriaState::default()
            };
        },
        |_| {},
    );
    assert_eq!(
        row(&before)["criteria"]["rows"][0]["n"],
        "5",
        "a review from before names no source: numbered"
    );

    let none = card(|r| r.criteria.no_criteria = Some(true), |_| {});
    assert_eq!(row(&none)["criteria"], json!({"rows": []}));
}

#[test]
fn fixed_since_groups_by_file() {
    let fixed = vec![
        fixed_row("f1", |f| f.problem = Some("One.".into())),
        fixed_row("f2", |f| {
            f.problem = Some("Two.".into());
            f.line = Some(30);
            f.link = None;
        }),
        fixed_row("f3", |f| {
            f.problem = Some("Three.".into());
            f.file = None;
            f.line = None;
            f.link = None;
            f.area = Some("description".into());
        }),
    ];
    let pr = card(
        |r| {
            r.previous_head = Some("1111111aaaa".into());
            r.fixed = fixed;
        },
        |_| {},
    );
    let drawn = row(&pr);
    let list = &drawn["fixed"];
    assert_eq!(list["summary"], "Fixed since 1111111: 3");
    assert!(list.get("open").is_none());
    let files = list["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "src/limits.rs and the description");
    assert_eq!(
        files[0]["head"],
        json!({"dir": "src/", "name": "limits.rs"})
    );
    assert_eq!(files[0]["items"].as_array().unwrap().len(), 2);
    assert_eq!(
        files[0]["items"][1],
        json!({"line": "30", "problem": "Two."})
    );
    assert_eq!(files[1]["head"], json!({"text": "The PR description"}));

    let first = card(|r| r.fixed = vec![fixed_row("f1", |_| {})], |_| {});
    assert_eq!(
        row(&first)["fixed"],
        Value::Null,
        "no earlier head, nothing fixed since"
    );
}

fn mac(pr: &OwnCard, header: &PageHeader) -> Vec<String> {
    said(&row_with(pr, header)["facts"]["mac"])
}

#[test]
fn the_facts_say_findings_open_fixed_locally_since_and_carried() {
    let default = PageHeader::default();
    let findings = vec![
        finding("f1", |f| f.since = Some("new".into())),
        finding("f2", |f| f.mark = "fixed locally".into()),
        finding("f3", |f| f.mark = "done".into()),
    ];
    let pr = card(
        |r| {
            r.findings = findings;
            r.no_ticket = true;
            r.previous_head = Some("1111111aaaa".into());
            r.recheck = true;
            r.fixed = vec![fixed_row("f9", |_| {})];
            r.carried = Some(CarriedReview {
                from: Some("2222222bbbb".into()),
                base: Some("develop".into()),
                main: Some("3333333cccc".into()),
                local: false,
            });
        },
        |_| {},
    );
    let facts = mac(&pr, &default);
    assert_eq!(
        facts[0],
        "reviewed at abc1234: 3 findings, 1 open, 1 fixed locally · no ticket · recheck since 1111111: 1 fixed, 1 new · carried over from 2222222 after a rebase on develop 3333333"
    );

    let before = card(
        |r| {
            r.findings = vec![finding("f1", |_| {})];
            r.carried = Some(CarriedReview {
                local: true,
                ..CarriedReview::default()
            });
        },
        |c| {
            c.mine_state = Some(MineState {
                kind: Kind::Findings,
                ..MineState::default()
            });
        },
    );
    assert_eq!(
        mac(&before, &default)[0],
        "reviewed at abc1234 · reviewed before the push"
    );
    let clean = card(|_| {}, |_| {});
    assert_eq!(
        mac(&clean, &default)[0],
        "reviewed at abc1234: nothing found"
    );
    let open = card(
        |r| r.findings = vec![finding("f1", |_| {}), finding("f2", |_| {})],
        |c| {
            c.mine_state = Some(MineState {
                kind: Kind::Findings,
                ..MineState::default()
            });
        },
    );
    assert_eq!(
        mac(&open, &default)[0],
        "reviewed at abc1234",
        "every finding open under a findings card says nothing more"
    );
    let one = card(
        |r| r.findings = vec![finding("f1", |f| f.mark = "done".into())],
        |_| {},
    );
    assert_eq!(
        mac(&one, &default)[0],
        "reviewed at abc1234: 1 finding, 0 open"
    );
}

#[test]
fn a_push_since_the_review_says_review_now() {
    let stale = |kind: Kind, edit: Box<dyn FnOnce(&mut OwnCard)>| {
        let pr = card(
            |_| {},
            |c| {
                c.current = false;
                c.mine_state = Some(MineState {
                    kind,
                    ..MineState::default()
                });
                edit(c);
            },
        );
        mac(&pr, &PageHeader::default())
    };
    assert_eq!(
        stale(Kind::Unreviewed, Box::new(|_| {})),
        ["pushed since the review of abc1234: *Review now* reviews abcdef0"]
    );
    assert_eq!(
        stale(Kind::Clean, Box::new(|_| {})),
        ["pushed since the review of abc1234"]
    );
    assert_eq!(
        stale(
            Kind::Unreviewed,
            Box::new(|c| c.changed_since = Some("2 commits".into()))
        ),
        ["2 commits since the review of abc1234: *Review now* reviews it again"]
    );
    assert_eq!(
        stale(Kind::Unreviewed, Box::new(|c| c.edited = true)),
        ["title or description edited since the review of abc1234: *Review now* reviews it again"]
    );
}

fn pass(steps: Vec<RunStepInfo>) -> ReviewedRun {
    ReviewedRun {
        title: "4 steps done, 2 skipped".into(),
        started_at: "2026-11-02T09:00:00Z".into(),
        ended_at: "2026-11-02T09:06:00Z".into(),
        steps,
        ..ReviewedRun::default()
    }
}

fn steps(done: usize, skipped: usize, actions: i64) -> Vec<RunStepInfo> {
    let mut all: Vec<RunStepInfo> = (0..done)
        .map(|_| RunStepInfo {
            state: "done".into(),
            actions: Some(actions),
            ..RunStepInfo::default()
        })
        .collect();
    all.extend((0..skipped).map(|_| RunStepInfo {
        state: "skipped".into(),
        ..RunStepInfo::default()
    }));
    all
}

#[test]
fn a_finished_pass_with_steps_has_a_done_line() {
    let pr = card(
        |_| {},
        |c| {
            c.sessions.past = Some(PastSession {
                at: Some("2026-11-02T14:41:00Z".into()),
                ..PastSession::default()
            });
            c.run.reviewed = Some(pass(steps(6, 0, 10)));
        },
    );
    let drawn = row(&pr);
    let line = &drawn["facts"]["mac"];
    assert_eq!(line["mode"], "done");
    assert_eq!(said(line)[0], "at abc1234: nothing found");
}

#[test]
fn a_pass_with_no_step_has_a_plain_line_and_a_running_review_has_no_count() {
    let bare = row(&card(
        |_| {},
        |c| {
            c.sessions.past = Some(PastSession::default());
            c.run.reviewed = Some(pass(Vec::new()));
        },
    ));
    assert_eq!(bare["facts"]["mac"]["mode"], "line");
    assert_eq!(
        said(&bare["facts"]["mac"])[0],
        "reviewed at abc1234: nothing found"
    );

    let drawn = row(&card(
        |r| r.findings = vec![finding("f1", |_| {})],
        |c| {
            c.note.background = Some(BackgroundNote {
                phase: "reviewing".into(),
                activity: BackgroundActivity {
                    asking: true,
                    ..BackgroundActivity::default()
                },
                name: Some("orders-12".into()),
                attach: Some("ticket-workflow attach orders-12".into()),
                model: Some("Opus".into()),
                ..BackgroundNote::default()
            });
        },
    ));
    assert_eq!(drawn["running"], true);
    assert_eq!(drawn["count"], "", "no count and no body");
    assert_eq!(drawn["facts"]["mac"]["mode"], "line");
    let words = said(&drawn["facts"]["mac"]);
    assert_eq!(
        words[0],
        "may be waiting for your answer · reviewed at abc1234: 1 finding"
    );
    assert_eq!(words[1], "Opus");
    assert_eq!(words[2], "open the terminal to answer");
}

#[test]
fn the_facts_of_a_closed_session_say_when_it_ended_and_why_it_cannot_reopen() {
    let pr = card(
        |_| {},
        |c| {
            c.sessions.past = Some(PastSession {
                at: Some("2026-11-02T08:00:00Z".into()),
                head: Some("9999999aaaa".into()),
                ended: Some("ended at 08:20".into()),
                why: Some("its folder is gone".into()),
                ..PastSession::default()
            });
        },
    );
    let drawn = row(&pr);
    assert_eq!(
        said(&drawn["facts"]["mac"]),
        [
            "reviewed at abc1234: nothing found",
            "review of 9999999aaaa · 08:00",
            "ended at 08:20",
            "Nothing to reopen: its folder is gone"
        ]
    );
}

fn hint(pr: &OwnCard, header: &PageHeader) -> Option<Vec<String>> {
    let after_the_review = mac(pr, header).split_off(1);
    (!after_the_review.is_empty()).then_some(after_the_review)
}

#[test]
fn the_hint_says_what_the_next_push_starts() {
    let open = card(
        |r| r.findings = vec![finding("f1", |_| {})],
        |c| c.lines = 40,
    );
    let on = PageHeader::calm();
    assert_eq!(
        hint(&open, &on),
        Some(vec![
            "The next private review starts after a push.".to_string()
        ])
    );
    let off = PageHeader::default();
    assert_eq!(
        hint(&open, &off),
        Some(vec![
            "The next private review reads what is on GitHub.".to_string()
        ])
    );
    let switched_off = card(
        |r| r.findings = vec![finding("f1", |_| {})],
        |c| {
            c.lines = 40;
            c.auto_review = Some(AutoReviewLine {
                on: false,
                words: String::new(),
            });
        },
    );
    assert_eq!(
        hint(&switched_off, &on),
        Some(vec![
            "After a push, *Review now* starts the next private review.".to_string()
        ])
    );
    let own_switch_on = card(
        |r| r.findings = vec![finding("f1", |_| {})],
        |c| {
            c.lines = 40;
            c.auto_review = Some(AutoReviewLine {
                on: true,
                words: String::new(),
            });
        },
    );
    assert_eq!(
        hint(&own_switch_on, &off),
        Some(vec![
            "The next private review starts after a push.".to_string()
        ])
    );
    let mut big = on.clone();
    big.auto_review.max_lines = Some(30);
    assert_eq!(
        hint(&open, &big),
        Some(vec![
            "The next private review reads what is on GitHub.".to_string()
        ])
    );
    let mut spent = on.clone();
    spent.auto_review.max_per_day = Some(3);
    spent.auto_review.today = 3;
    assert_eq!(
        hint(&open, &spent),
        Some(vec![
            "The next private review reads what is on GitHub.".to_string()
        ])
    );

    let described = card(
        |r| {
            r.findings = vec![finding("f1", |f| f.area = Some("description".into()))];
        },
        |_| {},
    );
    assert_eq!(
        hint(&described, &on),
        Some(vec![
            "The next private review starts after an edit of the PR.".to_string()
        ])
    );
    let local = card(
        |r| {
            r.findings = vec![finding("f1", |f| f.mark = "fixed locally".into())];
        },
        |_| {},
    );
    assert_eq!(
        hint(&local, &on),
        Some(vec![
            "A push of what the review read locally needs no new review.".to_string()
        ])
    );
    let clean = card(
        |r| {
            r.findings = vec![finding("f1", |f| f.mark = "done".into())];
        },
        |_| {},
    );
    assert_eq!(hint(&clean, &on), None, "nothing open, nothing to start");
}

#[test]
fn the_review_row_carries_no_open_field() {
    let pr = card(|r| r.summary = "It retries.".into(), |_| {});
    assert!(row(&pr).get("open").is_none());
}

fn settled_card() -> OwnCard {
    let threads = vec![
        ReviewerThread {
            id: "PRRT_1".into(),
            label: Some("c1".into()),
            by: "lena".into(),
            url: "https://github.example/c1".into(),
            lifecycle: ThreadLifecycle {
                resolved: true,
                ..ThreadLifecycle::default()
            },
            comments: vec![ThreadComment {
                by: "lena".into(),
                at: "2026-11-02T09:30:00Z".into(),
                text: "Why not reuse it?".into(),
                ..ThreadComment::default()
            }],
            ..ReviewerThread::default()
        },
        ReviewerThread {
            id: "PRRT_2".into(),
            by: "kim".into(),
            url: "https://github.example/c2".into(),
            answered: true,
            comments: vec![ThreadComment {
                by: "kim".into(),
                at: "2026-11-02T09:31:00Z".into(),
                text: "Rename it.".into(),
                ..ThreadComment::default()
            }],
            ..ReviewerThread::default()
        },
        ReviewerThread {
            id: "PRRT_3".into(),
            by: "joe".into(),
            comments: vec![ThreadComment {
                by: "joe".into(),
                text: "Still open.".into(),
                ..ThreadComment::default()
            }],
            ..ReviewerThread::default()
        },
    ];
    let handed = vec![
        HandedChange {
            id: "h1".into(),
            closed: None,
            what: "Name the key.".into(),
            why: String::new(),
            by: "API-10".into(),
            finding: String::new(),
            at: "2026-11-02T09:00:00Z".into(),
            open: false,
            done: Some(HandedDone {
                did: "renamed it".into(),
                pushed: true,
            }),
        },
        HandedChange {
            id: "h2".into(),
            closed: Some("closed by you".into()),
            what: "Drop it.".into(),
            why: String::new(),
            by: "API-10".into(),
            finding: String::new(),
            at: "2026-11-02T09:00:00Z".into(),
            open: false,
            done: None,
        },
        HandedChange {
            id: "h3".into(),
            closed: None,
            what: "Still going.".into(),
            why: String::new(),
            by: "API-10".into(),
            finding: String::new(),
            at: "2026-11-02T09:00:00Z".into(),
            open: false,
            done: None,
        },
    ];
    card(
        |r| {
            r.findings = vec![
                finding("f1", |f| f.mark = "fixed".into()),
                finding("f2", |f| {
                    f.mark = "not relevant".into();
                    f.severity = Some("critical".into());
                }),
                finding("f3", |_| {}),
            ];
        },
        |c| {
            c.from_reviewers = FromReviewers {
                threads,
                ..FromReviewers::default()
            };
            c.handed = handed;
            c.settle = SettleState {
                findings: BTreeMap::from([(
                    "f1".to_string(),
                    SettleLine {
                        kind: SettleKind::Agreed,
                        text: "agreed: fixed it".into(),
                        review: String::new(),
                        session: String::new(),
                    },
                )]),
                top: String::new(),
            };
            c.thread = Some(CardThread {
                threads: BTreeMap::from([(
                    "f1".to_string(),
                    vec![
                        ThreadAnswer {
                            who: "review".into(),
                            at: Some("2026-11-02T09:40:00Z".into()),
                            parts: vec![ThreadAnswerPart::Text {
                                text: "Fixed.".into(),
                            }],
                        },
                        ThreadAnswer {
                            who: "API-12".into(),
                            at: Some("2026-11-02T09:41:00Z".into()),
                            parts: vec![ThreadAnswerPart::Text {
                                text: "Done.".into(),
                            }],
                        },
                    ],
                )]),
                ..CardThread::default()
            });
        },
    )
}

#[test]
fn settled_lists_each_kind_under_its_heading() {
    let drawn = row(&settled_card());
    let settled = &drawn["settled"];
    assert_eq!(settled["summary"], "Settled");
    assert_eq!(settled["count"], 6);
    assert!(settled.get("open").is_none());
    let sections = settled["sections"].as_array().unwrap();
    let heads: Vec<&str> = sections
        .iter()
        .map(|s| s["heading"].as_str().unwrap())
        .collect();
    assert_eq!(
        heads,
        ["Findings", "Comments", "Changes handed to the session"]
    );
    let ids = |section: &Value| -> Vec<String> {
        let rows = section["rows"].as_array().unwrap();
        rows.iter()
            .map(|r| r["id"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(ids(&sections[0]), ["f2", "f1"], "critical first");
    assert_eq!(ids(&sections[1]), ["c1", "PRRT_2"]);
    assert_eq!(ids(&sections[2]), ["h1", "h2"]);
    let first = &sections[0]["rows"][1];
    assert_eq!(
        (first["part"].as_str(), first["mark"].as_str()),
        (Some("settled f1"), Some("ok"))
    );
    assert!(first.get("open").is_none());

    let one = card(
        |r| r.findings = vec![finding("f1", |f| f.mark = "done".into())],
        |_| {},
    );
    assert_eq!(row(&one)["settled"]["sections"][0]["heading"], "Finding");

    let open_only = card(|r| r.findings = vec![finding("f3", |_| {})], |_| {});
    assert_eq!(
        row(&open_only)["settled"],
        Value::Null,
        "nothing settled, no fold"
    );
}

fn opens(id: &str) -> Value {
    let drawn = row(&settled_card());
    let rows = drawn["settled"]["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["rows"].as_array().unwrap().clone());
    let found = rows.into_iter().find(|r| r["id"] == id);
    found.unwrap()["opens"].clone()
}

#[test]
fn a_settled_finding_opens_to_what_it_found_and_how() {
    let opens = opens("f1");
    assert_eq!(opens["kind"], "settledfinding");
    assert_eq!(opens["problem"], "Problem f1. More words.");
    assert_eq!(opens["how"], "agreed: fixed it", "the settle line first");
    assert_eq!(opens["fixed"], true);
    assert_eq!(opens["place"]["text"], "src/limits.rs:25");
    assert_eq!(opens["replies"]["summary"], "2 replies");
    assert_eq!(opens["replies"]["part"], "replies f1");
    assert!(opens["replies"].get("open").is_none());
    assert_eq!(
        opens["replies"]["thread"]["newest"]
            .as_array()
            .unwrap()
            .len(),
        2,
        "every reply, not a cut of the newest"
    );
    assert_eq!(opens["mark"]["value"], "fixed");
    assert_eq!(
        opens["mark"]["label"], "Fixed",
        "a mark the box does not always list is listed once the finding holds it"
    );
    let choices = opens["mark"]["choices"].as_array().unwrap();
    let values: Vec<&str> = choices
        .iter()
        .map(|choice| choice["value"].as_str().unwrap())
        .collect();
    assert!(
        values.contains(&"fixed") && values.contains(&"left as is"),
        "{choices:?}"
    );

    let drawn = opens_of_second();
    assert_eq!(
        drawn["how"], "Marked not relevant",
        "no settle line, no reason"
    );
    assert_eq!(drawn["fixed"], false);
    assert_eq!(drawn["replies"], Value::Null, "no replies, no fold");

    let mut why = settled_card();
    why.review.as_mut().unwrap().findings[0].why = "it was already handled".into();
    why.settle = SettleState::default();
    let drawn = row(&why);
    assert_eq!(
        drawn["settled"]["sections"][0]["rows"][1]["opens"]["how"],
        "it was already handled"
    );
}

fn opens_of_second() -> Value {
    opens("f2")
}

#[test]
fn a_done_change_says_what_was_done_and_pushed() {
    let pushed = opens("h1");
    assert_eq!(pushed["kind"], "change");
    assert_eq!(pushed["done"], json!({"did": "renamed it", "pushed": true}));
    assert_eq!(pushed["said"], "Name the key.");
    let closed = opens("h2");
    assert_eq!(closed["done"], Value::Null, "a closed one was not done");
    let comment = opens("c1");
    assert_eq!(comment["kind"], "comment");
    assert_eq!(comment["first"]["who"], "lena");
}

#[test]
fn every_found_finding_is_a_review_row() {
    let old = |id: &str| {
        finding(id, |f| {
            f.severity = Some("critical".into());
            f.existing = Some(true);
        })
    };
    let rows = |findings: Vec<ListedFinding>| {
        let drawn = row(&card(|r| r.findings = findings, |_| {}));
        drawn["rows"].as_array().cloned().unwrap_or_default()
    };
    let two = rows(vec![old("f1"), old("f2")]);
    assert_eq!(two.len(), 2, "{two:#?}");
    for one in &two {
        assert_eq!(one["mark"], "crit");
        assert!(
            one["title"].as_str().unwrap().contains("limits.rs:25"),
            "{one:#}"
        );
        assert_eq!(one["owner"]["said"], "Already there");
    }
    let three = rows(vec![old("f1"), old("f2"), finding("f3", |_| {})]);
    assert_eq!(three.len(), 3);
    assert_eq!(three[2]["id"], "f3");
    assert_eq!(three[2]["owner"], json!({"kind": "plain"}));
}

#[test]
fn no_review_no_fold() {
    let mut pr = card(|_| {}, |_| {});
    pr.review = None;
    assert_eq!(row(&pr), Value::Null);
}

#[test]
fn review_count_prepends_findings_when_rows_are_present() {
    let old = |id: &str| {
        finding(id, |f| {
            f.severity = Some("critical".into());
            f.existing = Some(true);
        })
    };
    let acs = vec![
        criterion("1", "met"),
        criterion("2", "met"),
        criterion("3", "met"),
    ];
    let one_with_acs = card(
        |r| {
            r.criteria = CriteriaState {
                has_acs: true,
                acs: acs.clone(),
                ..CriteriaState::default()
            };
            r.findings = vec![old("f1")];
        },
        |_| {},
    );
    assert_eq!(row(&one_with_acs)["count"], "1 finding · 3 of 3 met");

    let two_with_acs = card(
        |r| {
            r.criteria = CriteriaState {
                has_acs: true,
                acs,
                ..CriteriaState::default()
            };
            r.findings = vec![old("f1"), old("f2")];
        },
        |_| {},
    );
    assert_eq!(row(&two_with_acs)["count"], "2 findings · 3 of 3 met");

    let one_no_acs = card(|r| r.findings = vec![old("f1")], |_| {});
    assert_eq!(row(&one_no_acs)["count"], "1 finding");
}
