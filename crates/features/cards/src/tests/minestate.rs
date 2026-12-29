use std::collections::BTreeMap;

use prw_answers::reviewnote::{
    BackgroundActivity, BackgroundFlags, BackgroundNote, BlockedByNote, QueuedNote,
    QueuedWaitFlags, UsageWaitNote,
};
use prw_pr::pr::Pr;
use prw_types::{clock, PrNumber};
use serde_json::{json, Value};

use super::MineState;
use crate::cardthread::{CardThread, ThreadOwner, ThreadOwnerKind};
use crate::items::ListedFinding;
use crate::merge_notes::WaitMarkState;
use crate::mergeline::{MergeLineKind, MergeLineState};
use crate::owncard::{OwnCard, OwnReview, OwnStopped};
use crate::pageheader::PageHeader;
use crate::push_notes::RebasePart;
use crate::ready::{ReadyKind, ReadyOwner, ReadyPoint, ReadyState};
use crate::team::{FromReviewers, ReviewerThread, ThreadLifecycle};
use crate::teammate::{BehindMain, FailingCheck};

const NOW: &str = "2026-11-02T10:00:00Z";
const REVIEWED: &str = "2026-11-02T09:22:00Z";

fn state(pr: &OwnCard) -> Value {
    state_in(pr, &PageHeader::default())
}

fn state_in(pr: &OwnCard, header: &PageHeader) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    MineState::of(pr, header, clock::parse(NOW).unwrap()).json()
}

fn card(edit: impl FnOnce(&mut OwnCard)) -> OwnCard {
    let mut pr = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        ..OwnCard::default()
    };
    edit(&mut pr);
    pr
}

fn reviewed(findings: Vec<ListedFinding>, edit: impl FnOnce(&mut OwnCard)) -> OwnCard {
    card(|pr| {
        pr.current = true;
        pr.review = Some(OwnReview {
            reviewed_at: Some(REVIEWED.into()),
            findings,
            ..OwnReview::default()
        });
        edit(pr);
    })
}

fn finding(id: &str) -> ListedFinding {
    ListedFinding {
        id: id.into(),
        ..ListedFinding::default()
    }
}

fn two_open() -> Vec<ListedFinding> {
    vec![
        ListedFinding {
            id: "f1".into(),
            severity: Some("critical".into()),
            ..ListedFinding::default()
        },
        finding("f2"),
        ListedFinding {
            id: "f3".into(),
            mark: "done".into(),
            ..ListedFinding::default()
        },
    ]
}

#[test]
fn a_running_review_is_blue_and_a_paused_one_amber() {
    let running = |edit: Box<dyn FnOnce(&mut OwnCard)>| {
        card(|pr| {
            pr.note.background = Some(BackgroundNote {
                phase: "reviewing".into(),
                started_at: "2026-11-02T09:41:00Z".into(),
                ..BackgroundNote::default()
            });
            edit(pr);
        })
    };
    let s = state(&running(Box::new(|_| {})));
    assert_eq!(
        (&s["kind"], &s["word"], &s["icon"], &s["colour"], &s["rank"]),
        (
            &json!("reviewing"),
            &json!("Reviewing"),
            &json!("spinner"),
            &json!("blue"),
            &json!(2)
        )
    );
    assert_eq!(s["when"], "#12 · since 09:41");
    assert_eq!(s["needs"], false);
    let asking = running(Box::new(|pr| {
        pr.note.background.as_mut().unwrap().activity.asking = true;
    }));
    assert_eq!(state(&asking)["needs"], true, "it asks you");
    let behind = state(&running(Box::new(|pr| {
        pr.behind_main = Some(BehindMain {
            branch: "main".into(),
            ..BehindMain::default()
        });
    })));
    assert_eq!(behind["needs"], true, "behind its base");

    let paused = |bg: BackgroundNote| {
        state(&card(|pr| {
            pr.note.background = Some(bg);
        }))
    };
    let s = paused(BackgroundNote {
        phase: "reviewing".into(),
        paused: Some("2026-11-02T09:50:00Z".into()),
        ..BackgroundNote::default()
    });
    assert_eq!(
        (&s["kind"], &s["word"], &s["icon"], &s["colour"], &s["rank"]),
        (
            &json!("reviewing"),
            &json!("Paused · goes on next"),
            &json!("pause"),
            &json!("amber"),
            &json!(2)
        )
    );
    assert_eq!(
        s["when"],
        "#12 · paused at 09:50 · goes on next, in its own session"
    );
    let s = paused(BackgroundNote {
        phase: "reviewing".into(),
        paused: Some("2026-11-02T09:50:00Z".into()),
        flags: BackgroundFlags {
            resume: true,
            ..BackgroundFlags::default()
        },
        activity: BackgroundActivity {
            asking: true,
            ..BackgroundActivity::default()
        },
        ..BackgroundNote::default()
    });
    assert_eq!(s["word"], "Paused · goes on first");
    assert_eq!(s["needs"], false, "a paused review needs nobody");
}

#[test]
fn a_queued_pr_is_grey_and_needs_you_only_when_behind() {
    let queued = |edit: Box<dyn FnOnce(&mut OwnCard)>| {
        card(|pr| {
            pr.note.queued = Some(QueuedNote {
                place: Some(2),
                ..QueuedNote::default()
            });
            edit(pr);
        })
    };
    let s = state(&queued(Box::new(|_| {})));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"], &s["rank"], &s["icon"]),
        (
            &json!("queued"),
            &json!("Queued"),
            &json!("grey"),
            &json!(3),
            &Value::Null
        )
    );
    assert_eq!(s["when"], "#12 · 2nd");
    assert_eq!(s["needs"], false);
    let behind = state(&queued(Box::new(|pr| {
        pr.behind_main = Some(BehindMain {
            branch: "main".into(),
            ..BehindMain::default()
        });
    })));
    assert_eq!(behind["needs"], true);
    let moved = state(&queued(Box::new(|pr| {
        pr.behind_main = Some(BehindMain {
            pr: Some(PrNumber::new(71)),
            branch: "feature/x".into(),
            ..BehindMain::default()
        });
    })));
    assert_eq!(moved["needs"], false, "a moved base is not urgent");
}

