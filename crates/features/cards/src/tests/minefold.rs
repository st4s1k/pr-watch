use std::collections::BTreeMap;

use prw_answers::cardsessions::LiveSession;
use prw_answers::myprs::TicketClaim;
use prw_answers::reviewnote::BackgroundNote;
use prw_pr::pr::Pr;
use prw_types::{clock, PrNumber};
use serde_json::{json, Value};

use crate::card::ThreadSaid;
use crate::cardthread::{
    CardThread, TellKind, TellState, TellTold, TellToldStatus, ThreadOwner, ThreadOwnerKind,
};
use crate::items::{HandedChange, ListedFinding};
use crate::minefold::MineFold;
use crate::owncard::{OwnCan, OwnCard, OwnReview};
use crate::pageheader::PageHeader;
use crate::ready::{ReadyKind, ReadyLine, ReadyLineState, ReadyOwner, ReadyPoint, ReadyState};
use crate::team::{FromReviewers, ReviewerThread, ThreadComment};
use crate::teammate::{BehindMain, CiState, CiSummary, FailingCheck};

const NOW: &str = "2026-11-02T10:00:00Z";

fn fold(pr: &OwnCard) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    serde_json::to_value(MineFold::of(
        pr,
        &PageHeader::default(),
        clock::parse(NOW).unwrap(),
    ))
    .unwrap()
}

fn card(
    findings: Vec<ListedFinding>,
    items: Vec<ReadyPoint>,
    edit: impl FnOnce(&mut OwnCard),
) -> OwnCard {
    let mut pr = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        current: true,
        head: "abcdef0123".into(),
        review: Some(OwnReview {
            reviewed_at: Some("2026-11-02T09:22:00Z".into()),
            findings,
            ..OwnReview::default()
        }),
        ready: Some(ReadyState {
            missing: items.clone(),
            line: ReadyLine {
                state: ReadyLineState::Not,
                left: 1,
                checks: false,
                items,
                ..ReadyLine::default()
            },
            ..ReadyState::default()
        }),
        ..OwnCard::default()
    };
    edit(&mut pr);
    pr
}

fn point(number: u32, kind: ReadyKind, say: &str, owner: &str) -> ReadyPoint {
    ReadyPoint {
        point: number,
        kind,
        say: say.into(),
        owner: ReadyOwner::of(owner),
        ..ReadyPoint::default()
    }
}

fn ids(fold: &Value) -> Vec<&str> {
    let rows = fold["rows"].as_array().unwrap();
    rows.iter().map(|row| row["id"].as_str().unwrap()).collect()
}

fn finding(id: &str, severity: &str, edit: impl FnOnce(&mut ListedFinding)) -> ListedFinding {
    let mut found = ListedFinding {
        id: id.into(),
        severity: Some(severity.into()),
        problem: Some(format!("Problem {id}. More words.")),
        file: Some("src/limits.rs".into()),
        line: Some(25),
        ..ListedFinding::default()
    };
    edit(&mut found);
    found
}

fn told_session() -> TellState {
    TellState {
        state: TellKind::Telling,
        name: Some("API-12-orders".into()),
        session: Some("s1".into()),
        told: Some(TellTold {
            status: TellToldStatus::Told,
            at: "2026-11-02T09:55:00Z".into(),
            ..TellTold::default()
        }),
        ..TellState::default()
    }
}

#[test]
fn rows_follow_the_points_and_a_criterion_a_finding_names_is_that_findings_row() {
    let findings = vec![
        finding("f1", "major", |_| {}),
        finding("f2", "critical", |f| f.ac = Some("5".into())),
    ];
    let items = vec![
        point(1, ReadyKind::Findings, "2 findings · you", "you"),
        point(6, ReadyKind::Running, "test running", "GitHub"),
    ];
    let drawn = fold(&card(findings.clone(), items, |_| {}));
    assert_eq!(
        ids(&drawn),
        ["f2", "f1", "running-test running"],
        "critical first"
    );
    let running = &drawn["rows"][2];
    assert_eq!(running["mark"], "run");
    assert_eq!(running["owner"]["name"], "GitHub");

    let mut gap = point(3, ReadyKind::Gap, "AC 5 is not met · you", "you");
    gap.ac = Some("5".into());
    let q = point(
        5,
        ReadyKind::Questions,
        "A question waits · a teammate",
        "a teammate",
    );
    let drawn = fold(&card(findings, vec![gap, q], |_| {}));
    assert_eq!(
        ids(&drawn),
        ["f2", "questions-A question waits · a teammate"],
        "the finding that names the criterion is its row, and no other finding is listed"
    );
}

