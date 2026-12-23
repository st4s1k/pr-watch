use serde_json::{json, Value};

use super::*;
use crate::mineitems::MineItems;

fn change(id: &str, state: &str, said: &str) -> Item {
    Item {
        id: id.into(),
        kind: "change".into(),
        state: state.into(),
        word: String::new(),
        detail: ItemDetail::default(),
        said: said.into(),
        what: format!("what {id} asks"),
        closed: String::new(),
        found: String::new(),
    }
}

fn all_states() -> Items {
    Items(vec![
        change("c-open", "open", ""),
        change("c-staged-empty", "staged", ""),
        change("c-staged-said", "staged", "renamed"),
        change("c-pushed-empty", "pushed", ""),
        change("c-fixed-empty", "fixed_locally", ""),
        change("c-done-empty", "done", ""),
        change("c-left", "left_as_is", ""),
        change("c-not-relevant", "not_relevant", ""),
    ])
}

fn handed_of(items: &Items, id: &str) -> HandedChange {
    items.handed().into_iter().find(|one| one.id == id).unwrap()
}

fn ids(items: Vec<crate::mineitems::Item>) -> Vec<String> {
    items.into_iter().map(|item| item.id).collect()
}

#[test]
fn a_handed_change_is_open_only_in_state_open() {
    let items = all_states();
    for item in items.iter() {
        let open = handed_of(&items, &item.id).open;
        assert_eq!(open, item.state == "open", "{}", item.id);
    }
}

#[test]
fn a_change_that_is_not_open_has_a_word_whatever_its_note() {
    let items = all_states();
    for item in items.iter().filter(|item| item.state != "open") {
        let one = handed_of(&items, &item.id);
        assert!(
            one.done.is_some() || one.closed.is_some(),
            "{} has no word: {one:?}",
            item.id
        );
    }
    assert_eq!(
        handed_of(&items, "c-staged-empty").done.unwrap().did,
        "no note"
    );
    assert_eq!(
        handed_of(&items, "c-staged-said").done.unwrap().did,
        "renamed"
    );
    assert!(!handed_of(&items, "c-pushed-empty").done.unwrap().pushed);
    assert_eq!(
        handed_of(&items, "c-left").closed.as_deref(),
        Some("left as is")
    );
}

#[test]
fn the_card_lists_the_open_change_and_settles_every_other_one() {
    let items = all_states();
    let handed: Vec<Value> = items.handed().iter().map(HandedChange::json).collect();
    let pr = json!({"handed": handed});
    let mine = MineItems::of(&pr);
    let open: Vec<String> = ids(mine.open());
    assert_eq!(open, ["c-open"]);
    let mut settled = ids(mine.settled());
    settled.sort();
    let mut expected: Vec<String> = items
        .iter()
        .filter(|item| item.state != "open")
        .map(|item| item.id.clone())
        .collect();
    expected.sort();
    assert_eq!(settled, expected);
}