#[test]
fn a_queued_pr_says_where_it_waits() {
    let when = |queued: QueuedNote, header: PageHeader| {
        state_in(&card(|pr| pr.note.queued = Some(queued)), &header)["when"].clone()
    };
    let place = |n: i64| QueuedNote {
        place: Some(n),
        ..QueuedNote::default()
    };
    let mut busy = PageHeader::default();
    busy.background.runs.mine = vec!["orders#9".into()];
    assert_eq!(when(place(2), busy.clone()), "#12 · 2nd");
    assert_eq!(when(place(1), busy), "#12 · starts next");
    let mut two = PageHeader::default();
    two.background.at_once.mine = 2;
    two.background.runs.mine = vec!["orders#9".into(), "orders#8".into()];
    assert_eq!(when(place(3), two), "#12 · 3rd · 2 workers, both busy");
    let mut three = PageHeader::default();
    three.background.at_once.mine = 3;
    three.background.runs.mine = vec!["orders#9".into()];
    assert_eq!(
        when(place(2), three.clone()),
        "#12 · starts next",
        "two workers are free"
    );
    assert_eq!(when(place(11), three), "#12 · 11th · 3 workers, 1 busy");

    let mut hours = PageHeader::default();
    hours.auto_review.hours.from = "09:00".into();
    assert_eq!(
        when(
            QueuedNote {
                place: Some(2),
                why: "hours".into(),
                ..QueuedNote::default()
            },
            hours
        ),
        "#12 · starts at 09:00"
    );
    assert_eq!(
        when(
            QueuedNote {
                why: "hours".into(),
                ..QueuedNote::default()
            },
            PageHeader::default()
        ),
        "#12 · starts at the start of the hours"
    );
    assert_eq!(
        when(
            QueuedNote {
                place: Some(1),
                plan_until: Some("2026-11-02T11:30:00Z".into()),
                ..QueuedNote::default()
            },
            PageHeader::default()
        ),
        "#12 · waits: your plan's limit · goes on about 11:30"
    );
    assert_eq!(
        when(
            QueuedNote {
                usage_wait: Some(UsageWaitNote {
                    limit: Some("week budget".into()),
                    until: Some("2026-11-03T23:30:00Z".into()),
                    prompt: String::new(),
                }),
                ..QueuedNote::default()
            },
            PageHeader::default()
        ),
        "#12 · Waiting for gate · until tomorrow 23:30"
    );
    assert_eq!(
        when(
            QueuedNote {
                place: Some(1),
                blocked_by: Some(BlockedByNote {
                    session: "fix-x-1".into(),
                    state: "waits_for_answer".into(),
                    at: "2026-11-02T09:03:00Z".into(),
                }),
                ..QueuedNote::default()
            },
            PageHeader::default()
        ),
        "#12 · Review waits for fix-x-1 to close (waits for your answer, last heard 09:03)"
    );

    let pushing = |edit: Box<dyn FnOnce(&mut QueuedNote)>| {
        let mut queued = QueuedNote {
            wait: QueuedWaitFlags {
                pushes: Some(true),
                ..QueuedWaitFlags::default()
            },
            quiet_until: Some("2026-11-02T10:07:00Z".into()),
            ..QueuedNote::default()
        };
        edit(&mut queued);
        queued
    };
    assert_eq!(
        when(pushing(Box::new(|_| {})), PageHeader::default()),
        "#12 · waits until you stop pushing · starts 10:07"
    );
    let mut manual = PageHeader::calm();
    manual.watcher.manual = true;
    assert_eq!(
        when(pushing(Box::new(|_| {})), manual),
        "#12 · waits until you stop pushing · starts at a Check now from 10:07"
    );
    assert_eq!(
        when(
            pushing(Box::new(|q| {
                q.quiet_until = Some("2026-11-02T09:59:00Z".into());
            })),
            PageHeader::default()
        ),
        "#12 · starts next",
        "the wait is over"
    );
    let mut after = PageHeader::default();
    after.watcher.after_hours = Some(prw_answers::watcher::WatcherAfterHours::default());
    assert_eq!(
        when(pushing(Box::new(|_| {})), after),
        "#12 · starts at the start of the hours"
    );
    assert_eq!(
        when(
            pushing(Box::new(|q| {
                q.plan_until = Some("2026-11-02T11:30:00Z".into());
            })),
            PageHeader::default()
        ),
        "#12 · waits: your plan's limit · goes on about 11:30",
        "a limit holds every start"
    );

    let running = card(|pr| {
        pr.note.queued = Some(place(2));
        pr.note.background = Some(BackgroundNote {
            phase: "reviewing".into(),
            started_at: "2026-11-02T09:41:00Z".into(),
            ..BackgroundNote::default()
        });
    });
    assert_eq!(
        state(&running)["when"],
        "#12 · since 09:41",
        "a review that runs is not in line"
    );
    let held = state(&card(|pr| {
        pr.note.queued = Some(place(2));
        pr.wait.mark = Some(WaitMarkState {
            who: "Lena".into(),
            what: "an answer".into(),
            ..WaitMarkState::default()
        });
    }));
    assert_eq!(
        (&held["word"], &held["when"]),
        (&json!("Waits for Lena"), &json!("#12 · 2nd")),
        "under a wait mark too"
    );
}

#[test]
fn a_push_or_comments_need_you_only_when_their_point_is_yours() {
    let missing = |owner: &str, kind: ReadyKind| ReadyState {
        missing: vec![ReadyPoint {
            point: 1,
            kind,
            owner: ReadyOwner::of(owner),
            ..ReadyPoint::default()
        }],
        ..ReadyState::default()
    };
    let local = vec![ListedFinding {
        id: "f1".into(),
        mark: "fixed locally".into(),
        ..ListedFinding::default()
    }];
    let s = state(&reviewed(local, |pr| {
        pr.ready = Some(missing("you", ReadyKind::Local));
    }));
    assert_eq!(s["needs"], json!(true), "a push you must press");
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.ready = Some(missing("API-12", ReadyKind::Comments));
        pr.from_reviewers = FromReviewers {
            threads: vec![ReviewerThread {
                id: "t1".into(),
                ..ReviewerThread::default()
            }],
            ..FromReviewers::default()
        };
    }));
    assert_eq!(s["needs"], json!(false), "a session answers the comments");
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.ready = Some(missing("API-12", ReadyKind::Findings));
        pr.from_reviewers = FromReviewers {
            changes_requested: vec!["lena".into()],
            ..FromReviewers::default()
        };
    }));
    assert_eq!(
        s["needs"],
        json!(true),
        "a teammate's change request is yours"
    );
}