#[test]
fn a_finding_told_to_a_session_names_it_and_a_finding_nobody_has_is_yours() {
    let findings = vec![finding("f1", "major", |f| {
        f.title = Some("A short title".into());
    })];
    let items = vec![point(
        1,
        ReadyKind::Findings,
        "1 finding · API-12",
        "API-12",
    )];
    let told = fold(&card(findings.clone(), items.clone(), |pr| {
        pr.thread = Some(CardThread {
            tell: Some(told_session()),
            ..CardThread::default()
        });
    }));
    let owner = &told["rows"][0]["owner"];
    assert_eq!(
        (&owner["kind"], &owner["name"]),
        (&json!("told"), &json!("API-12"))
    );
    assert_eq!(told["rows"][0]["title"], "A short title");

    let alone = fold(&card(findings.clone(), items.clone(), |_| {}));
    let owner = &alone["rows"][0]["owner"];
    assert_eq!(
        (&owner["kind"], &owner["name"]),
        (&json!("you"), &json!("You"))
    );

    let elsewhere = fold(&card(findings, items, |pr| {
        pr.thread = Some(CardThread {
            owners: BTreeMap::from([(
                "f1".to_string(),
                ThreadOwner {
                    kind: ThreadOwnerKind::OnIt,
                    who: "API-7-orders".into(),
                    since: Some("2026-11-02T09:57:00Z".into()),
                    ..ThreadOwner::default()
                },
            )]),
            ..CardThread::default()
        });
    }));
    let owner = &elsewhere["rows"][0]["owner"];
    assert_eq!(
        (&owner["kind"], &owner["name"]),
        (&json!("session"), &json!("API-7"))
    );
}

#[test]
fn a_call_with_comments_open_has_its_own_row_beside_the_comments_row() {
    let threads = vec![ReviewerThread {
        id: "PRRT_1".into(),
        label: Some("c1".into()),
        by: "lena".into(),
        path: "src/a.rs".into(),
        line: 8,
        said: Some(ThreadSaid {
            state: "your call".into(),
            ..ThreadSaid::default()
        }),
        comments: vec![ThreadComment {
            by: "lena".into(),
            text: "Why not reuse it?".into(),
            ..ThreadComment::default()
        }],
        ..ReviewerThread::default()
    }];
    let call = point(
        7,
        ReadyKind::Calls,
        "Remote: protected branch update refused · you",
        "you",
    );
    let items = vec![
        point(2, ReadyKind::Comments, "1 comment · you", "you"),
        call,
    ];
    let drawn = fold(&card(Vec::new(), items, |pr| {
        pr.state = Pr::YourCall;
        pr.from_reviewers = FromReviewers {
            threads,
            ..FromReviewers::default()
        };
        pr.thread = Some(CardThread {
            tell: Some(TellState {
                state: TellKind::None,
                ..TellState::default()
            }),
            ..CardThread::default()
        });
    }));
    assert_eq!(ids(&drawn), ["comments-1 comment · you", "ended"]);
    let row = &drawn["rows"][1];
    assert_eq!(row["title"], "Remote: protected branch update refused");
    assert_eq!(
        (&row["kind"], &row["call"]),
        (&json!("ended"), &json!(true))
    );
    assert!(row.get("open").is_none());
    assert_eq!(row["owner"]["kind"], "call");
    assert_eq!(
        row["owner"]["start"], true,
        "nobody has it: Start a fix session"
    );
}

#[test]
fn a_new_call_is_a_new_part_so_what_you_kept_for_an_old_one_is_forgotten() {
    let call = point(7, ReadyKind::Calls, "Fix sessions ended · you", "you");
    let part = |thread_id: &str| {
        let drawn = fold(&card(Vec::new(), vec![call.clone()], |pr| {
            pr.state = Pr::YourCall;
            pr.from_reviewers = FromReviewers {
                threads: vec![ReviewerThread {
                    id: thread_id.into(),
                    label: Some("c1".into()),
                    by: "lena".into(),
                    comments: vec![ThreadComment {
                        text: "Why?".into(),
                        ..ThreadComment::default()
                    }],
                    ..ReviewerThread::default()
                }],
                ..FromReviewers::default()
            };
            pr.thread = Some(CardThread {
                tell: Some(TellState {
                    state: TellKind::None,
                    ..TellState::default()
                }),
                ..CardThread::default()
            });
        }));
        drawn["rows"][0]["part"].clone()
    };
    assert_eq!(part("PRRT_1"), json!("row ended PRRT_1"));
    assert_ne!(
        part("PRRT_1"),
        part("PRRT_2"),
        "the next call starts as it starts"
    );
}

