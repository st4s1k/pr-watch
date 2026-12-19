use super::*;
use crate::fake::config;
use crate::temp::Temp;
use std::fs;
use std::path::PathBuf;

fn standin(temp: &Temp, name: &str, body: &str) -> PathBuf {
    let path = temp.0.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write standin");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod standin");
    }
    path
}

#[test]
fn a_missing_or_failing_credential_program_is_no_login_in_one_line() {
    let temp = Temp::new();
    let missing = temp.0.join("missing-ticket-workflow");
    let failing = standin(&temp, "fail-tw", "echo 'no Jira login saved' >&2\nexit 1");
    let partial = standin(&temp, "partial-tw", "echo 'JIRA_EMAIL=me@example.com'");

    for program in [&missing, &failing, &partial] {
        for site in ["", "https://jira.example"] {
            let Err(Fail::NoLogin(line)) = Jira::open_with(program, &config(site)) else {
                panic!("a login with failing/missing credential program");
            };
            assert_eq!(line, NO_LOGIN);
            assert!(!line.contains('\n'));
        }
    }
}

#[test]
fn the_site_is_the_credential_programs_else_the_configs() {
    let temp = Temp::new();
    let with_site = standin(
        &temp,
        "tw-site",
        "printf 'JIRA_SITE=https://one.example/\\nJIRA_EMAIL=me@example.com\\nJIRA_TOKEN=t\\n'",
    );
    let jira = Jira::open_with(&with_site, &config("https://two.example")).expect("a login");
    assert_eq!(jira.site(), "https://one.example");

    let empty_site = standin(
        &temp,
        "tw-nosite",
        "printf 'JIRA_SITE=\\nJIRA_EMAIL=me@example.com\\nJIRA_TOKEN=t\\n'",
    );
    let jira = Jira::open_with(&empty_site, &config("https://two.example/")).expect("a login");
    assert_eq!(jira.site(), "https://two.example");
    assert!(matches!(
        Jira::open_with(&empty_site, &config("")),
        Err(Fail::NoLogin(_))
    ));
}

#[test]
fn places_checks_app_bundle_resources_for_every_edition() {
    for edition in ["PR Watch (Dev).app", "PR Watch Plus.app", "PR Watch.app"] {
        let expected =
            format!("/Applications/{edition}/Contents/Resources/pr-watch/bin/ticket-workflow");
        assert!(PLACES.contains(&expected.as_str()), "missing {expected}");
    }
    for win in [
        "C:\\Program Files\\PR Watch (Dev)\\bin\\ticket-workflow.exe",
        "C:\\Program Files\\PR Watch Plus\\bin\\ticket-workflow.exe",
        "C:\\Program Files\\PR Watch\\bin\\ticket-workflow.exe",
    ] {
        assert!(PLACES.contains(&win), "missing {win}");
    }
    assert!(
        PLACES
            .iter()
            .all(|place| !place.contains("Contents/MacOS/ticket-workflow")),
        "{PLACES:?}"
    );
}
