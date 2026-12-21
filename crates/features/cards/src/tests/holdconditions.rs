use super::*;
use prw_core::config::Settings;

fn linked(mut list: Vec<Value>) -> Vec<Value> {
    let settings = Settings::from(json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}));
    HoldConditions::link(&mut list, &settings.watched());
    list
}

#[test]
fn a_condition_naming_a_pr_of_a_watched_repo_gets_its_url() {
    let list = linked(vec![
        json!({"pr": {"key": "orders#5"}}),
        json!({"names": [{"key": "orders#6"}]}),
    ]);

    assert_eq!(
        list[0]["pr"]["url"],
        "https://github.com/acme/orders/pull/5"
    );
    assert_eq!(
        list[1]["names"][0]["url"],
        "https://github.com/acme/orders/pull/6"
    );
}

#[test]
fn a_condition_naming_a_pr_of_an_unknown_repo_gets_no_url() {
    let list = linked(vec![
        json!({"pr": {"key": "billing#5"}}),
        json!({"names": [{"key": "billing#6"}]}),
    ]);

    assert_eq!(list[0]["pr"]["url"], "");
    assert_eq!(list[1]["names"][0]["url"], "");
}

#[test]
fn an_empty_list_stays_empty() {
    assert_eq!(linked(Vec::new()), Vec::<Value>::new());
}
