use super::*;
use crate::cutread::CutHold;
use crate::picture::tests::{approval, approved, mine};
use crate::picture::{StaleMain, Thread};

fn ready() -> Picture {
    approved(mine())
}

fn after(change: impl FnOnce(&mut Picture)) -> Vec<Missing> {
    let mut picture = ready();
    change(&mut picture);
    let missing = Missing::of(&picture);
    assert_eq!(picture.ready_to_merge(), missing.is_empty());
    missing
}

fn stale(state: &str) -> StaleMain {
    StaleMain {
        state: state.into(),
        ..StaleMain::default()
    }
}

#[test]
fn an_approved_green_pr_misses_nothing() {
    assert_eq!(after(|_| {}), []);
}

#[test]
fn each_condition_alone_holds_the_merge_and_names_its_row() {
    type Change = fn(&mut Picture);
    let cases: [(Change, Missing); 21] = [
        (|p| p.main.clear(), Missing::Main),
        (
            |p| p.base = "release/1.0".into(),
            Missing::Base("release/1.0".into()),
        ),
        (
            |p| p.held = Some("held: your go".into()),
            Missing::Held("held: your go".into()),
        ),
        (
            |p| p.cut_hold = CutHold::Merge("HTTP 502".into()),
            Missing::NotReadWhole("HTTP 502".into()),
        ),
        (|p| p.flags.draft = true, Missing::Draft),
        (|p| p.pass.active = true, Missing::PrivateReview),
        (|p| p.staged.fixes = true, Missing::Push),
        (|p| p.findings = 2, Missing::Findings(2)),
        (|p| p.debating = 1, Missing::Findings(1)),
        (|p| p.teammate_comments = 1, Missing::Comments(1)),
        (
            |p| {
                p.threads = vec![Thread {
                    unread: "lena".into(),
                    ..Thread::default()
                }];
            },
            Missing::Reader("lena".into()),
        ),
        (|p| p.talk.change_asked = true, Missing::ChangeAsked),
        (
            |p| p.waits = vec!["changes requested".into()],
            Missing::ChangesRequested,
        ),
        (
            |p| p.merge_facts.review_decision = "REVIEW_REQUIRED".into(),
            Missing::Approval,
        ),
        (|p| p.main_diff.conflicts = true, Missing::Conflicts),
        (|p| p.main_diff.behind_main = true, Missing::Behind),
        (|p| p.checks.failing = 1, Missing::CheckFailed),
        (|p| p.checks.pending = 1, Missing::Checks),
        (
            |p| p.first_check_until = Some(1_800),
            Missing::FirstCheck(1_800),
        ),
        (|p| p.flags.unsure = true, Missing::Mergeable),
        (
            |p| {
                p.merge_state = "BLOCKED".into();
                p.missing_checks = vec!["test".into()];
            },
            Missing::Blocked(vec!["test".into()]),
        ),
    ];
    for (change, row) in cases {
        assert_eq!(after(change), [row]);
    }
}

#[test]
fn each_teammate_yet_to_read_a_reply_is_named_once_after_the_open_comments() {
    let thread = |login: &str| Thread {
        unread: login.into(),
        ..Thread::default()
    };
    let missing = after(|p| {
        p.teammate_comments = 1;
        p.threads = vec![thread("lena"), thread("sam"), thread("Lena"), thread("")];
    });
    assert_eq!(
        missing,
        [
            Missing::Comments(1),
            Missing::Reader("lena".into()),
            Missing::Reader("sam".into())
        ]
    );
    assert_eq!(missing[1].fact(), Fact::WaitsForApproval);
}

#[test]
fn no_review_decision_waits_for_an_approval() {
    let undecided = after(|p| p.merge_facts.review_decision.clear());
    assert_eq!(undecided, [Missing::Approval]);
}

#[test]
fn only_the_last_verdict_of_a_person_counts() {
    let given = |reviews: Vec<Review>| after(|p| p.reviews.extend(reviews));
    let verdict = |by: &str, state: &str| Review {
        state: state.into(),
        ..approval(by, "aaaa000")
    };
    assert_eq!(
        given(vec![verdict("Ann", "DISMISSED")]),
        [Missing::Approval]
    );
    assert_eq!(given(vec![verdict("ann", "COMMENTED")]), []);
    let by_nobody = after(|p| p.reviews.iter_mut().for_each(|one| one.by_a_person = false));
    assert_eq!(by_nobody, [Missing::Approval]);
}

#[test]
fn an_approval_of_an_older_head_counts_only_where_its_patches_stand() {
    let moved = |same: &str| {
        after(|p| {
            p.head = "bbbb002".parse().ok();
            p.private_head = p.head.clone();
            p.same_heads = same.into();
        })
    };
    assert_eq!(moved(""), [Missing::NewApproval]);
    assert_eq!(moved("cccc003 aaaa000"), []);
}

