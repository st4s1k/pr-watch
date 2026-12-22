use crate::uninstall::{AppFate, Removed, UninstallAsk};
use serde_json::json;

#[test]
fn an_uninstall_ask_is_sent_as_keep_and_in_app_only() {
    let ask = UninstallAsk {
        keep: true,
        in_app: true,
    };

    let sent = serde_json::to_value(ask).unwrap();

    let mut keys: Vec<&str> = sent
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["inApp", "keep"]);
}

#[test]
fn an_answer_that_does_not_say_what_happens_to_the_app_means_it_goes() {
    let fate = |answer| serde_json::from_value::<Removed>(answer).unwrap().app;

    assert_eq!(fate(json!({"lines": [], "left": []})), AppFate::Goes);
    assert_eq!(fate(json!({"app": null})), AppFate::Goes);
    assert_eq!(fate(json!({"app": "stays"})), AppFate::Stays);
}
