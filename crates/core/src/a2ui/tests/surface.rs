use super::*;
use serde_json::json;

fn message(line: Value) -> Message {
    Message::of(line).unwrap_or_else(|why| panic!("{why}"))
}

fn created() -> Message {
    message(
        json!({"version": "1.0", "createSurface": {"surfaceId": "draft", "catalogId": "basic",
        "components": [
            {"id": "root", "component": "Column", "children": ["title"]},
            {"id": "title", "component": "Text", "text": {"@path": "/draft/title"}}
        ],
        "dataModel": {"draft": {"title": "Add the void flag", "type": "Task"}}}}),
    )
}

#[test]
fn a_surface_folds_its_components_and_a_data_update_changes_one_value() {
    let later = message(
        json!({"version": "1.0", "updateComponents": {"surfaceId": "draft",
        "components": [{"id": "title", "component": "Text", "text": "Void flag", "variant": "h2"}]}}),
    );
    let data = message(
        json!({"version": "1.0", "updateDataModel": {"surfaceId": "draft",
        "path": "/draft/title", "value": "Add the void flag to orders"}}),
    );

    let surface = Surface::of(&[created(), later, data]);

    assert_eq!(surface.catalog_id, "basic");
    assert_eq!(
        surface.root().map(|root| &root["component"]),
        Some(&json!("Column"))
    );
    assert_eq!(
        surface.component("title").map(|title| &title["variant"]),
        Some(&json!("h2"))
    );
    assert_eq!(
        surface.data(),
        &json!({"draft": {"title": "Add the void flag to orders", "type": "Task"}})
    );
}

#[test]
fn a_data_update_makes_the_keys_its_path_lacks() {
    let deep = message(
        json!({"version": "1.0", "updateDataModel": {"surfaceId": "draft",
        "path": "/jira/needs/0", "value": "sprint"}}),
    );
    let gone = message(
        json!({"version": "1.0", "updateDataModel": {"surfaceId": "draft",
        "path": "/draft/type", "value": null}}),
    );

    let surface = Surface::of(&[created(), deep, gone]);

    assert_eq!(
        surface.data(),
        &json!({"draft": {"title": "Add the void flag"}, "jira": {"needs": {"0": "sprint"}}})
    );
}

#[test]
fn a_data_update_with_no_path_replaces_the_whole_model_and_delete_empties_it() {
    let whole = message(
        json!({"version": "1.0", "updateDataModel": {"surfaceId": "draft", "value": {"a": 1}}}),
    );
    let delete = message(json!({"version": "1.0", "deleteSurface": {"surfaceId": "draft"}}));

    assert_eq!(
        Surface::of(&[created(), whole.clone()]).data(),
        &json!({"a": 1})
    );
    assert_eq!(Surface::of(&[created(), whole, delete]), Surface::default());
}
