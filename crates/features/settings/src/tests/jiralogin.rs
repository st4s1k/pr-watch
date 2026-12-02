use prw_core::jira::Fail;
use prw_core::jirarest::MockJiraRest;

use super::JiraLogin;

fn asked(answer: fn() -> Result<String, Fail>) -> (bool, String) {
    let mut jira = MockJiraRest::new();
    jira.expect_me().returning(answer);
    JiraLogin::who(Ok(&jira))
}

#[test]
fn a_login_jira_takes_says_who_it_is() {
    assert_eq!(
        asked(|| Ok("Octo Reviewer".into())),
        (true, "Connected as Octo Reviewer".into())
    );
}

#[test]
fn a_refused_login_names_its_code_and_says_to_use_the_work_email() {
    assert_eq!(
        asked(|| Err(Fail::Refused("Jira said HTTP 403 Forbidden".into()))),
        (
            false,
            "HTTP 403: Jira refused this email and token. Use your work email. A personal address fails even with a good token.".into()
        )
    );
    let (_, line) = asked(|| Err(Fail::Refused("Unauthorized".into())));
    assert!(line.starts_with("HTTP 401: Jira refused"), "{line}");
}

#[test]
fn a_site_where_no_jira_answers_says_to_write_only_its_address() {
    assert_eq!(
        asked(|| Err(Fail::Failed {
            status: Some(404),
            line: "Not Found".into()
        })),
        (
            false,
            "HTTP 404: no Jira answers at this Site. Write only its address, e.g. https://acme.atlassian.net.".into()
        )
    );
}

#[test]
fn any_other_failure_keeps_its_own_line() {
    assert_eq!(
        asked(|| Err(Fail::Failed {
            status: None,
            line: "no network".into()
        })),
        (false, "no network".into())
    );
}

#[test]
fn a_jira_that_could_not_be_built_says_why() {
    let fail = Fail::NoLogin("no Jira login saved".into());
    assert_eq!(
        JiraLogin::who(Err(&fail)),
        (false, "no Jira login saved".into())
    );
}
