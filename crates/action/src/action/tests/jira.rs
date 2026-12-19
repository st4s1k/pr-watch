use super::*;
use prw_types::binary::Binary;
use prw_types::failure::usage;

#[test]
fn a_word_of_jira_parses_into_its_ticket_and_its_own_fields() {
    assert_eq!(parse(&["login"]), Ok(JiraWord::Login));
    assert_eq!(parse(&["credential"]), Ok(JiraWord::Credential));
    assert_eq!(
        parse(&["search", "SHP-768"]),
        Ok(JiraWord::Search("SHP-768"))
    );
    assert_eq!(
        parse(&["fetch", "SHOP-12"]),
        Ok(JiraWord::Fetch {
            key: "SHOP-12",
            file: None
        })
    );
    assert_eq!(
        parse(&["transition", "SHOP-12", "31"]),
        Ok(JiraWord::Transition {
            key: "SHOP-12",
            id: Some("31")
        })
    );
    assert_eq!(
        parse(&["description", "SHOP-12", "put", "body.md"]),
        Ok(JiraWord::DescriptionPut {
            key: "SHOP-12",
            file: "body.md"
        })
    );
    assert_eq!(
        parse(&["row", "SHOP-12", "orders#207"]),
        Ok(JiraWord::Row {
            key: "SHOP-12",
            pr: "orders#207",
            file: None
        })
    );
    assert_eq!(
        parse(&["row", "SHOP-12", "orders#207", "row.md"]),
        Ok(JiraWord::Row {
            key: "SHOP-12",
            pr: "orders#207",
            file: Some("row.md")
        })
    );
    assert_eq!(
        parse(&["changes", "SHOP-12", "SHOP-13"]),
        Ok(JiraWord::Changes(&["SHOP-12", "SHOP-13"]))
    );
}

#[test]
fn any_other_shape_parses_into_the_line_that_says_how_jira_is_written() {
    for rest in [
        &[][..],
        &["root"],
        &["search"],
        &["fetch", "SHOP-12", "a", "b"],
        &["description", "SHOP-12", "drop", "body.md"],
        &["board"],
    ] {
        assert_eq!(
            parse(rest),
            Err(usage(format!(
                "that is not how ticket-workflow jira is written: {}",
                Binary::said(WORDS)
            ))),
            "{rest:?}"
        );
    }
}

#[test]
fn parent_and_assign_parse() {
    assert_eq!(
        parse(&["parent", "SHOP-12", "SHOP-1"]),
        Ok(JiraWord::Parent {
            key: "SHOP-12",
            parent: "SHOP-1"
        })
    );
    assert_eq!(
        parse(&["assign", "SHOP-12", "Dora Kay"]),
        Ok(JiraWord::Assign {
            key: "SHOP-12",
            who: "Dora Kay"
        })
    );
    assert_eq!(
        parse(&["sprint", "SHOP-12", "active"]),
        Ok(JiraWord::Sprint {
            key: "SHOP-12",
            sprint: "active"
        })
    );
    assert_eq!(
        parse(&["sprint", "SHOP-12", "Sprint 42"]),
        Ok(JiraWord::Sprint {
            key: "SHOP-12",
            sprint: "Sprint 42"
        })
    );
    for rest in [
        &["assign", "SHOP-12"][..],
        &["parent", "SHOP-12"],
        &["sprint", "SHOP-12"],
    ] {
        assert_eq!(
            parse(rest),
            Err(usage(format!(
                "that is not how ticket-workflow jira is written: {}",
                Binary::said(WORDS)
            ))),
            "{rest:?}"
        );
    }
}
