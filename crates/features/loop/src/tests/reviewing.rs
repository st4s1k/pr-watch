use super::LastSwitches;
use prw_core::config::Settings;
use serde_json::{json, Value};

struct Config {
    review: bool,
    private: bool,
    rebase: bool,
    reviewed: &'static [&'static str],
}

const ONLY_REVIEWS: Config = Config {
    review: true,
    private: false,
    rebase: false,
    reviewed: &[],
};

const ALL_ON: Config = Config {
    review: true,
    private: true,
    rebase: true,
    reviewed: &["orders"],
};

fn said(switches: &mut LastSwitches, config: &Config) -> Vec<String> {
    let repos: Vec<Value> = ["billing", "orders"]
        .iter()
        .map(|name| {
            json!({"repo": format!("acme/{name}"),
                   "auto_review": config.reviewed.contains(name)})
        })
        .collect();
    switches.look(&Settings::from(json!({
        "auto_review": {"on": config.review, "mine": {"on": config.private}},
        "auto_rebase": {"on": config.rebase},
        "repos": repos,
    })))
}

fn after(before: &Config) -> LastSwitches {
    let mut switches = LastSwitches::default();
    said(&mut switches, before);
    switches
}

fn reviewing(reviewed: &'static [&'static str]) -> Config {
    Config {
        reviewed,
        ..ONLY_REVIEWS
    }
}

const NOTHING: [&str; 0] = [];

#[test]
fn the_first_look_turns_nothing_on() {
    assert_eq!(said(&mut LastSwitches::default(), &ALL_ON), NOTHING);
}

#[test]
fn a_repo_turned_on_is_said_once_and_a_second_switch_adds_none() {
    let mut switches = after(&reviewing(&["orders"]));
    let both = reviewing(&["orders", "billing"]);
    assert_eq!(
        said(&mut switches, &both),
        ["Automatic review on for billing"]
    );
    assert_eq!(said(&mut switches, &both), NOTHING);
}

#[test]
fn a_repo_turned_off_and_on_again_is_said_again() {
    let mut switches = after(&reviewing(&["orders"]));
    assert_eq!(said(&mut switches, &reviewing(&[])), NOTHING);
    assert_eq!(
        said(&mut switches, &reviewing(&["orders"])),
        ["Automatic review on for orders"]
    );
}

#[test]
fn all_turned_on_says_every_repo() {
    let mut switches = after(&reviewing(&[]));
    assert_eq!(
        said(&mut switches, &reviewing(&["orders", "billing"])),
        ["Automatic review on for billing, orders"]
    );
}

#[test]
fn private_review_turned_on_is_said_once_and_off_says_nothing() {
    let on = Config {
        private: true,
        ..ONLY_REVIEWS
    };
    let mut switches = after(&ONLY_REVIEWS);
    assert_eq!(said(&mut switches, &on), ["Private review on"]);
    assert_eq!(said(&mut switches, &on), NOTHING);
    assert_eq!(said(&mut switches, &ONLY_REVIEWS), NOTHING);
}

#[test]
fn auto_rebase_turned_on_is_said_once_and_off_says_nothing() {
    let on = Config {
        rebase: true,
        ..ONLY_REVIEWS
    };
    let mut switches = after(&ONLY_REVIEWS);
    assert_eq!(said(&mut switches, &on), ["Auto-rebase on"]);
    assert_eq!(said(&mut switches, &on), NOTHING);
    assert_eq!(said(&mut switches, &ONLY_REVIEWS), NOTHING);
}

#[test]
fn private_review_waits_for_automatic_review_and_comes_on_under_its_name() {
    let no_reviews = Config {
        review: false,
        private: false,
        ..ALL_ON
    };
    let private_alone = Config {
        review: false,
        ..ALL_ON
    };
    let mut switches = after(&no_reviews);
    assert_eq!(said(&mut switches, &private_alone), NOTHING);
    assert_eq!(
        said(&mut switches, &ALL_ON),
        ["Automatic review on for orders"]
    );
}

fn said_with_rules(switches: &mut LastSwitches, on: bool, rules: &Value) -> Vec<String> {
    switches.look(&Settings::from(json!({
        "auto_review": {"on": on, "mine": {"on": false}},
        "repos": [{"repo": "acme/orders"}],
        "rules": rules,
    })))
}

fn after_rules(rules: &Value) -> LastSwitches {
    let mut switches = LastSwitches::default();
    assert_eq!(said_with_rules(&mut switches, false, rules), NOTHING);
    switches
}

#[test]
fn a_new_rule_that_starts_reviews_is_said_once_and_names_whom_it_is_for() {
    for (rule, whom) in [
        (json!({"author": "lena", "review_level": "full"}), "lena"),
        (json!({"group": "core", "review_level": "comments"}), "core"),
        (json!({"repo": "orders", "review_level": "full"}), "orders"),
        (
            json!({"repo": "orders", "author": "lena", "review_level": "full"}),
            "orders · lena",
        ),
    ] {
        let mut switches = after_rules(&json!([]));
        let added = json!([rule]);
        assert_eq!(
            said_with_rules(&mut switches, false, &added),
            [format!("Automatic review on for {whom}")]
        );
        assert_eq!(said_with_rules(&mut switches, false, &added), NOTHING);
        assert_eq!(said_with_rules(&mut switches, false, &json!([])), NOTHING);
    }
}

#[test]
fn a_rule_is_said_when_its_level_starts_reviews_and_not_before() {
    let rule = |level: &str| json!([{"author": "lena", "review_level": level}]);
    let mut switches = after_rules(&rule("none"));
    assert_eq!(said_with_rules(&mut switches, false, &rule("ask")), NOTHING);
    assert_eq!(
        said_with_rules(&mut switches, false, &rule("comments")),
        ["Automatic review on for lena"]
    );
    assert_eq!(
        said_with_rules(&mut switches, false, &rule("full")),
        NOTHING
    );
}

#[test]
fn a_rule_that_moves_or_changes_another_field_says_nothing() {
    let lena = json!({"author": "lena", "review_level": "full"});
    let core = json!({"group": "core", "review_level": "full"});
    let approves = json!({"author": "lena", "review_level": "full", "auto_approve": true});
    let mut switches = after_rules(&json!([lena, core]));
    for rules in [json!([core, lena]), json!([core, approves])] {
        assert_eq!(said_with_rules(&mut switches, false, &rules), NOTHING);
    }
}

#[test]
fn a_repo_turned_on_with_a_new_rule_is_said_first_in_one_line() {
    let mut switches = after_rules(&json!([]));
    let rules = json!([{"author": "lena", "review_level": "full"}]);
    assert_eq!(
        said_with_rules(&mut switches, true, &rules),
        ["Automatic review on for orders, lena"]
    );
}
