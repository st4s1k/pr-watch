use std::collections::BTreeMap;

use prw_answers::cardsessions::LiveSession;
use prw_answers::reviewnote::BackgroundNote;
use prw_pr::pr::Pr;
use prw_types::{clock, PrNumber};
use serde_json::{json, Value};

use crate::cardthread::{
    CardThread, TellKind, TellState, TellTold, TellToldStatus, ThreadOwner, ThreadOwnerKind,
};
use crate::items::ListedFinding;
use crate::mergeline::{MergeLineKind, MergeLineState};
use crate::minesteps::MineSteps;
use crate::owncard::{OwnCard, OwnReview};
use crate::push_notes::{FixPushLine, FixPushState};
use crate::ready::{ReadyKind, ReadyLine, ReadyOwner, ReadyPoint, ReadyState};
use crate::team::{FromReviewers, ReviewerThread, ThreadLifecycle};
use crate::teammate::{BehindMain, CiState, CiSummary, FailingCheck, ReviewDecision};

const NOW: &str = "2026-11-02T10:00:00Z";
const REVIEWED: &str = "2026-11-02T09:22:00Z";

fn steps(pr: &OwnCard) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    json!(MineSteps::of_typed(pr, clock::parse(NOW).unwrap()))
}

fn finding(id: &str) -> ListedFinding {
    ListedFinding {
        id: id.into(),
        ..ListedFinding::default()
    }
}

fn reviewed(findings: Vec<ListedFinding>, edit: impl FnOnce(&mut OwnCard)) -> OwnCard {
    let mut pr = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        current: true,
        head: "abcdef0123".into(),
        review: Some(OwnReview {
            reviewed_at: Some(REVIEWED.into()),
            findings,
            ..OwnReview::default()
        }),
        ..OwnCard::default()
    };
    edit(&mut pr);
    pr
}

fn two_open() -> Vec<ListedFinding> {
    vec![finding("f1"), finding("f2")]
}

fn said(steps: &Value, name: &str) -> (String, String) {
    let step = steps
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["name"] == name)
        .unwrap_or_else(|| panic!("no step {name}: {steps:#}"));
    let (state, fact) = (step["state"].as_str(), step["fact"].as_str());
    (state.unwrap().to_string(), fact.unwrap().to_string())
}

fn step<'a>(steps: &'a Value, name: &str) -> &'a Value {
    steps
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["name"] == name)
        .unwrap()
}

fn pair(state: &str, fact: &str) -> (String, String) {
    (state.to_string(), fact.to_string())
}

#[test]
fn fix_says_idle_with_its_clock() {
    let pr = reviewed(two_open(), |pr| {
        pr.thread = Some(CardThread {
            owners: BTreeMap::from([(
                "f1".to_string(),
                ThreadOwner {
                    kind: ThreadOwnerKind::Idle,
                    who: "API-12".into(),
                    since: Some("2026-11-02T09:49:00Z".into()),
                    ..ThreadOwner::default()
                },
            )]),
            ..CardThread::default()
        });
    });
    let steps = steps(&pr);
    assert_eq!(said(&steps, "Fix"), pair("waits", "0 of 2 · idle 11 min"));
    assert_eq!(step(&steps, "Fix")["since"], "2026-11-02T09:49:00Z");
}

#[test]
fn a_fix_session_that_waits_for_a_build_is_at_work_and_says_whose_build() {
    let words = "Waits for the build of API-7-orders, 19 min";
    let pr = reviewed(two_open(), |pr| {
        pr.thread = Some(CardThread {
            owners: BTreeMap::from([(
                "f1".to_string(),
                ThreadOwner {
                    kind: ThreadOwnerKind::OnIt,
                    who: "API-12".into(),
                    since: Some("2026-11-02T09:41:00Z".into()),
                    ..ThreadOwner::default()
                },
            )]),
            ..CardThread::default()
        });
        pr.sessions.live = vec![LiveSession {
            fix: true,
            who: "API-12".into(),
            name: "Fixing".into(),
            busy: true,
            doing: words.into(),
            ..LiveSession::default()
        }];
    });
    let steps = steps(&pr);
    assert_eq!(said(&steps, "Fix"), pair("run", "0 of 2 · on it 19 min"));
    assert_eq!(step(&steps, "Fix")["doing"], words);
    assert_eq!(step(&steps, "Fix")["doingClock"], "");
}

