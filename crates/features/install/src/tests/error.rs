use std::io;
use std::path::PathBuf;

use super::Error;
use crate::{HookError, ReleaseError, SkillsError};

#[test]
fn the_install_errors_keep_their_words() {
    let path = || PathBuf::from("/a/b");
    let gone = || io::Error::other("gone");
    let said = |error: Error| error.to_string();
    assert_eq!(
        said(HookError::NoHome.into()),
        "your home folder is not known"
    );
    assert_eq!(
        ReleaseError::OwnPlace(gone()).to_string(),
        "prw's own place is not known: gone"
    );
    assert_eq!(
        HookError::OwnPlace(gone()).to_string(),
        "prw's own place is not known: gone"
    );
    assert_eq!(
        SkillsError::NoHome.to_string(),
        "your home folder is not known"
    );
    assert_eq!(
        ReleaseError::NotFound.to_string(),
        "the release's skills are not found: set PRW_RELEASE_DIR"
    );
    assert_eq!(
        said(Error::from(SkillsError::File {
            path: path(),
            why: gone()
        })),
        "/a/b: gone"
    );
    assert_eq!(
        said(
            SkillsError::Io {
                step: "the skill is not read",
                why: gone()
            }
            .into()
        ),
        "the skill is not read: gone"
    );
    assert_eq!(
        said(Error::NotMade {
            path: path(),
            why: gone()
        }),
        "/a/b is not made: gone"
    );
    assert_eq!(
        said(Error::NotRemoved {
            path: path(),
            why: gone()
        }),
        "/a/b is not removed: gone"
    );
    assert_eq!(
        said(Error::NotPurging(path())),
        "the state folder /a/b is the root, it is or holds your home folder, or its real place is not known: nothing was removed. You can still uninstall and keep your settings (--keep in a terminal)."
    );
    assert_eq!(
        said(Error::NotOnlyOurs {
            folder: path(),
            yours: "letter.txt".into()
        }),
        "/a/b holds files that are not PR Watch's (letter.txt): nothing was removed. Remove PR Watch's files there by hand, or keep your settings (--keep in a terminal)."
    );
    assert_eq!(
        said(Error::NotAStateFolder(path())),
        "/a/b is not a state folder of PR Watch: it has no config.json and no pr-watch.db. Nothing was removed. Check the folder you named."
    );
    assert_eq!(
        said(Error::from(HookError::Misshaped(path()))),
        "/a/b has hooks that are not shaped as Claude Code's settings"
    );
    assert_eq!(
        said(Error::Missing {
            what: "GitHub CLI".into(),
            fix: "brew install gh".into()
        }),
        "GitHub CLI not found; install it: brew install gh"
    );
    assert_eq!(
        said(Error::NotSignedIn {
            host: "github.com".into(),
            why: "no token".into()
        }),
        "not signed in to github.com (no token): paste a token in Settings › Accounts"
    );
    assert_eq!(
        said(Error::BadConfig {
            field: "me".into(),
            why: "not valid".into()
        }),
        "config.json is not written: me: not valid"
    );
    assert_eq!(
        said(Error::from(SkillsError::Skill {
            name: "prw-x".into(),
            step: "not linked".into(),
            why: gone()
        })),
        "skill prw-x: not linked: gone"
    );
    assert_eq!(said(Error::from(SkillsError::WhichSkill)), "Which skill?");
    assert_eq!(said(Error::from(SkillsError::WhichFile)), "Which file?");
}
