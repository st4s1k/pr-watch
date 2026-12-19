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