#[test]
fn fix_counts_settled_teammate_comments() {
    let fix = |findings: Vec<ListedFinding>, resolved: [bool; 2]| {
        let threads = vec![
            ReviewerThread {
                id: "c1".into(),
                label: Some("a".into()),
                lifecycle: ThreadLifecycle {
                    resolved: resolved[0],
                    ..ThreadLifecycle::default()
                },
                ..ReviewerThread::default()
            },
            ReviewerThread {
                id: "c2".into(),
                label: Some("b".into()),
                lifecycle: ThreadLifecycle {
                    resolved: resolved[1],
                    ..ThreadLifecycle::default()
                },
                ..ReviewerThread::default()
            },
        ];
        let pr = reviewed(findings, |pr| {
            pr.from_reviewers = FromReviewers {
                threads,
                ..FromReviewers::default()
            };
        });
        said(&steps(&pr), "Fix")
    };
    let marked = vec![ListedFinding {
        id: "f1".into(),
        mark: "fixed".into(),
        ..ListedFinding::default()
    }];
    assert_eq!(
        fix(Vec::new(), [false, true]),
        pair("you", "1 of 2 · yours")
    );
    assert_eq!(fix(Vec::new(), [true, true]), pair("done", "2 settled"));
    assert_eq!(
        fix(marked.clone(), [false, true]),
        pair("you", "2 of 3 · yours")
    );
    assert_eq!(fix(marked, [true, true]), pair("done", "3 settled"));
    let none = reviewed(Vec::new(), |_| {});
    assert_eq!(said(&steps(&none), "Fix"), pair("done", "nothing to fix"));
}

#[test]
fn while_the_check_session_fixes_push_and_merge_wait_for_their_default() {
    let pr = reviewed(Vec::new(), |pr| {
        pr.state = Pr::CheckFailing;
        pr.ci = CiSummary {
            state: CiState::Red,
            failing: vec![FailingCheck {
                name: "test".into(),
                required: true,
                ..FailingCheck::default()
            }],
            ..CiSummary::default()
        };
        pr.sessions.live = vec![LiveSession {
            fix: true,
            ..LiveSession::default()
        }];
        pr.ready = Some(ReadyState {
            line: ReadyLine {
                items: vec![ReadyPoint {
                    kind: ReadyKind::Failing,
                    say: "test failed · you".into(),
                    owner: ReadyOwner::You,
                    ..ReadyPoint::default()
                }],
                ..ReadyLine::default()
            },
            ..ReadyState::default()
        });
    });
    let s = steps(&pr);
    assert_eq!(said(&s, "Fix"), pair("run", "fixing test"));
    assert_eq!(said(&s, "Push"), pair("wait", "after the fixes"));
    assert_eq!(said(&s, "Merge"), pair("wait", "after the push"));
}

#[test]
fn fix_runs_in_check_failing_at_a_head_nobody_reviewed() {
    let mut pr = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        current: true,
        head: "abcdef0123".into(),
        state: Pr::CheckFailing,
        ci: CiSummary {
            state: CiState::Red,
            failing: vec![FailingCheck {
                name: "test".into(),
                required: true,
                ..FailingCheck::default()
            }],
            ..CiSummary::default()
        },
        ..OwnCard::default()
    };
    pr.sessions.live = vec![LiveSession {
        fix: true,
        ..LiveSession::default()
    }];
    let s = steps(&pr);
    assert_eq!(said(&s, "Fix"), pair("run", "fixing test"));
    assert_eq!(said(&s, "Merge"), pair("wait", "after the push"));
}

