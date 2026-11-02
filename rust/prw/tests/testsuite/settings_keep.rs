//! Settings keep what you set (the parity gap of 2026-10-31): a config with groups, rules, reference repos and a repo
//! with every switch, its short name, folder and host, saved from a form that leaves them out, comes back equal; the
//! switch leaves it as it is, and so does the first run's start for a repo it ticks again.
use crate::common;

use std::fs;

use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

/// A config as Save writes it, everything the form may leave out set.
fn full(s: &Sandbox) -> Value {
    let reference = s.home().join("arch");
    let folder = s.home().join("orders-work");
    fs::create_dir_all(&reference).unwrap();
    fs::create_dir_all(folder.join(".git")).unwrap();
    json!({
        "me": "me",
        "groups": {"mobile": ["bo", "bea"]},
        "rules": [{"repo": "web", "review_level": "none"}, {"group": "mobile", "review_level": "full", "auto_approve": true}],
        "reference_repos": [reference.to_string_lossy()],
        "repos": [{
            "repo": "acme/orders", "name": "ord",
            "auto_review": false, "review_level": "comments",
            "auto_approve": true, "suggest_conflicts": false, "investigate_checks": true,
            "auto_rebase": {"check": "make test"},
            "folder": folder.to_string_lossy(),
        }],
    })
}

fn world(s: &Sandbox) {
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stdout": "me\n"},
            {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
        ]})
        .to_string(),
    );
}

fn on_disk(s: &Sandbox) -> Value {
    serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap()).unwrap()
}

#[test]
fn a_save_from_a_form_that_leaves_them_out_keeps_them() {
    let s = Sandbox::new(PRW);
    let before = full(&s);
    s.config(&before.to_string());
    world(&s);
    let server = Server::start(&s, &[]);
    let form = json!({"me": "me", "check_interval": 120, "repos": [{"repo": "acme/orders"}]});
    let done = server
        .api(
            "POST",
            "/api/config",
            &json!({"config": form, "check": false}),
        )
        .json();
    assert_eq!(done["ok"], true, "{done}");
    let after = on_disk(&s);
    assert_eq!(after["check_interval"], 120);
    for key in ["groups", "rules", "reference_repos", "repos"] {
        assert_eq!(after[key], before[key], "{key} after the save");
    }

    // a key the form names empty is cleared: only a key left out is kept
    let cleared = json!({"me": "me", "groups": {}, "rules": [], "reference_repos": [],
        "repos": [{"repo": "acme/orders", "name": "orders"}]});
    let done = server
        .api(
            "POST",
            "/api/config",
            &json!({"config": cleared, "check": false}),
        )
        .json();
    assert_eq!(done["ok"], true, "{done}");
    let after = on_disk(&s);
    assert_eq!(after["groups"], json!({}));
    assert_eq!(after["rules"], json!([]));
    assert_eq!(after["repos"][0]["name"], "orders");
    assert_eq!(after["repos"][0]["review_level"], "comments");
}

#[test]
fn the_switch_leaves_config_json_as_it_is() {
    let s = Sandbox::new(PRW);
    let before = full(&s);
    s.config(&before.to_string());
    world(&s);
    fs::write(s.state().join("actions.log"), "old app ran\n").unwrap();
    let text = fs::read_to_string(s.state().join("config.json")).unwrap();
    let run = s.prw(&["install", "--switch"]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert_eq!(
        fs::read_to_string(s.state().join("config.json")).unwrap(),
        text
    );
}
