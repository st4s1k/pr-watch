use prw_types::failure::Failure;

use super::Error;

#[test]
fn the_reviews_errors_keep_their_words() {
    let failure = Failure {
        code: 1,
        line: "the keep said no".into(),
    };
    assert_eq!(Error::from(failure).to_string(), "the keep said no");
    assert_eq!(
        Error::from("no review runs that can be paused").to_string(),
        "no review runs that can be paused"
    );
    assert_eq!(
        Error::from(prw_core::HostError::NoProgram).to_string(),
        "gh is not installed: PR Watch reads GitHub through it"
    );
    let jira = prw_core::jira::Fail::Refused("no login".into());
    assert_eq!(Error::Jira(jira).to_string(), "Refused(\"no login\")");
}
