use prw_store::{keep, store};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

use super::{Level, Reading, LEVEL_NAMES};
use crate::effective;
use prw_types::fresh_dir;

const KEY: &str = "orders#7";

struct World {
    state_dir: StateDir,
    conn: store::Db,
}

impl World {
    fn new(name: &str, config: &Value) -> World {
        let folder = fresh_dir(&format!("prw-level-{name}"));
        let world = World {
            state_dir: StateDir::new(folder),
            conn: store::open(Path::new(":memory:")).unwrap(),
        };
        fs::write(world.state_dir.config(), config.to_string()).unwrap();
        world
    }

    fn switch(&self, on: bool) {
        keep::Keep::on(&self.conn)
            .put_switch(KEY, keep::AUTO_REVIEW, on)
            .unwrap();
    }

    fn level(&self) -> &'static str {
        Level::of_pr(&self.conn, &self.state_dir, KEY, "lena").level
    }
}

fn config(global: Option<&str>) -> Value {
    let mut config = json!({
        "repos": [{"repo": "acme/orders", "name": "orders"}],
        "rules": [{"repo": "orders", "review_level": "none"}],
    });
    if let Some(level) = global {
        config["review_level"] = json!(level);
    }
    config
}

#[test]
fn a_pr_with_no_switch_keeps_the_level_of_its_repo_rule() {
    let world = World::new("none", &config(Some("full")));
    assert_eq!(world.level(), "none");
}

#[test]
fn a_pr_switched_on_takes_the_next_source_down_when_the_rule_says_none() {
    let world = World::new("on", &config(Some("full")));
    world.switch(true);
    assert_eq!(world.level(), "full");
}

#[test]
fn a_pr_switched_on_with_no_level_below_the_rule_is_reviewed_at_comments() {
    let world = World::new("floor", &config(None));
    world.switch(true);
    assert_eq!(world.level(), "comments");
}

#[test]
fn a_pr_switched_off_keeps_the_level_its_rules_give() {
    let world = World::new("off", &config(Some("full")));
    world.switch(false);
    assert_eq!(world.level(), "none");
}

#[test]
fn a_pr_takes_its_level_from_the_settings_it_is_given_not_from_the_file() {
    let world = World::new("held", &config(Some("full")));
    world.switch(true);
    let held = prw_core::config::Settings::of(&world.state_dir);
    fs::write(world.state_dir.config(), config(Some("ask")).to_string()).unwrap();
    assert_eq!(
        Level::of_pr_in(&world.conn, &held, KEY, "lena").level,
        "full"
    );
    assert_eq!(world.level(), "ask");
}

#[test]
fn a_review_that_may_not_approve_names_the_switch_as_settings_does() {
    let world = World::new("switch-name", &config(Some("full")));
    world.switch(true);
    let level = Level::of_pr(&world.conn, &world.state_dir, KEY, "lena");
    assert_eq!(
        level.no_approval(),
        Some("Approve when clear is off: ready for approval")
    );
    assert!(level
        .refuses("approve")
        .is_some_and(|why| why.starts_with("Approve when clear is off for this PR")));
}

fn kinds_strongest_first() -> [Value; 5] {
    [
        json!({"repo": "orders", "author": "lena"}),
        json!({"repo": "orders", "group": "core"}),
        json!({"author": "lena"}),
        json!({"group": "core"}),
        json!({"repo": "orders"}),
    ]
}

fn with(rule: &Value, key: &str, value: impl Into<Value>) -> Value {
    let mut rule = rule.clone();
    rule[key] = value.into();
    rule
}

fn ruled(rules: &[Value]) -> Value {
    json!({
        "auto_review": {"on": true},
        "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/billing", "name": "billing"}],
        "groups": {"core": ["lena"]},
        "rules": rules,
    })
}

fn resolved(config: &Value, repo: &str, login: &str) -> Level {
    Level::resolve(config, repo, login, Reading::Rules)
}

#[test]
fn the_more_specific_rule_wins_then_the_later_one_and_a_repos_own_switch_is_below_its_rules() {
    let kinds = kinds_strongest_first();
    let mut cases: Vec<(String, Value)> = kinds
        .windows(2)
        .map(|pair| {
            let rules = [
                with(&pair[0], "review_level", "full"),
                with(&pair[1], "review_level", "none"),
            ];
            (format!("{} over {}", pair[0], pair[1]), ruled(&rules))
        })
        .collect();
    let repo_rule = ruled(&[with(&kinds[4], "review_level", "full")]);
    cases.push((
        "a repo's rule over everyone".into(),
        with(&repo_rule, "review_level", "none"),
    ));
    cases.extend(kinds.iter().map(|kind| {
        let rules = [
            with(kind, "review_level", "none"),
            with(kind, "review_level", "full"),
        ];
        (format!("the later of two on {kind}"), ruled(&rules))
    }));
    let mut switched_off = repo_rule;
    switched_off["repos"][0]["auto_review"] = json!(false);
    cases.push(("a repo's rule over its switch".into(), switched_off));

    for (at, (case, config)) in cases.iter().enumerate() {
        let world = World::new(&format!("order-{at}"), config);
        assert_eq!(world.level(), "full", "{case}");
    }
}

