use super::*;
use serde_json::json;

#[test]
fn each_of_the_four_messages_reads_from_its_line() {
    let create = Message::of(
        json!({"version": "1.0", "createSurface": {"surfaceId": "draft", "catalogId": "basic"}}),
    );
    let update = Message::of(
        json!({"version": "1.0", "updateComponents": {"surfaceId": "draft",
        "components": [{"id": "root", "component": "Text", "text": "Hi"}]}}),
    );
    let data = Message::of(
        json!({"version": "1.0", "updateDataModel": {"surfaceId": "draft", "path": "/a", "value": null}}),
    );
    let delete = Message::of(json!({"version": "1.0", "deleteSurface": {"surfaceId": "draft"}}));

    assert_eq!(
        create.ok(),
        Some(Message::CreateSurface(CreateSurface {
            surface_id: "draft".into(),
            catalog_id: "basic".into(),
            components: vec![],
            data_model: None,
        }))
    );
    assert_eq!(
        update.ok(),
        Some(Message::UpdateComponents(UpdateComponents {
            surface_id: "draft".into(),
            components: vec![json!({"id": "root", "component": "Text", "text": "Hi"})],
        }))
    );
    assert_eq!(
        data.ok(),
        Some(Message::UpdateDataModel(UpdateDataModel {
            surface_id: "draft".into(),
            path: "/a".into(),
            value: Value::Null,
        }))
    );
    assert_eq!(
        delete.as_ref().ok(),
        Some(&Message::DeleteSurface(DeleteSurface {
            surface_id: "draft".into()
        }))
    );
    assert_eq!(
        delete.ok().map(|one| one.surface_id().to_string()),
        Some("draft".to_string())
    );
}

#[test]
fn a_line_of_another_version_does_not_read() {
    let read = Message::of(json!({"version": "0.9", "deleteSurface": {"surfaceId": "draft"}}));

    assert_eq!(
        read.map_err(|why| why.to_string()),
        Err("version 0.9 is not A2UI 1.0".to_string())
    );
}
