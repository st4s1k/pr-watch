use super::Builder;
use serde_json::json;

#[test]
fn a_start_clears_the_claims_of_builders_over_the_count() {
    let file = std::env::temp_dir().join(format!("prw-builders-{}.json", std::process::id()));
    std::fs::write(&file, r#"{"1":["Own."],"2":["Two."],"3":["C one."]}"#).unwrap();
    let _ = Builder::new(Some((file.clone(), "1".into())), 2);
    let record: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let _ = std::fs::remove_file(&file);
    assert_eq!(record, json!({"1": [], "2": ["Two."]}));
}

#[test]
fn the_other_builder_holds_an_item_by_any_of_its_pieces() {
    let record = json!({"1": ["First one.", "A pair · Its part"], "2": ["Second one"]});
    let record = record.as_object().unwrap();
    assert!(Builder::taken_by(record, "2", "First one") && !Builder::taken_by(record, "1", "First one."));
    assert!(Builder::taken_by(record, "2", "Its part.") && Builder::taken_by(record, "1", "Second one. · Other"));
    assert!(!Builder::taken_by(record, "2", "Third one.") && !Builder::taken_by(json!({"1": "no list"}).as_object().unwrap(), "2", "no list"));
}

#[test]
fn taken_by_other_ignores_own_shipping() {
    let file = std::env::temp_dir().join(format!("prw-builders-other-{}.json", std::process::id()));
    std::fs::write(&file, r#"{"1":["Mine."],"2":["Other."]}"#).unwrap();
    let builder = Builder::new(Some((file.clone(), "1".into())), 2);
    assert!(!builder.taken_by_other("Mine."));
    assert!(builder.taken("Mine.", "Mine."));
    assert!(builder.taken_by_other("Other."));
    assert!(builder.taken("Mine.", "Other."));
    assert!(!builder.taken_by_other("Free."));
    assert!(!builder.taken("Mine.", "Free."));
    let _ = std::fs::remove_file(&file);
}