#[test]
fn a_pr_not_compared_waits_unless_the_stale_main_check_decides() {
    let not_compared = |state: Option<StaleMain>, behind_by| {
        after(|p| {
            p.merge_facts.not_compared = true;
            p.stale_main = state;
            p.behind_by = behind_by;
        })
    };
    assert_eq!(not_compared(None, 0), [Missing::Compare]);
    let pending = not_compared(Some(stale("pending")), 0);
    assert_eq!(pending, [Missing::Compare]);
    assert_eq!(not_compared(Some(stale("green")), 0), []);
    assert_eq!(not_compared(Some(stale("red")), 0)[0], Missing::Behind);
    assert_eq!(not_compared(None, 3)[0], Missing::Behind);
}

#[test]
fn only_an_open_branch_of_the_repo_under_a_base_that_is_not_main_is_the_pr_below() {
    let at = |number: u32, branch: &str, base: &str| Picture {
        key: format!("orders#{number}"),
        branch: branch.into(),
        base: base.into(),
        main: "main".into(),
        ..Picture::default()
    };
    let (below, above) = (at(1, "ORD-1", "main"), at(2, "ORD-2", "ORD-1"));
    assert!(below.is_below(&above));
    assert!(!above.is_below(&below));
    let release = at(3, "main", "production");
    assert!(!release.is_below(&below), "a release PR main -> production");
    let mut fork = below.clone();
    fork.branch_state.fork = true;
    assert!(!fork.is_below(&above), "a branch of a fork");
    let elsewhere = Picture {
        key: "stock#1".into(),
        ..below.clone()
    };
    assert!(!elsewhere.is_below(&above), "another repo");
    let merged = Picture {
        merged: true,
        ..below
    };
    assert!(!merged.is_below(&above), "it is merged");
}

#[test]
fn a_picture_kept_before_this_list_waits_for_the_next_read() {
    let mut kept = serde_json::to_value(ready()).unwrap();
    let fields = kept.as_object_mut().unwrap();
    for new in ["review_decision", "head_at", "not_compared"] {
        assert!(fields.remove(new).is_some(), "{new}");
    }
    for review in fields["reviews"].as_array_mut().unwrap() {
        review.as_object_mut().unwrap().remove("by_a_person");
    }
    let old: Picture = serde_json::from_value(kept).unwrap();
    assert_eq!(old.approvals, 1);
    assert_eq!(Missing::of(&old), [Missing::Approval]);
    assert!(ready().ready_to_merge(), "a read gives the new facts");
}

#[test]
fn a_teammates_review_lock_holds_merge_as_reviewing_or_stopped_not_changes_requested() {
    use crate::lockline::Heading;

    let with_lock = |by: &str, body: &str, wait: &str| {
        after(|p| {
            p.waits = vec![wait.into()];
            p.reviews.push(Review {
                by: by.into(),
                state: "CHANGES_REQUESTED".into(),
                lock: crate::lockline::of(body),
                ..Review::default()
            });
        })
    };
    let running = with_lock(
        "bo",
        &format!("{} · step 2 of 6", Heading::running()),
        "bo is reviewing",
    );
    assert_eq!(running, [Missing::TeammateReviewing("bo".into())]);
    assert_eq!(running[0].fact(), Fact::WaitsForApproval);

    let stopped = with_lock(
        "cy",
        &Heading::stopped(3),
        "cy's review stopped · blocks merge until finished or dismissed",
    );
    assert_eq!(stopped, [Missing::TeammateStopped("cy".into())]);
    assert_eq!(stopped[0].fact(), Fact::WaitsForApproval);
}

#[test]
fn an_undismissed_finished_teammate_lock_still_holds_merge() {
    use crate::lockline::Heading;

    let undismissed = after(|p| {
        p.reviews.push(Review {
            by: "cy".into(),
            state: "CHANGES_REQUESTED".into(),
            lock: crate::lockline::of(&Heading::finished("a1b2c3d")),
            ..Review::default()
        });
    });
    assert_eq!(undismissed, [Missing::TeammateStopped("cy".into())]);
    assert_eq!(undismissed[0].fact(), Fact::WaitsForApproval);

    let dismissed = after(|p| {
        p.reviews.push(Review {
            by: "cy".into(),
            state: "DISMISSED".into(),
            lock: crate::lockline::of(&Heading::finished("a1b2c3d")),
            ..Review::default()
        });
    });
    assert_eq!(dismissed, Vec::<Missing>::new());
}