#[test]
fn fix_does_not_run_in_check_failing_while_no_check_session_works() {
    let pr = reviewed(Vec::new(), |pr| {
        pr.state = Pr::CheckFailing;
        pr.ci = CiSummary {
            state: CiState::Red,
            failing: vec![FailingCheck {
                name: "test".into(),
                required: true,
                ..FailingCheck::default()
            }],
            ..CiSummary::default()
        };
    });
    assert_eq!(said(&steps(&pr), "Fix"), pair("wait", "no session at work"));
}

#[test]
fn a_running_review_leaves_the_steps_after_it_waiting() {
    let mut running = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        ..OwnCard::default()
    };
    running.note.background = Some(BackgroundNote {
        phase: "reviewing".into(),
        started_at: REVIEWED.into(),
        ..BackgroundNote::default()
    });
    let s = steps(&running);
    assert_eq!(said(&s, "Review"), pair("run", "since 09:22"));
    assert_eq!(said(&s, "Fix"), pair("wait", "after the review"));
    assert_eq!(said(&s, "Push"), pair("wait", "after the fixes"));
    let mut paused = running;
    paused.note.background.as_mut().unwrap().paused = Some("2026-11-02T09:30:00Z".into());
    assert_eq!(said(&steps(&paused), "Review"), pair("wait", "paused"));
    let new = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        review: Some(OwnReview::default()),
        ..OwnCard::default()
    };
    assert_eq!(said(&steps(&new), "Review"), pair("wait", "new push"));
    let none = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        ..OwnCard::default()
    };
    assert_eq!(said(&steps(&none), "Review"), pair("wait", "not yet"));
}

#[test]
fn fix_says_who_has_the_open_items() {
    let owners = |id: &str, owner: ThreadOwner| {
        reviewed(two_open(), |pr| {
            pr.thread = Some(CardThread {
                owners: BTreeMap::from([(id.to_string(), owner)]),
                ..CardThread::default()
            });
        })
    };
    let stuck = owners(
        "f1",
        ThreadOwner {
            kind: ThreadOwnerKind::Stuck,
            since: Some(REVIEWED.into()),
            who: "API-12".into(),
            ..ThreadOwner::default()
        },
    );
    assert_eq!(said(&steps(&stuck), "Fix"), pair("stuck", "0 of 2 · stuck"));

    let on_it = owners(
        "f1",
        ThreadOwner {
            kind: ThreadOwnerKind::OnIt,
            since: Some("2026-11-02T09:57:00Z".into()),
            ..ThreadOwner::default()
        },
    );
    let s = steps(&on_it);
    assert_eq!(said(&s, "Fix"), pair("run", "0 of 2 · on it 3 min"));
    let fix = step(&s, "Fix");
    assert_eq!(
        (&fix["lead"], &fix["clock"], &fix["since"]),
        (
            &json!("0 of 2 · on it "),
            &json!("3 min"),
            &json!("2026-11-02T09:57:00Z")
        )
    );

    let told = reviewed(two_open(), |pr| {
        pr.thread = Some(CardThread {
            tell: Some(TellState {
                state: TellKind::Telling,
                name: Some("API-12-orders".into()),
                session: Some("API-12-orders".into()),
                told: Some(TellTold {
                    status: TellToldStatus::Told,
                    at: REVIEWED.into(),
                    ..TellTold::default()
                }),
                ..TellState::default()
            }),
            ..CardThread::default()
        });
    });
    let s = steps(&told);
    assert_eq!(said(&s, "Fix"), pair("run", "0 of 2 · with API-12"));
    assert_eq!(step(&s, "Fix")["lead"], "0 of 2 · with ");

    let nobody = reviewed(two_open(), |_| {});
    assert_eq!(said(&steps(&nobody), "Fix"), pair("you", "0 of 2 · yours"));
    let stray = reviewed(two_open(), |pr| {
        pr.thread = Some(CardThread {
            tell: Some(TellState {
                state: TellKind::None,
                ..TellState::default()
            }),
            ..CardThread::default()
        });
    });
    assert_eq!(
        said(&steps(&stray), "Fix"),
        pair("you", "0 of 2 · yours"),
        "a stray startsAt puts no \"starts at\" in the Fix step"
    );
    let check = owners(
        "check:lint",
        ThreadOwner {
            kind: ThreadOwnerKind::Stuck,
            since: Some(REVIEWED.into()),
            ..ThreadOwner::default()
        },
    );
    assert_eq!(
        said(&steps(&check), "Fix"),
        pair("you", "0 of 2 · yours"),
        "a check's owner is not an item's"
    );
}

