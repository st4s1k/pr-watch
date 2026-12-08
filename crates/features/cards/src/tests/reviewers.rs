use prw_pr::picture::{AskEvent, Picture, Review};
use prw_pr::pr::Pr;
use serde_json::{json, Value};

use super::ReviewersRow;
use crate::ask_notes::DefaultGroup;
use crate::onecard::card;

const GROUP: &str = "team-api";

fn row(pic: Picture) -> Value {
    let mut card = card(Pr::InReview, "", pic);
    let logins = vec!["mira-k".to_string(), "dan".into(), "me".into()];
    card.asking.groups = [(GROUP.to_string(), logins.clone())].into();
    card.asking.default = Some(DefaultGroup {
        name: GROUP.into(),
        logins,
        own: false,
    });
    ReviewersRow::of(&card, 0).json()
}

fn pic(requested: &[&str]) -> Picture {
    Picture {
        author: "me".into(),
        head: "abc1234".parse().ok(),
        requested: requested.iter().map(ToString::to_string).collect(),
        ..Picture::default()
    }
}

#[test]
fn approval_kept_as_tick() {
    let mut pic = pic(&["dan"]);
    pic.reviews = vec![Review {
        by: "rex".into(),
        state: "APPROVED".into(),
        head: "abc1234".parse().ok(),
        ..Review::default()
    }];
    assert_eq!(
        row(pic)["people"],
        json!([{"login": "dan", "approved": false}, {"login": "rex", "approved": true}])
    );
}

#[test]
fn taken_off_offers_undo() {
    let mut pic = pic(&["dan"]);
    pic.asks = vec![AskEvent {
        login: "mira-k".into(),
        at: "1970-01-01T00:00:00Z".into(),
        removed: true,
    }];
    let off = row(pic)["off"].clone();
    assert_eq!(off.as_array().unwrap().len(), 1, "{off}");
    assert_eq!(off[0]["login"], "mira-k");
}

#[test]
fn group_add_asks_only_new() {
    let groups = row(pic(&["dan"]))["groups"].clone();
    assert_eq!(
        groups,
        json!([{"name": GROUP, "count": 2, "new": ["mira-k"]}])
    );
}

#[test]
fn nobody_asked_offers_default_group() {
    let row = row(pic(&[]));
    assert_eq!(row["people"], json!([]));
    assert_eq!(
        row["default"],
        json!({"group": GROUP, "count": 2, "own": false})
    );
}