#[test]
fn the_group_over_open_items_with_nobody_never_says_starts_at() {
    let findings = vec![finding("f1", "major", |_| {})];
    let items = vec![point(1, ReadyKind::Findings, "1 finding · you", "you")];
    let drawn = fold(&card(findings, items, |pr| {
        pr.thread = Some(CardThread {
            tell: Some(TellState {
                state: TellKind::None,
                ..TellState::default()
            }),
            ..CardThread::default()
        });
    }));
    let owner = drawn["rows"][0]["owner"].to_string();
    assert!(owner.contains("No session"), "{owner}");
    assert!(!owner.to_lowercase().contains("starts at"), "{owner}");
}

#[test]
fn a_rows_clock_is_in_its_owners_hover_only_when_it_differs_from_its_groups() {
    let findings = vec![
        finding("f1", "major", |_| {}),
        finding("f2", "major", |_| {}),
        finding("f3", "major", |_| {}),
    ];
    let owners = BTreeMap::from([
        (
            "f1".to_string(),
            ThreadOwner {
                kind: ThreadOwnerKind::OnIt,
                who: "API-12-orders".into(),
                since: Some("2026-11-02T09:57:00Z".into()),
                ..ThreadOwner::default()
            },
        ),
        (
            "f2".to_string(),
            ThreadOwner {
                kind: ThreadOwnerKind::OnIt,
                who: "API-12-orders".into(),
                since: Some("2026-11-02T09:51:00Z".into()),
                ..ThreadOwner::default()
            },
        ),
        (
            "f3".to_string(),
            ThreadOwner {
                kind: ThreadOwnerKind::Sent,
                who: "API-12-orders".into(),
                at: Some("2026-11-02T09:55:00Z".into()),
                ..ThreadOwner::default()
            },
        ),
    ]);
    let items = vec![point(
        1,
        ReadyKind::Findings,
        "3 findings · API-12",
        "API-12",
    )];
    let drawn = fold(&card(findings, items, |pr| {
        pr.thread = Some(CardThread {
            tell: Some(told_session()),
            owners,
            ..CardThread::default()
        });
    }));
    let hover = |at: usize| drawn["rows"][at]["owner"]["title"].clone();
    assert_eq!(hover(0), "on it 3 min · told 09:55", "the group's own");
    assert_eq!(hover(1), "on it 3 min · told 09:55 · on it 9 min");
    assert_eq!(hover(2), "on it 3 min · told 09:55 · told 09:55");
}

#[test]
fn the_green_line_names_the_clear_points_and_optional_checks_fold_apart() {
    let findings = vec![finding("f1", "major", |_| {})];
    let mut gap = point(3, ReadyKind::Gap, "AC 2 is not met · you", "you");
    gap.ac = Some("2".into());
    let drawn = fold(&card(findings, vec![gap], |pr| {
        pr.ci = CiSummary {
            state: CiState::Amber,
            passed: 9,
            failing: vec![FailingCheck {
                name: "lint".into(),
                required: false,
                ..FailingCheck::default()
            }],
            ..CiSummary::default()
        };
    }));
    let green = drawn["green"].as_str().unwrap();
    assert_eq!(green, "Comments, waits, questions, your call: clear");
    assert!(
        !green.contains("checks"),
        "optional checks fold apart: {green}"
    );
    assert_eq!(
        drawn["soft"]["summary"],
        "1 optional check failed · 9 passed"
    );
    assert_eq!(drawn["soft"]["rows"][0]["owner"]["kind"], "soft");
    assert_eq!(drawn["soft"]["rows"][0]["mark"], "check-soft");

    let items = vec![
        point(1, ReadyKind::Unreviewed, "Review", "you"),
        point(2, ReadyKind::Comments, "1 comment · you", "you"),
    ];
    let none = fold(&card(Vec::new(), items, |_| {}));
    assert_eq!(
        none["green"],
        "Criteria, waits, questions, checks, your call: clear"
    );
    assert_eq!(none["soft"], json!(null));
    let heads = fold(&card(Vec::new(), Vec::new(), |pr| {
        pr.ready = Some(ReadyState {
            missing: Vec::new(),
            heads_up: vec!["the doc lags".into()],
            line: ReadyLine {
                state: ReadyLineState::Not,
                left: 1,
                checks: false,
                items: vec![point(1, ReadyKind::Wait, "It waits · you", "you")],
                ..ReadyLine::default()
            },
            ..ReadyState::default()
        });
    }));
    assert_eq!(heads["heads"], json!(["the doc lags"]));
}