#[test]
fn push_says_staged_fixes_and_auto_push() {
    let staged = |edit: Box<dyn FnOnce(&mut OwnCard)>| {
        reviewed(
            vec![ListedFinding {
                id: "f1".into(),
                mark: "fixed locally".into(),
                ..ListedFinding::default()
            }],
            edit,
        )
    };
    assert_eq!(
        said(&steps(&staged(Box::new(|_| {}))), "Push"),
        pair("you", "yours to push")
    );
    let auto = staged(Box::new(|pr| {
        pr.own_flags.auto_fix = true;
        pr.fix_push.on = true;
    }));
    assert_eq!(said(&steps(&auto), "Push"), pair("run", "Auto-push"));
    let held = staged(Box::new(|pr| {
        pr.fix_push = FixPushState {
            line: Some(FixPushLine {
                needs: true,
                ..FixPushLine::default()
            }),
            ..FixPushState::default()
        };
    }));
    assert_eq!(said(&steps(&held), "Push"), pair("you", "held"));

    let pushed = reviewed(
        vec![ListedFinding {
            id: "f1".into(),
            mark: "done".into(),
            ..ListedFinding::default()
        }],
        |pr| {
            pr.fix_push = FixPushState {
                line: Some(FixPushLine {
                    sha: Some("abcdef0123".into()),
                    ids: vec!["f1".into(), "f2".into()],
                    ..FixPushLine::default()
                }),
                ..FixPushState::default()
            };
        },
    );
    let s = steps(&pushed);
    assert_eq!(said(&s, "Push"), pair("done", "pushed abcdef0"));
    assert_eq!(
        step(&s, "Push")["label"],
        "Push: done, pushed abcdef0 · fixed 2"
    );
    let other = reviewed(
        vec![ListedFinding {
            id: "f1".into(),
            mark: "done".into(),
            ..ListedFinding::default()
        }],
        |pr| {
            pr.fix_push = FixPushState {
                line: Some(FixPushLine {
                    sha: Some("9999999".into()),
                    ids: vec!["f1".into()],
                    ..FixPushLine::default()
                }),
                ..FixPushState::default()
            };
        },
    );
    assert_eq!(
        step(&steps(&other), "Push")["label"],
        "Push: done, pushed abcdef0",
        "another head's push"
    );
}

#[test]
fn an_open_conflict_with_nothing_staged_is_not_ready_and_does_not_light_push() {
    let open = |staged_flag: bool| {
        reviewed(
            vec![ListedFinding {
                id: "f1".into(),
                mark: "fixed locally".into(),
                ..ListedFinding::default()
            }],
            |pr| {
                pr.behind_main = Some(BehindMain {
                    conflicts: true,
                    ..BehindMain::default()
                });
                pr.own_flags.auto_fix = true;
                pr.own_flags.staged = staged_flag;
                pr.fix_push.on = true;
            },
        )
    };
    let waiting = open(false);
    assert_eq!(said(&steps(&waiting), "Push"), pair("wait", "Auto-push"));
    assert_eq!(
        crate::minestate::MineState::of(
            &waiting,
            &crate::pageheader::PageHeader::default(),
            clock::parse(NOW).unwrap()
        )
        .json()["word"],
        "Not ready · 1 left"
    );
    let staged = open(true);
    assert_eq!(said(&steps(&staged), "Push"), pair("run", "Auto-push"));
}

