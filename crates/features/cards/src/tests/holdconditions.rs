use super::*;
use prw_core::config::Settings;

fn linked(mut list: Vec<HoldConditionState>) -> Vec<HoldConditionState> {
    let settings = Settings::from(json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}));
    HoldConditions::link(&mut list, &settings.watched());
    list
}

#[test]
fn a_condition_naming_a_pr_of_a_watched_repo_gets_its_url() {
    let list = linked(vec![
        HoldConditionState {
            pr: Some(HoldPrState {
                key: "orders#5".into(),
                ..HoldPrState::default()
            }),
            ..HoldConditionState::default()
        },
        HoldConditionState {
            names: vec![HoldPrState {
                key: "orders#6".into(),
                ..HoldPrState::default()
            }],
            ..HoldConditionState::default()
        },
    ]);

    assert_eq!(
        list[0].pr.as_ref().unwrap().url,
        "https://github.com/acme/orders/pull/5"
    );
    assert_eq!(
        list[1].names[0].url,
        "https://github.com/acme/orders/pull/6"
    );
}

#[test]
fn a_condition_naming_a_pr_of_an_unknown_repo_gets_no_url() {
    let list = linked(vec![
        HoldConditionState {
            pr: Some(HoldPrState {
                key: "billing#5".into(),
                ..HoldPrState::default()
            }),
            ..HoldConditionState::default()
        },
        HoldConditionState {
            names: vec![HoldPrState {
                key: "billing#6".into(),
                ..HoldPrState::default()
            }],
            ..HoldConditionState::default()
        },
    ]);

    assert_eq!(list[0].pr.as_ref().unwrap().url, "");
    assert_eq!(list[1].names[0].url, "");
}