#[test]
fn a_ready_pr_has_no_rows() {
    let drawn = fold(&card(Vec::new(), Vec::new(), |pr| {
        pr.ready = Some(ReadyState {
            ready: true,
            missing: Vec::new(),
            line: ReadyLine {
                state: ReadyLineState::Ready,
                left: 0,
                checks: false,
                items: Vec::new(),
                ..ReadyLine::default()
            },
            ..ReadyState::default()
        });
    }));
    assert_eq!(drawn["line"]["state"], "ready");
    assert_eq!(drawn["rows"], json!([]));
    assert_eq!(drawn["green"], "");
    let unchecked = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        ..OwnCard::default()
    };
    assert_eq!(fold(&unchecked), json!(null), "no ready check, no fold");
}

#[test]
fn a_no_group_you_owner_says_capital_you() {
    let items = vec![point(7, ReadyKind::Push, "Fixes not pushed", "you")];
    let drawn = fold(&card(Vec::new(), items, |_| {}));
    let owner = &drawn["rows"][0]["owner"];
    assert_eq!(owner["kind"], "you", "{owner}");
    assert_eq!(owner["name"], "You", "{owner}");
    assert_eq!(owner["said"], "You", "{owner}");
}

#[test]
fn claimed_pr_names_session_and_hides_acts() {
    let claim = TicketClaim {
        key: "API-12".into(),
        name: "ORD-734-orders".into(),
        line: "Claimed by ORD-734-orders · idle since 01:22".into(),
        closed: "claimed by ORD-734-orders".into(),
        hover: "Claimed by ORD-734-orders. Claim hands it to PR Watch.".into(),
    };
    let findings = vec![finding("f1", "major", |_| {})];
    let items = vec![
        point(1, ReadyKind::Findings, "1 finding · you", "you"),
        point(6, ReadyKind::Failing, "test failed · you", "you"),
        point(6, ReadyKind::Conflict, "Conflicts with main · you", "you"),
        point(9, ReadyKind::Change, "1 change handed · you", "you"),
    ];
    let mut pr = card(findings, items, |pr| {
        pr.ci = CiSummary {
            state: CiState::Red,
            failing: vec![FailingCheck {
                name: "test".into(),
                required: true,
                can_rerun: true,
                ..FailingCheck::default()
            }],
            ..CiSummary::default()
        };
        pr.behind_main = Some(BehindMain {
            main: "3 commits".parse().ok(),
            behind: 3,
            conflicts: true,
            on_main: true,
            ..BehindMain::default()
        });
        pr.can = OwnCan {
            solve: true,
            rebase: false,
        };
        pr.handed = vec![HandedChange {
            id: "h1".into(),
            closed: None,
            what: "Rename it".into(),
            why: String::new(),
            by: "ORD-734-orders".into(),
            finding: String::new(),
            at: "2026-11-02T09:30:00Z".into(),
            open: true,
            done: None,
        }];
        pr.thread = Some(CardThread {
            tell: Some(told_session()),
            ..CardThread::default()
        });
        pr.ticket_claim = Some(claim);
    });
    let now = clock::parse(NOW).unwrap();
    let answer = PageHeader::calm();

    let drawn = fold(&pr);
    for row in drawn["rows"].as_array().unwrap() {
        assert_eq!(
            row["owner"],
            json!({"kind": "plain", "name": "ORD-734-orders", "said": "ORD-734-orders"})
        );
    }

    let opened = serde_json::to_value(MineFold::of(&pr, &answer, now)).unwrap();
    let rows = opened["rows"].as_array().unwrap();
    let by_kind = |kind: &str| {
        rows.iter()
            .find(|r| r["kind"] == kind)
            .unwrap_or_else(|| panic!("missing {kind}"))
    };
    assert_eq!(by_kind("finding")["opens"]["send"], false);
    assert_eq!(by_kind("check")["opens"]["rerun"]["state"], "");
    assert_eq!(by_kind("conflict")["opens"]["now"], Value::Null);
    assert_eq!(by_kind("conflict")["opens"]["solve"], Value::Null);
    assert_eq!(by_kind("change")["opens"]["markDone"], false);

    assert_eq!(
        crate::minebehind::BehindBody::all_behind(std::slice::from_ref(&pr), &answer),
        Vec::<String>::new()
    );

    let go = crate::minego::MineGo::of(&pr, &answer, now).unwrap();
    assert_eq!(go.words, "Review now");
    assert!(go.off);
    assert_eq!(
        go.tip,
        "Claimed by ORD-734-orders. Claim hands it to PR Watch."
    );

    pr.note.background = Some(BackgroundNote {
        phase: "reviewing".into(),
        ..BackgroundNote::default()
    });
    assert_eq!(crate::minego::MineGo::of(&pr, &answer, now), None);

    pr.ticket_claim = None;
    pr.note.background = None;
    let plain_go = crate::minego::MineGo::of(&pr, &answer, now).unwrap();
    assert!(!plain_go.off);
    assert_eq!(
        crate::minebehind::BehindBody::all_behind(std::slice::from_ref(&pr), &answer),
        Vec::<String>::new()
    );
    pr.can = OwnCan {
        solve: false,
        rebase: true,
    };
    assert_eq!(
        crate::minebehind::BehindBody::all_behind(&[pr], &answer),
        vec!["orders#12"]
    );
}