#[test]
fn merge_says_the_first_open_point_else_what_it_waits_for() {
    let ready = |kind: ReadyKind, say: &str, owner: &str| {
        reviewed(Vec::new(), |pr| {
            pr.ready = Some(ReadyState {
                line: ReadyLine {
                    items: vec![ReadyPoint {
                        kind,
                        say: say.into(),
                        owner: ReadyOwner::of(owner),
                        ..ReadyPoint::default()
                    }],
                    ..ReadyLine::default()
                },
                ..ReadyState::default()
            });
        })
    };
    let asks = ready(ReadyKind::Findings, "2 findings · API-12", "API-12");
    assert_eq!(said(&steps(&asks), "Merge"), pair("waits", "2 findings"));
    let base = ready(ReadyKind::Base, "waits for #109 to merge", "#109");
    assert_eq!(said(&steps(&base), "Merge"), pair("waits", "after #109"));
    let fixed = ready(ReadyKind::Fixed, "3 fixed · PAY-1", "PAY-1");
    assert_eq!(said(&steps(&fixed), "Merge").1, "3 fixed");
    let yours = ready(ReadyKind::Draft, "It is a draft", "you");
    assert_eq!(said(&steps(&yours), "Merge"), pair("you", "It is a draft"));

    let approval = steps(&reviewed(Vec::new(), |_| {}));
    assert_eq!(said(&approval, "Merge"), pair("waits", "an approval"));
    assert_eq!(step(&approval, "Merge")["life"], "waiting");

    let approved = |merge: Option<MergeLineState>| {
        reviewed(Vec::new(), |pr| {
            pr.review_decision = ReviewDecision::Approved;
            pr.merge = merge;
        })
    };
    let next = approved(Some(MergeLineState {
        kind: MergeLineKind::Ready,
        text: "merges when green".into(),
        ..MergeLineState::default()
    }));
    assert_eq!(said(&steps(&next), "Merge"), pair("run", "merges next"));
    let none = approved(None);
    assert_eq!(said(&steps(&none), "Merge"), pair("you", "yours to merge"));
    let link = "https://github.com/acme/orders/pull/12";
    let yours = approved(Some(MergeLineState {
        kind: MergeLineKind::MergeYou,
        text: "Merge on GitHub ↗".into(),
        url: Some(link.into()),
        yours: None,
    }));
    let yours = steps(&yours);
    assert_eq!(said(&yours, "Merge"), pair("you", "Merge on GitHub ↗"));
    assert_eq!(step(&yours, "Merge")["url"], link);
    let red = reviewed(Vec::new(), |pr| {
        pr.review_decision = ReviewDecision::Approved;
        pr.ci.state = CiState::Red;
    });
    assert_eq!(said(&steps(&red), "Merge"), pair("you", "the check"));
}

#[test]
fn a_fix_session_at_work_breathes_with_its_words() {
    let at_work = |busy: bool| {
        reviewed(two_open(), |pr| {
            pr.thread = Some(CardThread {
                owners: BTreeMap::from([(
                    "f1".to_string(),
                    ThreadOwner {
                        kind: ThreadOwnerKind::OnIt,
                        since: Some(REVIEWED.into()),
                        ..ThreadOwner::default()
                    },
                )]),
                ..CardThread::default()
            });
            pr.sessions.live = vec![LiveSession {
                fix: true,
                who: "API-12-api-221-fix".into(),
                name: "Fixing".into(),
                busy,
                now: "running tests".into(),
                said: "The retry cap holds on 504 now.".into(),
                now_since: Some("2026-11-02T09:58:00Z".into()),
                ..LiveSession::default()
            }];
        })
    };
    let s = steps(&at_work(true));
    let fix = step(&s, "Fix");
    assert_eq!(
        (
            &fix["life"],
            &fix["doing"],
            &fix["doingSince"],
            &fix["doingClock"],
            &fix["said"],
            &fix["session"],
        ),
        (
            &json!("active"),
            &json!("running tests"),
            &json!("2026-11-02T09:58:00Z"),
            &json!("2 min"),
            &json!("The retry cap holds on 504 now."),
            &json!("API-12-api-221-fix"),
        )
    );
    assert!(fix["label"]
        .as_str()
        .unwrap()
        .ends_with(", running tests · 2 min"));
    let idle = steps(&at_work(false));
    assert_eq!(
        (
            &step(&idle, "Fix")["life"],
            &step(&idle, "Fix")["doing"],
            &step(&idle, "Fix")["said"],
            &step(&idle, "Fix")["session"],
        ),
        (&json!(""), &json!(""), &json!(""), &json!(""))
    );
}

