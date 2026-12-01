use mockall::predicate::eq;
use prw_core::jirarest::MockJiraRest;

use super::*;

#[test]
fn a_description_is_put_once_as_the_document_it_is() {
    let description = json!({"type": "doc", "version": 1, "content": []});
    let mut rest = MockJiraRest::new();
    rest.expect_site().returning(|| "https://jira.test".into());
    rest.expect_put()
        .with(
            eq("/rest/api/3/issue/PRJ-1"),
            eq(json!({"fields": {"description": description}})),
        )
        .times(1)
        .returning(|_, _| Ok(Value::Null));
    let said = Description {
        rest: &rest,
        key: "PRJ-1",
    }
    .replace(&description)
    .unwrap();
    assert_eq!(said, "204 https://jira.test/browse/PRJ-1\n");
}

#[test]
fn a_description_is_saved_to_the_file() {
    let mut rest = MockJiraRest::new();
    rest.expect_get()
        .with(eq("/rest/api/3/issue/PRJ-1?fields=description"))
        .returning(|_| Ok(json!({"fields": {"description": {"type": "doc"}}})));
    let file = std::env::temp_dir().join(format!("prw-description-{}.json", std::process::id()));
    let path = file.to_string_lossy().into_owned();
    Description {
        rest: &rest,
        key: "PRJ-1",
    }
    .save(&path)
    .unwrap();
    let saved: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved, json!({"type": "doc"}));
    let _ = fs::remove_file(file);
}