#[test]
fn a_session_answering_comments_keeps_an_earlier_need() {
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.behind_main = Some(BehindMain {
            conflicts: true,
            ..BehindMain::default()
        });
        pr.ready = Some(ReadyState {
            missing: vec![ReadyPoint {
                point: 2,
                kind: ReadyKind::Comments,
                owner: ReadyOwner::of("API-12"),
                ..ReadyPoint::default()
            }],
            ..ReadyState::default()
        });
        pr.from_reviewers = FromReviewers {
            threads: vec![ReviewerThread {
                id: "t1".into(),
                ..ReviewerThread::default()
            }],
            ..FromReviewers::default()
        };
    }));
    assert_eq!(s["needs"], json!(true), "the conflict is still yours");
}

#[test]
fn an_approved_green_pr_with_merge_off_needs_you() {
    let line = |kind: MergeLineKind| {
        reviewed(Vec::new(), |pr| {
            pr.merge = Some(MergeLineState {
                kind,
                text: "x".into(),
                ..MergeLineState::default()
            });
        })
    };
    let s = state(&line(MergeLineKind::MergeYou));
    assert_eq!(
        (&s["needs"], &s["rank"], &s["kind"]),
        (&json!(true), &json!(0), &json!("clean"))
    );
    let s = state(&line(MergeLineKind::Ready));
    assert_eq!(s["needs"], json!(false), "Merge on: it merges by itself");
}

#[test]
fn open_findings_are_amber_and_count_the_critical() {
    let s = state(&reviewed(two_open(), |pr| {
        pr.ready = Some(ReadyState {
            missing: vec![ReadyPoint {
                point: 1,
                kind: ReadyKind::Findings,
                owner: ReadyOwner::You,
                ..ReadyPoint::default()
            }],
            ..ReadyState::default()
        });
    }));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("findings"),
            &json!("2 findings · 1 critical"),
            &json!("amber"),
            &json!(0),
            &json!(true)
        )
    );
    assert_eq!(s["when"], "#12 · 09:22");
    let one = state(&reviewed(vec![finding("f1")], |_| {}));
    assert_eq!(one["word"], "1 finding");
    let debated = state(&reviewed(two_open(), |pr| {
        pr.settle.top = "1 agreed · 1 your call".into();
    }));
    assert_eq!(debated["word"], "1 agreed · 1 your call");
    let local_finding = || {
        vec![ListedFinding {
            id: "f1".into(),
            mark: "fixed locally".into(),
            ..ListedFinding::default()
        }]
    };
    let unstaged = state(&reviewed(local_finding(), |_| {}));
    assert_eq!(unstaged["word"], "Not ready · 1 left");
    let local = state(&reviewed(local_finding(), |pr| pr.own_flags.staged = true));
    assert_eq!(
        (&local["kind"], &local["word"]),
        (&json!("findings"), &json!("all agreed · ready to push"))
    );
    let mut old = reviewed(two_open(), |_| {});
    old.current = false;
    assert_eq!(
        state(&old)["kind"],
        "unreviewed",
        "findings of an older head"
    );
}

#[test]
fn a_pr_behind_its_base_is_red_and_a_moved_base_grey() {
    let s = state(&card(|pr| {
        pr.behind_main = Some(BehindMain {
            conflicts: true,
            ..BehindMain::default()
        });
    }));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("behind"),
            &json!("Conflicts"),
            &json!("red"),
            &json!(1),
            &json!(true)
        )
    );
    assert_eq!(s["when"], "#12");
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.behind_main = Some(BehindMain::default());
    }));
    assert_eq!(
        (&s["word"], &s["title"], &s["when"]),
        (&json!("Behind main"), &json!(""), &json!("#12 · 09:22"))
    );
    let long = "feature/a-very-long-branch-name-here";
    let s = state(&card(|pr| {
        pr.behind_main = Some(BehindMain {
            branch: long.into(),
            ..BehindMain::default()
        });
    }));
    assert_eq!(
        s["word"], "Behind feature/a-very-long-bra…",
        "cut at 24 characters"
    );
    assert_eq!(s["title"], format!("Behind {long}"));
    let exact = "feature/just-24-chars-ab";
    let s = state(&card(|pr| {
        pr.behind_main = Some(BehindMain {
            branch: exact.into(),
            ..BehindMain::default()
        });
    }));
    assert_eq!(s["word"], format!("Behind {exact}"));

    let moved = BehindMain {
        pr: Some(PrNumber::new(71)),
        branch: "feature/x".into(),
        ..BehindMain::default()
    };
    let s = state(&card(|pr| pr.behind_main = Some(moved.clone())));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("basemoved"),
            &json!("Base moved"),
            &json!("grey"),
            &json!(3),
            &json!(false)
        )
    );
    let skipped = state(&card(|pr| {
        pr.behind_main = Some(moved);
        pr.rebase = Some(RebasePart {
            state: "skipped".into(),
            ..RebasePart::default()
        });
    }));
    assert_eq!(
        skipped["word"], "Behind feature/x",
        "a skipped rebase is yours"
    );
    let clash = state(&card(|pr| {
        pr.behind_main = Some(BehindMain {
            pr: Some(PrNumber::new(71)),
            branch: "feature/x".into(),
            conflicts: true,
            ..BehindMain::default()
        });
    }));
    assert_eq!(clash["word"], "Conflicts");
}

#[test]
fn a_head_not_reviewed_says_so_or_starts_by_itself() {
    let s = state(&card(|_| {}));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("unreviewed"),
            &json!("Not reviewed yet"),
            &json!("grey"),
            &json!(4),
            &json!(false)
        )
    );
    assert_eq!(s["when"], "#12");
    let s = state(&card(|pr| pr.starts_by_itself = true));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"], &s["rank"], &s["when"]),
        (
            &json!("queued"),
            &json!("Review starts soon"),
            &json!("grey"),
            &json!(3),
            &json!("#12")
        )
    );
}

