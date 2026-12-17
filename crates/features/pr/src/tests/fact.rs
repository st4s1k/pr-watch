use super::*;
use crate::picture::tests::{approved, mine};
use crate::picture::Checks;

#[test]
fn the_first_fact_follows_the_priority() {
    let mut p = Picture {
        main_diff: crate::picture::MainDiff {
            conflicts: true,
            behind_main: true,
        },
        staged: crate::picture::StagedFlags {
            fixes: true,
            unread: true,
            hold_push: true,
        },
        talk: crate::picture::TalkFlags {
            change_asked: true,
            debate_unread: true,
            owner_gone: false,
        },
        checks: Checks {
            failing: 1,
            ..Checks::default()
        },
        findings: 1,
        head: "bbbb001".parse().ok(),
        ..approved(mine())
    };
    p.checks.pending = 1;
    let end = |change: fn(&mut Picture)| {
        let mut q = p.clone();
        change(&mut q);
        Fact::first(&q)
    };
    let mut order = vec![end(|q| q.merged = true), end(|q| q.closed = true)];
    for clear in 0..9 {
        order.push(Fact::first(&p));
        match clear {
            0 => p.main_diff.conflicts = false,
            1 => p.staged.unread = false,
            2 => p.staged.hold_push = false,
            3 => p.staged.fixes = false,
            4 => p.main_diff.behind_main = false,
            5 => p.talk.change_asked = false,
            6 => p.checks.failing = 0,
            7 => p.talk.debate_unread = false,
            _ => p.findings = 0,
        }
    }
    order.push(Fact::first(&p));
    p.head = "aaaa000".parse().ok();
    order.push(Fact::first(&p));
    p.checks.pending = 0;
    order.push(Fact::first(&p));
    p.merge_flags.hold = true;
    order.push(Fact::first(&p));
    p.merge_facts.review_decision.clear();
    order.push(Fact::first(&p));
    let want: Vec<Fact> = Fact::ALL
        .into_iter()
        .filter(|f| *f != Fact::Unsure)
        .collect();
    assert_eq!(order, want);
}

#[test]
fn waiting_facts_split_by_checks_pending_approval_and_merge_hold() {
    let pending = Picture {
        checks: Checks {
            pending: 2,
            ..Checks::default()
        },
        ..approved(mine())
    };
    assert_eq!(Fact::known(&pending), Fact::ChecksRunning);
    assert_eq!(Fact::known(&pending).state(), Pr::ChecksRunning);

    let missing = Picture {
        missing_checks: vec!["ci/test".into()],
        ..approved(mine())
    };
    assert_eq!(Fact::known(&missing), Fact::ChecksRunning);
    assert_eq!(Fact::known(&missing).state(), Pr::ChecksRunning);

    let unapproved = mine();
    assert_eq!(Fact::known(&unapproved), Fact::WaitsForApproval);
    assert_eq!(Fact::known(&unapproved).state(), Pr::WaitsForApproval);

    let held = Picture {
        merge_flags: crate::picture::MergeFlags {
            hold: true,
            ..Default::default()
        },
        ..approved(mine())
    };
    assert_eq!(Fact::known(&held), Fact::ReadyToMergeHeld);
    assert_eq!(Fact::known(&held).state(), Pr::ReadyToMerge);

    let merging = Picture { ..approved(mine()) };
    assert_eq!(Fact::known(&merging), Fact::ReadyToMerge);
    assert_eq!(Fact::known(&merging).state(), Pr::Merging);
}

#[test]
fn unsure_sits_below_the_facts_that_do_not_rest_on_mergeable() {
    let unsure = |change: fn(&mut Picture)| {
        let mut p = mine();
        p.flags.unsure = true;
        change(&mut p);
        Fact::first(&p)
    };
    assert_eq!(unsure(|p| p.merged = true), Fact::Merged);
    assert_eq!(unsure(|p| p.closed = true), Fact::Closed);
    assert_eq!(unsure(|p| p.staged.fixes = true), Fact::StagedPush);
    assert_eq!(unsure(|p| p.main_diff.behind_main = true), Fact::Unsure);
    assert_eq!(unsure(|p| p.findings = 1), Fact::Unsure);
    assert_eq!(unsure(|_| ()), Fact::Unsure);
}

#[test]
fn a_noted_fact_is_known_in_its_own_stay_and_void_in_another() {
    let path = std::env::temp_dir().join(format!("prw-fact-note-{}", std::process::id()));
    let conn = prw_store::store::open(&path.join("pr-watch.db")).unwrap();
    let key = "acme-orders#401";
    assert_eq!(Fact::noted(&conn, LAST_FACT, key, 100).unwrap(), None);
    Fact::Conflicts.note(&conn, LAST_FACT, key, 100).unwrap();
    assert_eq!(
        Fact::noted(&conn, LAST_FACT, key, 100).unwrap(),
        Some(Fact::Conflicts)
    );
    assert_eq!(
        Fact::noted(&conn, LAST_FACT, key, 160).unwrap(),
        None,
        "a move to another state begins another stay"
    );
    assert_eq!(Fact::noted(&conn, CALLED_FOR, key, 100).unwrap(), None);
    drop(std::fs::remove_dir_all(path));
}

#[test]
fn every_fact_is_found_again_by_its_word() {
    for fact in Fact::ALL {
        assert_eq!(Fact::parse(&format!("{fact:?}")), Some(fact));
    }
    assert_eq!(Fact::parse("Nothing"), None);
}

#[test]
fn a_check_gives_the_fact_of_the_check_before_and_keeps_the_one_before_that() {
    let path = std::env::temp_dir().join(format!("prw-fact-checked-{}", std::process::id()));
    let conn = prw_store::store::open(&path.join("pr-watch.db")).unwrap();
    let key = "acme-orders#402";
    assert_eq!(Fact::Conflicts.checked(&conn, key, 100).unwrap(), None);
    assert_eq!(
        Fact::Conflicts.checked(&conn, key, 100).unwrap(),
        Some(Fact::Conflicts)
    );
    assert_eq!(
        Fact::noted(&conn, BEFORE_FACT, key, 100).unwrap(),
        Some(Fact::Conflicts)
    );
    assert_eq!(
        Fact::WaitsForApproval.checked(&conn, key, 100).unwrap(),
        Some(Fact::Conflicts)
    );
    assert_eq!(
        Fact::noted(&conn, LAST_FACT, key, 100).unwrap(),
        Some(Fact::WaitsForApproval)
    );
    assert_eq!(
        Fact::WaitsForApproval.checked(&conn, key, 160).unwrap(),
        None
    );
    assert_eq!(Fact::noted(&conn, BEFORE_FACT, key, 160).unwrap(), None);
    drop(std::fs::remove_dir_all(path));
}

#[test]
fn a_pr_github_blocks_is_not_tried() {
    let ready = Picture {
        merge_state: "CLEAN".into(),
        checks: Checks {
            total: 3,
            ..Checks::default()
        },
        ..approved(mine())
    };
    assert_eq!(Fact::first(&ready), Fact::ReadyToMerge);
    let one_of_two_approvals = Picture {
        merge_state: "BLOCKED".into(),
        ..ready
    };
    assert_ne!(Fact::first(&one_of_two_approvals), Fact::ReadyToMerge);
}

#[test]
fn a_pr_with_no_check_started_yet_is_not_ready_to_merge() {
    let none_yet = Picture {
        first_check_until: Some(1_800),
        ..approved(mine())
    };
    assert_eq!(none_yet.checks.total, 0);
    assert_ne!(Fact::first(&none_yet), Fact::ReadyToMerge);
}