#[test]
fn fix_counts_only_findings_that_hold() {
    let old = vec![
        ListedFinding {
            id: "f1".into(),
            existing: Some(true),
            ..ListedFinding::default()
        },
        ListedFinding {
            id: "f2".into(),
            existing: Some(true),
            ..ListedFinding::default()
        },
    ];
    let steps = steps(&reviewed(old, |_| {}));
    assert_eq!(said(&steps, "Fix"), pair("done", "nothing to fix"));
}

#[test]
fn fix_names_pr_watch_while_auto_fix_moves() {
    let pr = reviewed(vec![finding("f1")], |pr| pr.own_flags.auto_fix = true);
    assert_eq!(
        said(&steps(&pr), "Fix"),
        pair("wait", "0 of 1 · PR Watch starts a session")
    );
}

#[test]
fn the_header_the_review_step_and_the_list_count_the_same_findings() {
    let pr = reviewed(
        vec![
            finding("f1"),
            ListedFinding {
                id: "f2".into(),
                existing: Some(true),
                ..ListedFinding::default()
            },
            ListedFinding {
                id: "f3".into(),
                mark: "not relevant".into(),
                ..ListedFinding::default()
            },
        ],
        |_| {},
    );
    let now = clock::parse(NOW).unwrap();
    assert_eq!(said(&steps(&pr), "Review"), pair("done", "09:22 · 2 found"));
    let header =
        crate::minestate::MineState::of(&pr, &crate::pageheader::PageHeader::default(), now).json();
    assert_eq!(header["word"], "2 findings · 1 already there");
    assert_eq!(crate::minefold::MineFold::review_rows(&pr, now).len(), 2);

    let mut stale = pr;
    stale.current = false;
    assert_eq!(said(&steps(&stale), "Review"), pair("wait", "new push"));
    let header =
        crate::minestate::MineState::of(&stale, &crate::pageheader::PageHeader::default(), now)
            .json();
    assert_eq!(header["word"], "Not reviewed yet");
    assert_eq!(crate::minefold::MineFold::review_rows(&stale, now).len(), 0);
}

#[test]
fn review_says_all_handled_when_every_finding_has_a_mark() {
    let pr = reviewed(
        vec![ListedFinding {
            id: "f1".into(),
            mark: "done".into(),
            ..ListedFinding::default()
        }],
        |_| {},
    );
    assert_eq!(
        said(&steps(&pr), "Review"),
        pair("done", "09:22 · all handled")
    );
}

fn fix_of(stored: &crate::stored::Stored) -> Value {
    let steps = steps(&stored.own_card());
    step(&steps, "Fix").clone()
}

fn with_change(state: &[prw_pr::item::ItemEvent], said: &str) -> crate::stored::Stored {
    let mut stored = crate::stored::Stored::new();
    stored
        .own_pr(&[prw_pr::pr::Pr::InReview], crate::stored::ready())
        .item("change", "rename-column", state, said);
    stored
}

#[test]
fn fix_is_not_done_while_a_handed_change_is_open() {
    let stored = with_change(&[], "");
    let fix = fix_of(&stored);
    assert_ne!(fix["state"], "done", "{fix}");
    assert!(fix["fact"].as_str().unwrap().starts_with("0 of 1"), "{fix}");
}

#[test]
fn fix_is_done_with_no_note_of_it_once_the_handed_change_is_done() {
    use prw_pr::item::ItemEvent::MarkDone;
    let stored = with_change(&[MarkDone], "renamed");
    let fix = fix_of(&stored);
    assert_eq!(fix["state"], "done", "{fix}");
    assert_eq!(fix["fact"], "nothing to fix", "{fix}");
}

#[test]
fn a_change_riding_an_open_finding_is_counted_once() {
    let mut stored = with_change(&[], "");
    stored
        .item("finding", "f1", &[], "")
        .ride("rename-column", "f1");
    let fix = fix_of(&stored);
    assert!(fix["fact"].as_str().unwrap().starts_with("0 of 1"), "{fix}");
}