#[test]
fn a_clean_review_says_all_handled_or_nothing_found() {
    let s = state(&reviewed(Vec::new(), |_| {}));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("clean"),
            &json!("Nothing found"),
            &json!("green"),
            &json!(5),
            &json!(false)
        )
    );
    assert_eq!(s["when"], "#12 · 09:22");
    let settled = state(&reviewed(
        vec![ListedFinding {
            id: "f1".into(),
            mark: "done".into(),
            ..ListedFinding::default()
        }],
        |_| {},
    ));
    assert_eq!(
        (&settled["kind"], &settled["word"]),
        (&json!("clean"), &json!("All handled"))
    );
}

#[test]
fn a_clean_card_with_a_gap_says_not_ready() {
    let gap = |missing: Vec<ReadyPoint>| {
        state(&reviewed(Vec::new(), |pr| {
            pr.ready = Some(ReadyState {
                missing,
                ..ReadyState::default()
            });
        }))
    };
    let pt = |point: u32, owner: &str| ReadyPoint {
        point,
        owner: ReadyOwner::of(owner),
        ..ReadyPoint::default()
    };
    for point in 1..=3 {
        let s = gap(vec![pt(point, "you")]);
        assert_eq!(
            (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
            (
                &json!("Not ready"),
                &json!("amber"),
                &json!(0),
                &json!(true)
            ),
            "point {point}"
        );
        assert_eq!(s["kind"], "clean");
    }
    for point in [4, 5, 6, 7] {
        let s = gap(vec![pt(point, "you")]);
        assert_eq!(
            (&s["word"], &s["colour"]),
            (&json!("Nothing found"), &json!("green")),
            "point {point}"
        );
    }
    let theirs = gap(vec![pt(2, "API-12")]);
    assert_eq!(
        (&theirs["word"], &theirs["needs"]),
        (&json!("Not ready"), &json!(false)),
        "a session owns the gap"
    );
    let both = gap(vec![pt(2, "API-12"), pt(6, "you")]);
    assert_eq!(both["needs"], true, "another point is yours");
    let open = state(&reviewed(two_open(), |pr| {
        pr.ready = Some(ReadyState {
            missing: vec![pt(1, "you")],
            ..ReadyState::default()
        });
    }));
    assert_eq!(open["word"], "2 findings · 1 critical", "only a clean card");
}

#[test]
fn a_change_request_and_open_comments_turn_it_amber() {
    let threads = vec![
        ReviewerThread {
            id: "t1".into(),
            ..ReviewerThread::default()
        },
        ReviewerThread {
            id: "t2".into(),
            lifecycle: ThreadLifecycle {
                resolved: true,
                ..ThreadLifecycle::default()
            },
            ..ReviewerThread::default()
        },
        ReviewerThread {
            id: "t3".into(),
            mark: "done".into(),
            ..ReviewerThread::default()
        },
        ReviewerThread {
            id: "t4".into(),
            answered: true,
            ..ReviewerThread::default()
        },
        ReviewerThread {
            id: "t5".into(),
            lifecycle: ThreadLifecycle {
                noted: true,
                ..ThreadLifecycle::default()
            },
            ..ReviewerThread::default()
        },
    ];
    let asked = FromReviewers {
        changes_requested: vec!["lena".into(), "omar".into()],
        threads: threads.clone(),
        ..FromReviewers::default()
    };
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.from_reviewers = asked.clone();
    }));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("findings"),
            &json!("Changes requested by lena, omar"),
            &json!("amber"),
            &json!(0),
            &json!(true)
        )
    );
    let said = FromReviewers {
        threads,
        ..FromReviewers::default()
    };
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.from_reviewers = said.clone();
    }));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"]),
        (&json!("findings"), &json!("1 finding"), &json!("amber")),
        "only the open comment counts"
    );
    let s = state(&reviewed(two_open(), |pr| {
        pr.from_reviewers = said.clone();
    }));
    assert_eq!(
        s["word"], "3 findings · 1 critical",
        "with the review's own"
    );
    let s = state(&reviewed(two_open(), |pr| {
        pr.from_reviewers = said;
        pr.settle.top = "1 agreed · 1 your call".into();
    }));
    assert_eq!(
        s["word"], "1 agreed · 1 your call · 1 from reviewers",
        "a debate's word stays"
    );
    let queued = state(&card(|pr| {
        pr.note.queued = Some(QueuedNote {
            place: Some(1),
            ..QueuedNote::default()
        });
        pr.from_reviewers = asked.clone();
    }));
    assert_eq!(
        (&queued["kind"], &queued["word"], &queued["colour"]),
        (&json!("queued"), &json!("Queued"), &json!("grey")),
        "a queued card keeps its own"
    );
    let running = state(&card(|pr| {
        pr.note.background = Some(BackgroundNote {
            phase: "reviewing".into(),
            ..BackgroundNote::default()
        });
        pr.from_reviewers = asked;
    }));
    assert_eq!(
        (&running["kind"], &running["word"], &running["colour"]),
        (&json!("reviewing"), &json!("Reviewing"), &json!("blue")),
        "a running review keeps its own"
    );
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.from_reviewers = FromReviewers {
            threads: vec![ReviewerThread {
                id: "t2".into(),
                lifecycle: ThreadLifecycle {
                    resolved: true,
                    ..ThreadLifecycle::default()
                },
                ..ReviewerThread::default()
            }],
            ..FromReviewers::default()
        };
    }));
    assert_eq!(s["word"], "Nothing found");
}

#[test]
fn a_failing_required_check_turns_it_red() {
    let failing = vec![
        FailingCheck {
            name: "lint".into(),
            required: false,
            ..FailingCheck::default()
        },
        FailingCheck {
            name: "test".into(),
            required: true,
            ..FailingCheck::default()
        },
    ];
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.ci.failing = failing.clone();
    }));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("Check failed - test"),
            &json!("red"),
            &json!(1),
            &json!(true)
        )
    );
    let s = state(&reviewed(two_open(), |pr| {
        pr.ci.failing = failing.clone();
        pr.ready = Some(ReadyState {
            missing: vec![ReadyPoint {
                point: 1,
                kind: ReadyKind::Findings,
                owner: ReadyOwner::You,
                ..ReadyPoint::default()
            }],
            ..ReadyState::default()
        });
    }));
    assert_eq!(
        (&s["colour"], &s["rank"]),
        (&json!("red"), &json!(0)),
        "a card that needs you keeps its place"
    );
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.ci.failing = vec![FailingCheck {
            name: "lint".into(),
            required: false,
            ..FailingCheck::default()
        }];
    }));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("Nothing found"),
            &json!("green"),
            &json!(5),
            &json!(false)
        ),
        "an optional check changes nothing"
    );
    let running = state(&card(|pr| {
        pr.note.background = Some(BackgroundNote {
            phase: "reviewing".into(),
            ..BackgroundNote::default()
        });
        pr.ci.failing = failing;
    }));
    assert_eq!(
        (&running["colour"], &running["needs"], &running["word"]),
        (&json!("red"), &json!(true), &json!("Reviewing")),
        "a running review keeps its word"
    );
}

