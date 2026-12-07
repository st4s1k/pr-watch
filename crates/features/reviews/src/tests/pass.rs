use super::*;
use prw_store::pass::def;

#[test]
fn the_table_is_whole() {
    table().check().unwrap();
}

#[test]
fn the_pass_limits() {
    let settings = prw_core::config::Settings::from(serde_json::json!({}));
    let minutes = |state| def(state).minutes(&settings);
    assert_eq!(
        minutes(Pass::Queued),
        None,
        "a queued pass may wait for a hold"
    );
    assert_eq!(minutes(Pass::Running), Some(30), "the setting's minutes");
    assert_eq!(minutes(Pass::Paused), Some(15));
}
