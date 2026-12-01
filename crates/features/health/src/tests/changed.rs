use super::*;
use serde_json::json;

fn answer(checks: &[(&str, &str)]) -> Value {
    let rows: Vec<Value> = checks
        .iter()
        .map(|(id, level)| json!({"id": id, "level": level, "name": format!("Name {id}"), "text": "ok", "fix": ""}))
        .collect();
    json!({"ok": true, "checks": rows})
}

fn ids(moved: &[Value]) -> Vec<&str> {
    moved
        .iter()
        .map(|check| check["id"].as_str().unwrap())
        .collect()
}

#[test]
fn a_check_that_moved_is_listed_by_what_changed_then_what_came_then_what_went() {
    let before = answer(&[("a", "green"), ("b", "green"), ("c", "green")]);
    let after = answer(&[("a", "green"), ("b", "red"), ("d", "green")]);
    let moved = Changed::between(&before, &after);
    assert_eq!(
        ids(&moved),
        ["b", "d", "c"],
        "b changed colour, d came, c went: not a, which stayed"
    );
    assert_eq!(
        moved[0]["name"], "Name b",
        "it carries the name the line says"
    );
}

#[test]
fn nothing_moved_gives_an_empty_list() {
    let same = answer(&[("a", "green"), ("b", "amber")]);
    assert_eq!(
        Changed::between(&same, &same),
        Vec::<serde_json::Value>::new()
    );
}

#[test]
fn words_that_moved_with_the_colour_unchanged_are_no_change() {
    let before = answer(&[("a", "green")]);
    let mut after = answer(&[("a", "green")]);
    after["checks"][0]["text"] = json!("ok, checked 14:41");
    assert!(
        Changed::between(&before, &after).is_empty(),
        "the words carry times that move at every check"
    );
}

#[test]
fn an_answer_without_checks_has_none_to_compare() {
    let before = answer(&[("a", "green")]);
    let none = json!({"ok": true});
    assert_eq!(ids(&Changed::between(&before, &none)), ["a"], "all went");
    assert_eq!(
        Changed::between(&none, &none),
        Vec::<serde_json::Value>::new()
    );
}