#[test]
fn a_clean_pr_with_failing_required_checks_names_them() {
    let handled = vec![ListedFinding {
        id: "f1".into(),
        mark: "done".into(),
        ..ListedFinding::default()
    }];
    let s = state(&reviewed(handled, |pr| {
        pr.ci.failing = vec![
            FailingCheck {
                name: "lint".into(),
                required: false,
                ..FailingCheck::default()
            },
            FailingCheck {
                name: "build".into(),
                required: true,
                ..FailingCheck::default()
            },
        ];
    }));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("Check failed - build"),
            &json!("red"),
            &json!(1),
            &json!(true)
        ),
        "all handled with one named required check"
    );

    let s = state(&reviewed(Vec::new(), |pr| {
        pr.ci.failing = vec![FailingCheck {
            name: String::new(),
            required: true,
            ..FailingCheck::default()
        }];
    }));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("1 check failed"),
            &json!("red"),
            &json!(1),
            &json!(true)
        ),
        "one unnamed required check"
    );

    let s = state(&reviewed(Vec::new(), |pr| {
        pr.ci.failing = vec![
            FailingCheck {
                name: "lint".into(),
                required: false,
                ..FailingCheck::default()
            },
            FailingCheck {
                name: "build".into(),
                required: true,
                ..FailingCheck::default()
            },
            FailingCheck {
                name: "test".into(),
                required: true,
                ..FailingCheck::default()
            },
        ];
    }));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("2 checks failed"),
            &json!("red"),
            &json!(1),
            &json!(true)
        ),
        "multiple required checks ignore optional ones"
    );
}

#[test]
fn a_stuck_item_turns_it_red_with_its_minutes() {
    let owners = BTreeMap::from([
        (
            "f1".to_string(),
            ThreadOwner {
                kind: ThreadOwnerKind::Stuck,
                who: "API-12".into(),
                since: Some("2026-11-02T09:38:00Z".into()),
                ..ThreadOwner::default()
            },
        ),
        (
            "f2".to_string(),
            ThreadOwner {
                kind: ThreadOwnerKind::Stuck,
                who: "API-12".into(),
                since: Some("2026-11-02T09:55:00Z".into()),
                ..ThreadOwner::default()
            },
        ),
        (
            "f3".to_string(),
            ThreadOwner {
                kind: ThreadOwnerKind::OnIt,
                since: Some("2026-11-02T08:00:00Z".into()),
                ..ThreadOwner::default()
            },
        ),
    ]);
    let s = state(&reviewed(two_open(), |pr| {
        pr.thread = Some(CardThread {
            owners: owners.clone(),
            ..CardThread::default()
        });
    }));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("2 findings · stuck 22 min"),
            &json!("red"),
            &json!(0),
            &json!(true)
        )
    );
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.thread = Some(CardThread {
            owners: owners.clone(),
            ..CardThread::default()
        });
    }));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("Stuck 22 min"),
            &json!("red"),
            &json!(1),
            &json!(true)
        )
    );
    let s = state(&card(|pr| {
        pr.thread = Some(CardThread {
            owners,
            ..CardThread::default()
        });
    }));
    assert_eq!(
        (&s["word"], &s["colour"]),
        (&json!("Not reviewed yet"), &json!("red")),
        "another state keeps its word"
    );
    let one_owner = |id: &str, kind: ThreadOwnerKind, since: &str| {
        state(&reviewed(Vec::new(), |pr| {
            pr.thread = Some(CardThread {
                owners: BTreeMap::from([(
                    id.to_string(),
                    ThreadOwner {
                        kind,
                        since: Some(since.into()),
                        ..ThreadOwner::default()
                    },
                )]),
                ..CardThread::default()
            });
        }))
    };
    assert_eq!(
        one_owner("f1", ThreadOwnerKind::Stuck, "2026-11-02T10:05:00Z")["word"],
        "Stuck 0 min",
        "never under 0"
    );
    assert_eq!(
        one_owner("f1", ThreadOwnerKind::Stuck, "2026-11-02T09:38:30Z")["word"],
        "Stuck 22 min",
        "21 and a half minutes round up"
    );
    assert_eq!(
        one_owner("f3", ThreadOwnerKind::OnIt, "2026-11-02T08:00:00Z")["colour"],
        "green"
    );
}

#[test]
fn a_clean_card_waits_for_its_running_checks() {
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.ci.running_checks = vec!["test".into()];
    }));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"], &s["mark"]),
        (
            &json!("checks"),
            &json!("Waits for check - test"),
            &json!("blue"),
            &json!("chk")
        )
    );
    let two = vec!["test".to_string(), "orchard".to_string()];
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.ci.running_checks = two.clone();
    }));
    assert_eq!(s["word"], "Waits for 2 checks");

    let stays = |edit: Box<dyn FnOnce(&mut OwnCard)>| {
        let s = state(&reviewed(Vec::new(), edit));
        assert_ne!(s["kind"], "checks", "{s}");
        assert_eq!(s["mark"], Value::Null);
    };
    stays(Box::new(|_| {}));
    let two_a = two.clone();
    stays(Box::new(move |pr| {
        pr.ci.running_checks = two_a;
        pr.ci.failing = vec![FailingCheck {
            name: "lint".into(),
            required: false,
            ..FailingCheck::default()
        }];
    }));
    let two_b = two.clone();
    stays(Box::new(move |pr| {
        pr.ci.running_checks = two_b;
        pr.calls = vec![crate::items::CardCall {
            key: String::new(),
            id: "f1".into(),
            text: String::new(),
        }];
    }));
    let two_c = two.clone();
    stays(Box::new(move |pr| {
        pr.ci.running_checks = two_c;
        pr.ready = Some(ReadyState {
            missing: vec![ReadyPoint {
                point: 2,
                owner: ReadyOwner::You,
                ..ReadyPoint::default()
            }],
            ..ReadyState::default()
        });
    }));
    let unreviewed = state(&card(|pr| pr.ci.running_checks = two));
    assert_eq!(unreviewed["word"], "Not reviewed yet");
}