fn up_to_three_rules() -> Vec<Vec<Value>> {
    let kinds = kinds_strongest_first();
    let mut lists = Vec::new();
    for (a, first) in kinds.iter().enumerate() {
        lists.push(vec![first.clone()]);
        lists.push(vec![first.clone(), first.clone()]);
        for (b, second) in kinds.iter().enumerate().skip(a + 1) {
            lists.push(vec![first.clone(), second.clone()]);
            for third in &kinds[b + 1..] {
                lists.push(vec![first.clone(), second.clone(), third.clone()]);
            }
        }
    }
    lists
}

fn each_rule_with_each(rules: &[Value], key: &str, values: &[Value]) -> Vec<Vec<Value>> {
    rules.iter().fold(vec![vec![]], |lists, rule| {
        lists
            .iter()
            .flat_map(|list| {
                values.iter().map(|value| {
                    let mut longer = list.clone();
                    longer.push(with(rule, key, value.clone()));
                    longer
                })
            })
            .collect()
    })
}

fn login_of(column: &Value) -> &str {
    let name = column["name"].as_str().unwrap();
    match column["members"][0].as_str() {
        Some(member) => member,
        None if name == "anyone else" => "someone",
        None => panic!("no login stands for the column {column}"),
    }
}

#[test]
fn settings_shows_for_each_person_and_repo_what_a_review_there_may_do() {
    let levels = LEVEL_NAMES.map(Value::from);
    let approvals = [json!(true), json!(false), Value::Null];
    let configs = up_to_three_rules().into_iter().flat_map(|rules| {
        let mut lists = each_rule_with_each(&rules, "review_level", &levels);
        lists.extend(each_rule_with_each(&rules, "auto_approve", &approvals));
        lists
    });
    let mut compared = 0;
    for rules in configs {
        let config = ruled(&rules);
        let grid = &effective::table(&config)["grid"];
        let (repos, columns) = (&grid["repos"], grid["columns"].as_array().unwrap());
        for (row, repo) in repos.as_array().unwrap().iter().enumerate() {
            for (at, column) in columns.iter().enumerate() {
                let shown = &grid["cells"][row][at];
                let done = resolved(&config, repo.as_str().unwrap(), login_of(column));
                assert_eq!(
                    (&shown["level"], &shown["approve"]),
                    (&json!(done.level), &json!(done.auto_approve)),
                    "Settings shows the left, a review does the right: {repo}, {column}, {config}"
                );
                compared += 1;
            }
        }
    }
    assert_ne!(compared, 0, "no cell was compared");
    println!("{compared} cells compared");
}

#[test]
fn review_now_runs_in_full_where_a_rule_says_ask_and_at_comments_where_the_default_does() {
    let rule = |level: &str| ruled(&[json!({"repo": "orders", "review_level": level})]);
    let pass = |config: &Value| resolved(config, "orders", "lena").pass();
    assert_eq!(pass(&rule("ask")), "full");
    assert_eq!(pass(&with(&ruled(&[]), "review_level", "ask")), "comments");
    for level in ["full", "comments", "none"] {
        assert_eq!(pass(&rule(level)), level);
    }
}

#[test]
fn a_verdict_the_rule_does_not_allow_is_refused() {
    let ruling = |level: &str, approve: bool| {
        let rule = json!({"repo": "orders", "review_level": level, "auto_approve": approve});
        resolved(&ruled(&[rule]), "orders", "lena")
    };
    for (level, approve, refused) in [
        ("none", true, &["approve", "request"][..]),
        ("comments", true, &["approve", "request"]),
        ("full", false, &["approve"]),
        ("full", true, &[]),
    ] {
        let given = ruling(level, approve);
        assert_eq!(given.level, level);
        for verdict in ["approve", "request", "comment"] {
            assert_eq!(
                given.refuses(verdict).is_some(),
                refused.contains(&verdict),
                "{verdict} at {level}, auto_approve {approve}"
            );
        }
    }
}

#[test]
fn the_rule_that_names_the_pr_most_closely_wins_wherever_it_stands_in_the_list() {
    let closest_first = [
        (
            json!({"repo": "orders", "author": "lena", "review_level": "full"}),
            "full",
        ),
        (
            json!({"repo": "orders", "group": "core", "review_level": "comments"}),
            "comments",
        ),
        (json!({"author": "lena", "review_level": "ask"}), "ask"),
        (json!({"group": "core", "review_level": "none"}), "none"),
        (json!({"repo": "orders", "review_level": "full"}), "full"),
        (json!({"review_level": "none"}), "comments"),
    ];
    for closest in 0..closest_first.len() {
        let (_, expected) = closest_first[closest];
        let mut rules: Vec<&Value> = closest_first[closest..]
            .iter()
            .map(|(rule, _)| rule)
            .collect();
        for order in ["closest-first", "closest-last"] {
            let config = json!({
                "repos": [{"repo": "acme/orders", "name": "orders"}],
                "groups": {"core": ["lena"]},
                "review_level": "comments",
                "rules": &rules,
            });
            let world = World::new(&format!("rank-{closest}-{order}"), &config);
            assert_eq!(world.level(), expected, "{order}: {rules:?}");
            rules.reverse();
        }
    }
}
