use super::*;

#[test]
fn the_cut_catalog_keeps_only_the_listed_components_and_functions() {
    let basic = json!({
        "catalogId": "basic",
        "instructions": "theirs",
        "components": {"Text": {}, "Video": {}, "Button": {}},
        "functions": {"required": {}, "formatDate": {}},
        "$defs": {
            "anyComponent": {"oneOf": [
                {"$ref": "#/components/Text"}, {"$ref": "#/components/Video"}, {"$ref": "#/components/Button"}
            ]},
            "anyFunction": {"oneOf": [{"$ref": "#/functions/required"}, {"$ref": "#/functions/formatDate"}]}
        }
    });
    let cut = Drawn::catalog(basic, "ours");
    let names = |key: &str| -> Vec<String> {
        cut[key]
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    };
    assert_eq!(names("components"), vec!["Button", "Text"]);
    assert_eq!(names("functions"), vec!["required"]);
    assert_eq!(
        cut["$defs"]["anyComponent"]["oneOf"],
        json!([{"$ref": "#/components/Text"}, {"$ref": "#/components/Button"}])
    );
    assert_eq!(
        cut["$defs"]["anyFunction"]["oneOf"],
        json!([{"$ref": "#/functions/required"}])
    );
    assert_eq!(cut["instructions"], "ours");
    assert_eq!(cut["catalogId"], "basic");
    assert!(cut["description"]
        .as_str()
        .unwrap_or_default()
        .contains("PR Watch"));
}