#[test]
fn claimed_behind_main_row_omits_rebase_act_from_title() {
    let claim = TicketClaim {
        key: "API-12".into(),
        name: "ORD-734-orders".into(),
        line: "Claimed by ORD-734-orders · idle since 01:22".into(),
        closed: "claimed by ORD-734-orders".into(),
        hover: "Claimed by ORD-734-orders. Claim hands it to PR Watch.".into(),
    };
    let mut item = point(6, ReadyKind::Behind, "Behind main · you", "you");
    item.act = Some("Rebase now".into());
    let mut pr = card(Vec::new(), vec![item], |pr| {
        pr.behind_main = Some(BehindMain {
            main: "3 commits".parse().ok(),
            behind: 3,
            conflicts: false,
            on_main: true,
            ..BehindMain::default()
        });
        pr.ticket_claim = Some(claim);
    });

    let drawn = fold(&pr);
    let behind_row = drawn["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["kind"] == "behind")
        .unwrap();
    assert_eq!(behind_row["title"], "Behind main");

    pr.ticket_claim = None;
    let plain = fold(&pr);
    let plain_row = plain["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["kind"] == "behind")
        .unwrap();
    assert_eq!(plain_row["title"], "Behind main: Rebase now");
}

#[test]
fn the_ready_fold_skips_a_finding_already_there() {
    let findings = vec![
        finding("f1", "major", |_| {}),
        finding("f2", "critical", |f| f.existing = Some(true)),
    ];
    let items = vec![point(1, ReadyKind::Findings, "1 finding · you", "you")];
    assert_eq!(ids(&fold(&card(findings, items, |_| {}))), ["f1"]);
}

#[test]
fn your_go_wait_row_starts_open_and_other_wait_starts_closed() {
    let items = vec![
        point(4, ReadyKind::Go, "Your go", "you"),
        point(4, ReadyKind::Wait, "Waits for Lena", "Lena"),
    ];
    let drawn = fold(&card(Vec::new(), items, |_| {}));
    let rows = drawn["rows"].as_array().unwrap();
    let go = rows.iter().find(|row| row["kind"] == "go").unwrap();
    let wait = rows.iter().find(|row| row["kind"] == "wait").unwrap();
    assert_eq!(go["call"], true);
    assert_eq!(wait["call"], false);
}

#[test]
fn clear_summary_excludes_review_when_only_existing_critical_finding_remains() {
    let findings = vec![finding("f1", "critical", |f| f.existing = Some(true))];
    let drawn = fold(&card(findings, Vec::new(), |_| {}));
    assert_eq!(
        drawn["green"],
        "Comments, criteria, waits, questions, checks, your call: clear"
    );
}

#[test]
fn a_change_handed_to_a_session_you_stopped_telling_is_with_no_session() {
    let owner = |stopped: bool, state: TellKind| {
        let mut tell = told_session();
        tell.state = state;
        tell.stopped = stopped;
        let items = vec![point(9, ReadyKind::Change, "1 change handed · you", "you")];
        let pr = card(Vec::new(), items, |pr| {
            pr.handed = vec![HandedChange {
                id: "h1".into(),
                closed: None,
                what: "Rename it".into(),
                why: String::new(),
                by: "a terminal".into(),
                finding: String::new(),
                at: "2026-11-02T09:30:00Z".into(),
                open: true,
                done: None,
            }];
            pr.sessions.live = vec![LiveSession {
                fix: true,
                who: "API-12-orders".into(),
                text: "fix".into(),
                ..LiveSession::default()
            }];
            pr.thread = Some(CardThread {
                tell: Some(tell),
                ..CardThread::default()
            });
        });
        fold(&pr)["rows"][0]["owner"]["name"].clone()
    };
    assert_eq!(owner(false, TellKind::Started), "API-12");
    assert_eq!(owner(true, TellKind::Stopped), "No session");
    assert_eq!(owner(true, TellKind::Off), "No session", "Auto-fix is off");
}