#[test]
fn a_wait_mark_goes_over_every_other_state() {
    let what = "which orders count as gifts?";
    let mark = WaitMarkState {
        who: "Lena".into(),
        what: what.into(),
        link: "https://chat.example/1".into(),
        pr: Some("orders#403".into()),
        ticket: "API-12".into(),
        by: "you".into(),
        at: "2026-11-02T09:00:00Z".into(),
        ..WaitMarkState::default()
    };
    let s = state(&reviewed(two_open(), |pr| {
        pr.wait.mark = Some(mark.clone());
        pr.ready = Some(ReadyState {
            missing: vec![ReadyPoint {
                point: 1,
                kind: ReadyKind::Findings,
                owner: ReadyOwner::You,
                ..ReadyPoint::default()
            }],
            ..ReadyState::default()
        });
    }));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"]),
        (&json!("waiting"), &json!("Waits for Lena"), &json!("amber"))
    );
    assert_eq!(
        (&s["needs"], &s["rank"]),
        (&json!(false), &json!(0)),
        "a teammate's wait is not yours to answer"
    );
    assert_eq!(
        s["line"],
        json!({"text": what, "link": "https://chat.example/1", "linkName": null})
    );
    assert_eq!(
        s["title"],
        format!("{what}\norders #403 and the PRs on it wait for Lena, set by you at 09:00. Merge holds them until it is cleared.")
    );

    let long =
        "Ask the architect whether a cancelled order counts as lost or is returned\nand tell QA";
    let s = state(&reviewed(Vec::new(), |pr| {
        pr.wait.mark = Some(WaitMarkState {
            who: "you".into(),
            yours: true,
            what: long.into(),
            ticket: "API-12".into(),
            ..WaitMarkState::default()
        });
    }));
    assert_eq!(
        (&s["kind"], &s["word"]),
        (&json!("waiting"), &json!("Your go"))
    );
    assert_eq!(
        s["line"],
        json!({"text": long, "link": null, "linkName": null})
    );
    assert_eq!(
        s["title"],
        format!("{long}\nAPI-12 waits for you. Merge holds them until it is cleared.")
    );

    let s = state(&card(|pr| {
        pr.note.background = Some(BackgroundNote {
            phase: "reviewing".into(),
            ..BackgroundNote::default()
        });
        pr.wait.mark = Some(mark);
        pr.ci.running_checks = vec!["test".into()];
    }));
    assert_eq!(
        (&s["word"], &s["icon"], &s["mark"]),
        (&json!("Waits for Lena"), &Value::Null, &Value::Null),
        "the mark's word has no icon"
    );
    let s = state(&card(|pr| {
        pr.wait.mark = Some(WaitMarkState {
            who: "Lena".into(),
            what: "short\nmore".into(),
            ticket: "API-12".into(),
            ..WaitMarkState::default()
        });
    }));
    assert_eq!(
        s["line"]["text"], "short\nmore",
        "multi-line wait text is kept in full"
    );
    let whole = "x".repeat(60);
    let s = state(&card(|pr| {
        pr.wait.mark = Some(WaitMarkState {
            who: "Lena".into(),
            what: whole.clone(),
            ..WaitMarkState::default()
        });
    }));
    assert_eq!(s["line"]["text"], whole, "60 characters fit");
    let spaced = format!("{} and more", "x".repeat(59));
    let s = state(&card(|pr| {
        pr.wait.mark = Some(WaitMarkState {
            who: "Lena".into(),
            what: spaced.clone(),
            ..WaitMarkState::default()
        });
    }));
    assert_eq!(
        s["line"]["text"], spaced,
        "long wait text is kept in full without cutting"
    );
}

#[test]
fn a_stopped_pr_is_amber_and_overrides_findings_and_checks() {
    let cases = [
        ("fixing", "Fixing"),
        ("conflicts_with_main", "Conflicts with main"),
        ("reworking", "Reworking"),
    ];
    for (left_id, left_word) in cases {
        let pr = reviewed(two_open(), |pr| {
            pr.state = Pr::Stopped;
            pr.stopped = Some(OwnStopped {
                left: left_id.into(),
                left_word: left_word.into(),
            });
            pr.ci.failing = vec![FailingCheck {
                name: "test".into(),
                required: true,
                ..FailingCheck::default()
            }];
            pr.behind_main = Some(BehindMain {
                branch: "main".into(),
                conflicts: true,
                ..BehindMain::default()
            });
        });
        let s = state(&pr);
        assert_eq!(
            (
                &s["kind"],
                &s["word"],
                &s["colour"],
                &s["rank"],
                &s["needs"]
            ),
            (
                &json!("stopped"),
                &json!("Stopped by you"),
                &json!("amber"),
                &json!(0),
                &json!(true)
            ),
            "{left_id}"
        );
        assert_eq!(s["when"], format!("left at {left_word} · 2 findings open"));
    }
}

#[test]
fn the_state_and_the_row_say_the_stopped_word_the_status_sent() {
    let cases = [
        (
            OwnStopped {
                left: "reworking".into(),
                left_word: "Reworking".into(),
            },
            "Reworking",
        ),
        (
            OwnStopped {
                left: "reworking".into(),
                left_word: String::new(),
            },
            "Fixing",
        ),
    ];
    for (stopped, word) in cases {
        let mut pr = card(|pr| {
            pr.state = Pr::Stopped;
            pr.stopped = Some(stopped);
        });
        let ms = MineState::of(&pr, &PageHeader::default(), clock::parse(NOW).unwrap());
        assert_eq!(ms.when, format!("left at {word}"));
        pr.mine_state = Some(ms);
        let row = crate::minerow::Row::of(&pr).card(&PageHeader::default(), 0, false);
        let stopped = row.stopped.as_ref().unwrap();
        assert_eq!(stopped.left, word);
        assert_eq!(stopped.stays, "Its branch, worktree and plan stay.");
    }
}

