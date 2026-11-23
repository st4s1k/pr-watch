use super::*;

#[test]
fn the_ticketboard_errors_keep_their_words() {
    assert_eq!(
        Error::NoGit.to_string(),
        "git is not installed: the board reads branches through it"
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

#[test]
fn a_jira_failure_says_the_cards_words() {
    use crate::jiraapi::Fail;
    let failed = |line: &str| Fail::Failed {
        status: Some(500),
        line: line.into(),
    };
    assert_eq!(
        Error::jira_call(&failed("HTTP 500")).to_string(),
        "Jira did not answer (HTTP 500). The board asks again in 2 minutes."
    );
    let long = Error::jira_call(&failed(&"x".repeat(300))).to_string();
    assert_eq!(
        long,
        format!(
            "Jira did not answer ({}). The board asks again in 2 minutes.",
            "x".repeat(100)
        )
    );
    let no_site = Fail::NoLogin(
        "no Jira login: write JIRA_SITE, JIRA_EMAIL and JIRA_TOKEN in ~/.config/jira/credentials"
            .into(),
    );
    assert_eq!(
        Error::jira_open(&no_site).to_string(),
        "no Jira login: write JIRA_SITE, JIRA_EMAIL and JIRA_TOKEN in ~/.config/jira/credentials"
    );
    assert!(Error::jira_open(&Fail::Refused("HTTP 401".into()))
        .to_string()
        .starts_with("Jira did not answer (HTTP 401)"));
}
