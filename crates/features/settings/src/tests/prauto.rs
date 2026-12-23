use prw_core::config::Settings;
use prw_store::{keep, store};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

use super::PrAuto;
use prw_types::fresh_dir;

const KEY: &str = "orders#7";

struct World {
    state_dir: StateDir,
    conn: store::Db,
}

impl World {
    fn new(name: &str, config: &Value) -> World {
        let folder = fresh_dir(&format!("prw-prauto-{name}"));
        let world = World {
            state_dir: StateDir::new(folder),
            conn: store::open(Path::new(":memory:")).unwrap(),
        };
        world.config(config);
        world
    }

    fn config(&self, config: &Value) {
        fs::write(self.state_dir.config(), config.to_string()).unwrap();
    }

    fn shown(&self, mine: bool) -> (bool, &'static str) {
        let auto = PrAuto::of(
            &self.conn,
            &Settings::of(&self.state_dir),
            KEY,
            "lena",
            mine,
        );
        (auto.on, auto.words())
    }

    fn set(&self, on: bool) {
        keep::Keep::on(&self.conn)
            .put_switch(KEY, PrAuto::SWITCH, on)
            .unwrap();
    }
}

fn repo(more: &Value) -> Value {
    let mut entry = json!({"repo": "acme/orders", "name": "orders"});
    for (key, value) in more.as_object().into_iter().flatten() {
        entry[key.as_str()] = value.clone();
    }
    json!({"me": "me", "repos": [entry]})
}

#[test]
fn a_pr_with_no_setting_follows_the_repo_rule() {
    let world = World::new("repo", &repo(&json!({"auto_review": false})));
    assert_eq!(world.shown(false), (false, "From the repo rule"));
}

#[test]
fn a_pr_with_no_setting_follows_the_team_rule() {
    let mut config = repo(&json!({"auto_review": false}));
    config["groups"] = json!({"core": ["lena"]});
    config["rules"] = json!([{"group": "core", "review_level": "full"}]);
    let world = World::new("team", &config);
    assert_eq!(world.shown(false), (true, "From the team rule"));
}

#[test]
fn a_pr_with_no_setting_follows_the_author_rule() {
    let mut config = repo(&json!({}));
    config["rules"] = json!([{"author": "lena", "review_level": "ask"}]);
    let world = World::new("author", &config);
    assert_eq!(world.shown(false), (false, "From the author rule"));
}

#[test]
fn a_pr_with_no_setting_follows_the_everyone_rule_while_automatic_review_is_off() {
    let mut config = repo(&json!({"review_level": "full"}));
    config["auto_review"] = json!({"on": false});
    let world = World::new("everyone", &config);
    assert_eq!(world.shown(false), (false, "From the Everyone rule"));
}

struct Ruled {
    rule: Value,
    column: &'static str,
    shown: (bool, &'static str),
}

impl Ruled {
    fn all() -> [Ruled; 6] {
        let row = |rule, column, on, words| Ruled {
            rule,
            column,
            shown: (on, words),
        };
        [
            row(
                json!({"author": "lena", "review_level": "full"}),
                "lena",
                true,
                "From the author rule",
            ),
            row(
                json!({"group": "core", "review_level": "comments"}),
                "core",
                true,
                "From the team rule",
            ),
            row(
                json!({"repo": "orders", "review_level": "full"}),
                "anyone else",
                true,
                "From the repo rule",
            ),
            row(
                json!({"author": "lena", "review_level": "none"}),
                "lena",
                false,
                "From the author rule",
            ),
            row(
                json!({"author": "omar", "review_level": "full"}),
                "anyone else",
                false,
                "From the Everyone rule",
            ),
            row(
                json!({"author": "lena", "auto_approve": true}),
                "lena",
                false,
                "From the Everyone rule",
            ),
        ]
    }

    fn config(&self) -> Value {
        let mut config = repo(&json!({}));
        config["auto_review"] = json!({"on": false});
        config["groups"] = json!({"core": ["lena"]});
        config["rules"] = json!([self.rule]);
        config
    }

    fn effective(&self) -> Value {
        let grid = crate::effective::table(&self.config())["grid"].clone();
        let at = grid["columns"]
            .as_array()
            .unwrap()
            .iter()
            .position(|column| column["name"] == self.column)
            .unwrap_or_else(|| panic!("no column {} in {grid}", self.column));
        grid["cells"][0][at].clone()
    }
}

#[test]
fn a_written_rule_beats_automatic_review_off_and_every_other_pr_waits_for_you() {
    let world = World::new("switch-off", &json!({}));
    for row in Ruled::all() {
        world.config(&row.config());
        assert_eq!(world.shown(false), row.shown, "{}", row.rule);
    }
}

#[test]
fn effective_settings_show_the_same_answer_as_the_pr_with_automatic_review_off() {
    let world = World::new("effective", &json!({}));
    for row in Ruled::all() {
        world.config(&row.config());
        let (on, _) = world.shown(false);
        assert_eq!(row.effective()["auto"], on, "{}", row.rule);
    }
}

#[test]
fn a_pr_set_by_you_beats_the_opposite_rule_and_a_later_repo_change() {
    let world = World::new("you", &repo(&json!({"auto_review": false})));
    world.set(true);
    assert_eq!(world.shown(false), (true, "Set by you"));
    world.config(&repo(&json!({"auto_review": true})));
    world.set(false);
    assert_eq!(world.shown(false), (false, "Set by you"));
}

#[test]
fn my_pr_follows_private_review() {
    let world = World::new("mine", &repo(&json!({})));
    assert_eq!(world.shown(true), (true, "From the Everyone rule"));
    for ignored in [
        repo(&json!({"auto_review": false})),
        repo(&json!({"review_level": "none"})),
        {
            let mut config = repo(&json!({}));
            config["rules"] = json!([{"repo": "orders", "review_level": "none"}]);
            config
        },
    ] {
        world.config(&ignored);
        assert_eq!(
            world.shown(true),
            (true, "From the Everyone rule"),
            "{ignored}"
        );
    }
    let mut config = repo(&json!({}));
    config["auto_review"] = json!({"mine": {"on": false}});
    world.config(&config);
    assert_eq!(world.shown(true), (false, "From the Everyone rule"));
    world.config(&repo(&json!({})));
    world.set(false);
    assert_eq!(world.shown(true), (false, "Set by you"));
}

#[test]
fn my_pr_with_no_setting_is_on_exactly_when_a_private_review_starts_by_itself() {
    let world = World::new("mine-agrees", &json!({}));
    let with = |entry: Value, review: Value| {
        let mut config = repo(&entry);
        config["auto_review"] = review;
        config
    };
    for config in [
        with(json!({}), json!({})),
        with(json!({}), json!({"on": false})),
        with(json!({}), json!({"mine": {"on": false}})),
        with(json!({"auto_review": false}), json!({})),
        with(json!({"review_level": "none"}), json!({})),
    ] {
        world.config(&config);
        let settings = Settings::of(&world.state_dir);
        assert_eq!(
            world.shown(true).0,
            settings.private_review_starts(),
            "{config}"
        );
    }
}

#[test]
fn a_pr_follows_its_own_repo_never_another_owners_repo_of_the_same_short_name() {
    let mut config = repo(&json!({}));
    config["repos"] = json!([
        {"repo": "partner/orders", "name": "partner-orders", "auto_review": false},
        {"repo": "acme/orders"},
    ]);
    let world = World::new("same-short", &config);
    assert_eq!(world.shown(false), (true, "From the Everyone rule"));
}