#[test]
fn a_stopped_pr_clears_a_waiting_line() {
    let pr = reviewed(two_open(), |pr| {
        pr.state = Pr::Stopped;
        pr.stopped = Some(OwnStopped {
            left: "fixing".into(),
            left_word: "Fixing".into(),
        });
        pr.wait.mark = Some(WaitMarkState {
            who: "Lena".into(),
            what: "Ask architect".into(),
            ..WaitMarkState::default()
        });
    });
    let s = state(&pr);
    assert_eq!(s["kind"], "stopped");
    assert_eq!(s["line"], Value::Null);
}

#[test]
fn waiting_for_gate_my_pr_exposes_resume_button_and_review_now_override() {
    let now = clock::parse(NOW).unwrap();
    let reopen = now + 3600;
    let mut header = PageHeader::default();
    header.background.active = true;

    let mut check_pr = card(|pr| {
        pr.state = Pr::WaitingForGate;
        pr.gate = Some(prw_pr::engine::PrGate {
            resume_to: "check_failing".into(),
            limit: "5 h stop".into(),
            until: reopen,
        });
    });
    check_pr.mine_state = Some(MineState::of(&check_pr, &header, now));
    let check_row = crate::minerow::Row::of(&check_pr).card(&header, now, false);
    let stopped = check_row
        .stopped
        .as_ref()
        .expect("gated My PR exposes Resume via stopped info");
    assert_eq!(stopped.left, "Check failing");

    let mut review_pr = card(|pr| {
        pr.state = Pr::WaitingForGate;
        pr.starts_by_itself = true;
        pr.gate = Some(prw_pr::engine::PrGate {
            resume_to: "in_review".into(),
            limit: "5 h stop".into(),
            until: reopen,
        });
        pr.note.queued = Some(QueuedNote {
            why: "auto".into(),
            place: Some(2),
            usage_wait: Some(prw_answers::reviewnote::UsageWaitNote {
                limit: Some("5 h stop".into()),
                until: Some(clock::stamp(reopen)),
                prompt: String::new(),
            }),
            ..QueuedNote::default()
        });
    });
    review_pr.mine_state = Some(MineState::of(&review_pr, &header, now));
    let review_row = crate::minerow::Row::of(&review_pr).card(&header, now, true);
    assert!(review_row.stopped.is_some());
    let go = review_row
        .go
        .as_ref()
        .expect("gated InReview My PR exposes Review now override");
    assert_eq!(go.words, "Review now");
    assert!(!go.off);
}

#[test]
fn a_finding_that_holds_needs_you() {
    let s = state(&reviewed(vec![finding("f1")], |pr| {
        pr.ready = Some(ReadyState {
            missing: vec![ReadyPoint {
                point: 1,
                kind: ReadyKind::Findings,
                owner: ReadyOwner::PrWatch,
                ..ReadyPoint::default()
            }],
            ..ReadyState::default()
        });
    }));
    assert_eq!(s["needs"], true);
}

#[test]
fn findings_already_there_are_named_and_need_nobody() {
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
    let s = state(&reviewed(old, |_| {}));
    assert_eq!(s["needs"], false);
    assert_eq!(s["word"], "2 findings · 2 already there");
}

#[test]
fn rerequested_reviewer_without_open_threads_on_new_head_clears_changes_requested() {
    use prw_pr::picture::{Picture, Review, Thread};

    let cr = |head: &str| Review {
        by: "lena".into(),
        state: "CHANGES_REQUESTED".into(),
        head: head.parse().ok(),
        ..Review::default()
    };
    let pic = Picture {
        head: "abc1234".parse().ok(),
        reviews: vec![cr("01d1234")],
        requested: vec!["Lena".into()],
        ..Picture::default()
    };
    let team = crate::team::Team::new(&crate::onecard::card(Pr::InReview, "", pic.clone())).build();
    assert_eq!(team.changes_requested, Vec::<String>::new());
    let s = state(&reviewed(Vec::new(), |pr| pr.from_reviewers = team));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"], &s["needs"]),
        (
            &json!("clean"),
            &json!("Nothing found"),
            &json!("green"),
            &json!(false)
        )
    );

    let same_head = Picture {
        head: "01d1234".parse().ok(),
        ..pic.clone()
    };
    let team = crate::team::Team::new(&crate::onecard::card(Pr::InReview, "", same_head)).build();
    assert_eq!(team.changes_requested, ["lena"]);

    let with_thread = Picture {
        threads: vec![Thread {
            id: "t1".into(),
            by: "Lena".into(),
            ..Thread::default()
        }],
        ..pic.clone()
    };
    let team = crate::team::Team::new(&crate::onecard::card(Pr::InReview, "", with_thread)).build();
    assert_eq!(team.changes_requested, ["lena"]);

    let not_requested = Picture {
        requested: Vec::new(),
        ..pic
    };
    let team =
        crate::team::Team::new(&crate::onecard::card(Pr::InReview, "", not_requested)).build();
    assert_eq!(team.changes_requested, ["lena"]);
}

#[test]
fn a_wait_mark_counts_for_you_only_when_it_is_yours() {
    let mark = |yours: bool, with_counts: bool| WaitMarkState {
        who: "Lena".into(),
        what: "which orders count as gifts?".into(),
        yours,
        met: usize::from(with_counts),
        of: if with_counts { 3 } else { 0 },
        ..WaitMarkState::default()
    };
    for with_counts in [false, true] {
        let own = state(&reviewed(Vec::new(), |pr| {
            pr.wait.mark = Some(mark(true, with_counts));
        }));
        assert_eq!(
            (&own["kind"], &own["needs"]),
            (&json!("waiting"), &json!(true))
        );
        assert!(own["word"].as_str().unwrap().starts_with("Your go"));
        let theirs = state(&reviewed(Vec::new(), |pr| {
            pr.wait.mark = Some(mark(false, with_counts));
            pr.ci.failing = vec![FailingCheck {
                name: "build".into(),
                required: true,
                ..FailingCheck::default()
            }];
        }));
        assert_eq!(
            (&theirs["kind"], &theirs["needs"]),
            (&json!("waiting"), &json!(false))
        );
        assert!(theirs["word"]
            .as_str()
            .unwrap()
            .starts_with("Waits for Lena"));
    }
}

