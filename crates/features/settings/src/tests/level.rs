use prw_store::{keep, store};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

use super::Level;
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
