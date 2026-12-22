use std::path::PathBuf;

use prw_types::failure::refused;

use super::Error;

#[test]
fn the_switch_errors_keep_their_words() {
    let said = |error: Error| error.to_string();
    assert_eq!(
        said(Error::Store(prw_store::StoreError::NotMade {
            folder: PathBuf::from("/a"),
            why: std::io::Error::other("it said"),
        })),
        "cannot make /a: it said"
    );
    assert_eq!(said(Error::from(refused("kept"))), "kept");
    assert_eq!(
        said(Error::TooWide(PathBuf::from("/a"))),
        "/a is the root, or it is or holds the home folder, not prw's state folder: nothing is deleted"
    );
    assert_eq!(
        said(Error::NotAWorktree),
        "it is not a worktree (no .git file)"
    );
    assert_eq!(
        said(Error::NoRepository),
        "its .git file names no repository"
    );
    assert_eq!(said(Error::RepositoryGone), "its repository is not found");
    assert_eq!(
        said(Error::CloneGone(PathBuf::from("/a"))),
        "its clone /a is gone"
    );
}