#[test]
fn a_long_stuck_item_reads_in_hours_days_and_weeks() {
    for (since, words) in [
        ("2026-11-02T09:31:00Z", "29 min"),
        ("2026-11-02T09:00:00Z", "1 h"),
        ("2026-10-30T10:00:00Z", "3 d"),
        ("2026-10-24T10:00:00Z", "1 w"),
    ] {
        let owners = BTreeMap::from([(
            "f1".to_string(),
            ThreadOwner {
                kind: ThreadOwnerKind::Stuck,
                since: Some(since.into()),
                ..ThreadOwner::default()
            },
        )]);
        let found = state(&reviewed(two_open(), |pr| {
            pr.thread = Some(CardThread {
                owners: owners.clone(),
                ..CardThread::default()
            });
        }));
        assert_eq!(found["word"], format!("2 findings · stuck {words}"));
        let clean = state(&reviewed(Vec::new(), |pr| {
            pr.thread = Some(CardThread {
                owners,
                ..CardThread::default()
            });
        }));
        assert_eq!(clean["word"], format!("Stuck {words}"));
    }
}

#[test]
fn a_teammates_running_and_stopped_review_locks_show_approved_card_words_and_owner() {
    use prw_answers::myprs::RowMark;
    use prw_pr::lockline::Heading;
    use prw_pr::missing::Missing;
    use prw_pr::picture::{Picture, Review};

    let build = |by: &str, body: &str| {
        let head = "a1b2c3d4";
        let pic = Picture {
            mine: true,
            main: "main".into(),
            base: "main".into(),
            head: head.parse().ok(),
            private_head: head.parse().ok(),
            reviews: vec![Review {
                by: by.into(),
                state: "CHANGES_REQUESTED".into(),
                head: head.parse().ok(),
                lock: prw_pr::lockline::of(body),
                ..Review::default()
            }],
            ..Picture::default()
        };
        let mut card = crate::onecard::card(Pr::WaitsForApproval, "", pic);
        card.missing = Missing::of(&card.pic);
        let owner = card.owner_name();
        let mut own = OwnCard::from_card(crate::owncard::OwnCardBuild {
            card: &card,
            host: "github.com",
            repo: "acme/api",
            last_read: None,
            steps: Vec::new(),
            auto_merge: false,
            by_itself: false,
        });
        let header = PageHeader::default();
        super::attach(&header, std::slice::from_mut(&mut own), 0);
        (owner, own)
    };

    let (owner, running) = build("bo", &format!("{} · step 3 of 6", Heading::running()));
    assert_eq!(owner, "bo");
    assert_eq!(running.owner, "bo");
    assert_eq!(
        running.from_reviewers.changes_requested,
        Vec::<String>::new()
    );
    let run_state = running.mine_state.as_ref().unwrap().json();
    assert_eq!(
        (
            &run_state["kind"],
            &run_state["word"],
            &run_state["colour"],
            &run_state["needs"]
        ),
        (
            &json!("clean"),
            &json!("bo is reviewing"),
            &json!("blue"),
            &json!(false)
        )
    );
    let run_merge = running
        .mine_steps
        .iter()
        .find(|step| step.name == "Merge")
        .unwrap();
    assert_eq!(
        (run_merge.state.as_str(), run_merge.fact.as_str()),
        ("waits", "bo is reviewing")
    );
    let run_fold = running.mine_fold.as_ref().unwrap();
    assert_eq!(run_fold.line.state, "review");
    assert_eq!(run_fold.line.say, "bo is reviewing");
    assert_eq!(run_fold.rows[0].title, "bo is reviewing");
    assert_eq!(run_fold.rows[0].owner.name, "bo");
    assert_eq!(run_fold.rows[0].mark, RowMark::Wait);

    let (owner, stopped) = build("cy", &Heading::stopped(3));
    assert_eq!(owner, "cy");
    assert_eq!(stopped.owner, "cy");
    assert_eq!(
        stopped.from_reviewers.changes_requested,
        Vec::<String>::new()
    );
    let stop_state = stopped.mine_state.as_ref().unwrap().json();
    assert_eq!(
        (
            &stop_state["kind"],
            &stop_state["word"],
            &stop_state["colour"],
            &stop_state["needs"]
        ),
        (
            &json!("clean"),
            &json!("cy's review stopped"),
            &json!("amber"),
            &json!(false)
        )
    );
    let stop_merge = stopped
        .mine_steps
        .iter()
        .find(|step| step.name == "Merge")
        .unwrap();
    assert_eq!(
        (stop_merge.state.as_str(), stop_merge.fact.as_str()),
        ("waits", "cy's review stopped")
    );
    let stop_fold = stopped.mine_fold.as_ref().unwrap();
    assert_eq!(stop_fold.line.state, "not");
    assert_eq!(stop_fold.line.left, Some(2));
    assert_eq!(
        stop_fold.rows[0].title,
        "cy's review stopped · blocks merge until finished or dismissed"
    );
    assert_eq!(stop_fold.rows[0].owner.name, "cy");
    assert_eq!(stop_fold.rows[0].mark, RowMark::Act);

    let (owner, finished) = build("cy", &Heading::finished("a1b2c3d4"));
    assert_eq!(owner, "cy");
    assert_eq!(finished.owner, "cy");
    assert_eq!(
        finished.from_reviewers.changes_requested,
        Vec::<String>::new()
    );
    let fin_state = finished.mine_state.as_ref().unwrap().json();
    assert_eq!(
        (
            &fin_state["kind"],
            &fin_state["word"],
            &fin_state["colour"],
            &fin_state["needs"]
        ),
        (
            &json!("clean"),
            &json!("cy's review stopped"),
            &json!("amber"),
            &json!(false)
        )
    );
    let fin_merge = finished
        .mine_steps
        .iter()
        .find(|step| step.name == "Merge")
        .unwrap();
    assert_eq!(
        (fin_merge.state.as_str(), fin_merge.fact.as_str()),
        ("waits", "cy's review stopped")
    );
    let fin_fold = finished.mine_fold.as_ref().unwrap();
    assert_eq!(fin_fold.line.state, "not");
    assert_eq!(fin_fold.line.left, Some(2));
    assert_eq!(
        fin_fold.rows[0].title,
        "cy's review stopped · blocks merge until finished or dismissed"
    );
    assert_eq!(fin_fold.rows[0].owner.name, "cy");
    assert_eq!(fin_fold.rows[0].mark, RowMark::Act);
}
