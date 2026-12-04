use super::*;

fn moved(commits: usize, staged: bool) -> String {
    OnBase::Moved {
        base: "main".into(),
        short: "1dcfd1f".into(),
        commits,
        staged,
    }
    .line()
    .unwrap()
}

#[test]
fn a_moved_line_names_what_was_kept() {
    let head = "Your folder moved to origin/main at 1dcfd1f.";
    assert_eq!(moved(0, false), head);
    assert_eq!(
        moved(0, true),
        format!("{head} Your staged files are kept.")
    );
    assert_eq!(moved(1, false), format!("{head} 1 commit is kept."));
    assert_eq!(
        moved(1, true),
        format!("{head} 1 commit and your staged files are kept.")
    );
    assert_eq!(moved(2, false), format!("{head} 2 commits are kept."));
    assert_eq!(
        moved(2, true),
        format!("{head} 2 commits and your staged files are kept.")
    );
}
