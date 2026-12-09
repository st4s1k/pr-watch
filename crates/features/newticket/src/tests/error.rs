use crate::Error;

#[test]
fn the_newticket_errors_keep_their_words() {
    let said = |error: Error| error.to_string();
    assert_eq!(
        said(Error::from(prw_store::store::SqlError::InvalidQuery)),
        format!("pr-watch.db: {}", prw_store::store::SqlError::InvalidQuery)
    );
    assert_eq!(
        said(Error::from(prw_core::jira::Fail::Failed {
            status: None,
            line: "Jira said no".into()
        })),
        "Jira said no"
    );
    assert_eq!(said(Error::NotANumber("x".into())), "\"x\" is not a number");
    assert_eq!(
        said(Error::NoSprintField),
        "this ticket type's create screen has no Sprint field"
    );
    assert_eq!(
        said(Error::NoTicketType {
            project: "SHOP".into(),
            type_name: "Epic".into(),
            has: "Task, Bug".into()
        }),
        "SHOP has no ticket type Epic; it has: Task, Bug"
    );
    assert_eq!(
        said(Error::NoLinkKind {
            kind: "likes".into(),
            has: "blocks".into()
        }),
        "Jira has no link called \"likes\"; it has: blocks"
    );
    assert_eq!(
        said(Error::NotNameValue("x".into())),
        "\"x\" is not name=value"
    );
    assert_eq!(
        said(Error::LinkTakes),
        "link= takes \"<kind> <KEY>\", for example \"is blocked by SHOP-12\""
    );
    assert_eq!(said(Error::UnlinkTakesKey), "unlink= takes a ticket key");
    assert_eq!(
        said(Error::NotAField {
            name: "x".into(),
            fields: "a, b".into()
        }),
        "x is not a field of the draft; its fields: a, b, link, unlink, customfield_<n>"
    );
    assert_eq!(
        said(Error::TakesKey("parent".into())),
        "parent takes a ticket key such as SHOP-12"
    );
    assert_eq!(
        said(Error::ProjectTakesKey),
        "project takes the project's key such as SHOP"
    );
    assert_eq!(
        String::from(Error::NoSprintField),
        said(Error::NoSprintField)
    );
}
