use super::*;

#[test]
fn a_probe_parses_into_its_folder() {
    assert_eq!(parse(&["probe", "."]), Ok(Ticketboard::Probe(".")));
}

#[test]
fn the_jira_forms_parse_into_their_folder_and_ask() {
    assert_eq!(
        parse(&["jira", "a", "{}"]),
        Ok(Ticketboard::Jira {
            folder: "a",
            ask: "{}"
        })
    );
    assert_eq!(
        parse(&["jira-probe", "a", "{\"card\": {}}"]),
        Ok(Ticketboard::JiraProbe {
            folder: "a",
            ask: "{\"card\": {}}"
        })
    );
}

#[test]
fn any_other_form_says_how_it_is_written() {
    let forms: [&[&str]; 8] = [
        &[],
        &["probe"],
        &["probe", "a", "b"],
        &["board"],
        &["jira"],
        &["jira", "a"],
        &["jira-probe"],
        &["jira-probe", "a"],
    ];
    for rest in forms {
        let line = parse(rest).expect_err("not a form of prw ticketboard").line;
        assert_eq!(
            line,
            "that is not how prw ticketboard is written: prw ticketboard probe <folder> | jira <folder> <ask> | jira-probe <folder> <ask>"
        );
    }
}
