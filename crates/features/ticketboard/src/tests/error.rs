use super::*;

#[test]
fn the_ticketboard_errors_keep_their_words() {
    assert_eq!(
        Error::Git(prw_core::GitError::NoGit).to_string(),
        "git is not installed: PR Watch pushes through it"
    );
    assert_eq!(
        Error::NoTicketsFolder {
            here: "arch".into(),
            shown: "/t".into()
        }
        .to_string(),
        "arch has no tickets folder in /t. Type /ticketboard with a ticket key, such as ABC-123."
    );
    assert_eq!(
        Error::NoStoryFolder {
            key: "ABC-1".into(),
            shown: "/t".into()
        }
        .to_string(),
        "ABC-1 has no story folder in /t. Save the export with the jira-ticket skill."
    );
    assert_eq!(
        Error::NoRepoBeside {
            key: "ABC-1".into(),
            service: "shop".into(),
            here: "arch".into()
        }
        .to_string(),
        "ABC-1 belongs to shop, and no repo of that name is beside arch."
    );
}
