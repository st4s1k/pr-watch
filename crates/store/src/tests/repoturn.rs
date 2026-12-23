use std::fs;

use prw_core::git::MockGit;

use super::*;
use crate::checkouts::tests::{fetched, no_host, Home};

fn finished(home: &Home, git: &MockGit) -> Result<Option<OwnWork>, CheckoutsError> {
    home.checkouts(git, &no_host())
        .turn(&Home::repo())
        .unwrap()
        .finish_drop(&home.worktree_at())
}

fn half_removed(home: &Home) -> PathBuf {
    let place = home.worktree_at();
    fs::create_dir_all(&place).unwrap();
    let rest = place.join("rest.txt");
    fs::write(&rest, "rest").unwrap();
    rest
}

#[test]
fn a_rest_git_lists_again_after_a_repair_keeps_the_change_of_a_person() {
    let home = Home::new("half-repaired");
    let rest = half_removed(&home);
    let mut git = fetched();
    let mut listed = vec![Vec::new(), vec![(home.worktree_at(), None)]].into_iter();
    git.expect_worktrees()
        .times(2)
        .returning(move |_| Ok(listed.next().unwrap()));
    git.expect_repair_worktrees().times(1).returning(|_| Ok(()));
    git.expect_files().returning(|_, which| {
        Ok(match which {
            Files::Deleted => vec!["a.txt".into()],
            Files::Changed => vec!["a.txt".into(), "rest.txt".into()],
            Files::Unmerged | Files::Unsaved | Files::Staged | Files::Replayed | Files::Tracked => {
                Vec::new()
            }
        })
    });

    assert_eq!(finished(&home, &git).unwrap(), Some(OwnWork::Change));
    assert!(rest.exists());
}

#[test]
fn a_rest_stays_when_git_cannot_be_asked_about_it() {
    type Setup = fn(&mut MockGit);
    let cases: [(&str, Setup, &str); 3] = [
        (
            "half-nolist",
            |git| {
                git.expect_worktrees().returning(|_| Err(Failed::TimedOut));
            },
            "orders: git took too long",
        ),
        (
            "half-norepair",
            |git| {
                git.expect_worktrees().returning(|_| Ok(Vec::new()));
                git.expect_repair_worktrees()
                    .returning(|_| Err(Failed::TimedOut));
            },
            "orders: git took too long",
        ),
        (
            "half-repair-said",
            |git| {
                git.expect_worktrees().returning(|_| Ok(Vec::new()));
                git.expect_repair_worktrees()
                    .returning(|_| Err(Failed::Said("permission denied".into())));
            },
            "orders: permission denied",
        ),
    ];
    for (name, setup, expected) in cases {
        let home = Home::new(name);
        let rest = half_removed(&home);
        let mut git = fetched();
        setup(&mut git);

        let why = finished(&home, &git).unwrap_err();

        assert_eq!(why.to_string(), expected, "{name}");
        assert!(rest.exists(), "{name}");
    }
}
