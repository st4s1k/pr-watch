use super::*;
use crate::picture::ThreadFlags;

#[test]
fn mute_settled_drops_approved_not_changed_threads_from_comment_count() {
    let mut pic = Picture {
        key: "o#1".into(),
        teammate_comments: 2,
        threads: vec![
            Thread {
                id: "t1".into(),
                flags: ThreadFlags {
                    approved: true,
                    ..ThreadFlags::default()
                },
                ..Thread::default()
            },
            Thread {
                id: "t2".into(),
                ..Thread::default()
            },
        ],
        ..Picture::default()
    };
    EngineRule::mute_settled(std::slice::from_mut(&mut pic), |_, id| {
        (id == "t1").then(|| "not changed: ok".into())
    });
    assert_eq!(pic.threads.len(), 1);
    assert_eq!(pic.threads[0].id, "t2");
    assert_eq!(pic.teammate_comments, 1);
}

#[test]
fn merged_list_filter_checks_state_age_and_notes() {
    let c = MergedCandidate {
        key: "o#1".into(),
        state: Some(Pr::Merged),
        since: Some(900),
        has_merged_gone: false,
        has_branch_deleted: false,
    };
    assert!(EngineRule::on_merged_list(&c, 1_000, 200));
    assert!(!EngineRule::on_merged_list(&c, 1_200, 200));
}

#[test]
fn merged_list_filter_leaves_out_a_removed_pr_and_a_deleted_branch() {
    let kept = || MergedCandidate {
        key: "o#1".into(),
        state: Some(Pr::Merged),
        since: Some(900),
        has_merged_gone: false,
        has_branch_deleted: false,
    };
    assert!(EngineRule::on_merged_list(&kept(), 1_000, 200));
    let removed = MergedCandidate {
        has_merged_gone: true,
        ..kept()
    };
    assert!(!EngineRule::on_merged_list(&removed, 1_000, 200));
    let deleted = MergedCandidate {
        has_branch_deleted: true,
        ..kept()
    };
    assert!(!EngineRule::on_merged_list(&deleted, 1_000, 200));
}

#[test]
fn a_branch_is_read_only_when_it_is_there_and_not_on_a_fork() {
    let with = |branch_there: bool, fork: bool| Picture {
        branch_state: crate::picture::BranchState {
            fork,
            branch_there,
            ..crate::picture::BranchState::default()
        },
        ..Picture::default()
    };
    assert!(EngineRule::needs_branch_read(&with(true, false)));
    assert!(!EngineRule::needs_branch_read(&with(true, true)));
    assert!(!EngineRule::needs_branch_read(&with(false, false)));
}

#[test]
fn only_an_approved_thread_answered_not_changed_is_muted() {
    let thread = |id: &str, approved: bool| Thread {
        id: id.into(),
        flags: ThreadFlags {
            approved,
            ..ThreadFlags::default()
        },
        ..Thread::default()
    };
    let mut pic = Picture {
        key: "o#1".into(),
        teammate_comments: 2,
        threads: vec![thread("t1", false), thread("t2", true)],
        ..Picture::default()
    };
    EngineRule::mute_settled(std::slice::from_mut(&mut pic), |_, id| {
        Some(if id == "t1" {
            "not changed: ok".into()
        } else {
            "fixed: renamed".into()
        })
    });
    let kept: Vec<&str> = pic.threads.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(kept, vec!["t1", "t2"]);
    assert_eq!(pic.teammate_comments, 2);
}
