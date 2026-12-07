use super::*;

fn pic() -> Picture {
    Picture {
        main: "main".into(),
        base: "main".into(),
        merge_state: "CLEAN".into(),
        ..Picture::default()
    }
}

#[test]
fn a_clean_pr_into_main_has_no_base_pr() {
    assert_eq!(
        Standing(&pic()).lines(),
        "mergeable: clean\nbase PR: none, it is into main\n"
    );
}

#[test]
fn a_conflicting_pr_says_so_before_the_merge_state() {
    let pic = Picture {
        main_diff: prw_pr::picture::MainDiff {
            conflicts: true,
            ..Default::default()
        },
        merge_state: "DIRTY".into(),
        ..pic()
    };
    assert!(Standing(&pic)
        .lines()
        .starts_with("mergeable: conflicts with its base\n"));
}

#[test]
fn a_conflict_left_from_an_older_read_does_not_hide_githubs_clean_answer() {
    let pic = Picture {
        main_diff: prw_pr::picture::MainDiff {
            conflicts: true,
            ..Default::default()
        },
        merge_state: "CLEAN".into(),
        ..pic()
    };
    assert!(Standing(&pic).lines().starts_with("mergeable: clean\n"));
}

#[test]
fn a_merge_state_github_still_computes_says_unknown() {
    let pic = Picture {
        main_diff: prw_pr::picture::MainDiff {
            conflicts: true,
            ..Default::default()
        },
        merge_state: "UNKNOWN".into(),
        ..pic()
    };
    assert!(Standing(&pic).lines().starts_with("mergeable: unknown\n"));
}

#[test]
fn a_stacked_pr_whose_base_branch_has_no_open_pr_says_it_merged() {
    let pic = Picture {
        base: "feature/a".into(),
        mine: true,
        ..pic()
    };
    assert!(Standing(&pic)
        .lines()
        .ends_with("no open PR has branch feature/a: it merged or closed\n"));
}

#[test]
fn a_stacked_pr_under_an_open_pr_names_it() {
    let pic = Picture {
        base: "feature/a".into(),
        base_pr: prw_types::PrNumber::new(12),
        mine: true,
        ..pic()
    };
    assert!(Standing(&pic).lines().ends_with("#12 is still open\n"));
}

#[test]
fn an_unread_picture_says_unknown() {
    assert_eq!(
        Standing(&Picture::default()).lines(),
        "mergeable: unknown\nbase PR: unknown\n"
    );
}
