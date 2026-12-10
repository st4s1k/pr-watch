use prw_dev::ship::packages::Packages;
use serde_json::json;

fn metadata(guard: &str, dev: &[&str]) -> String {
    let mut packages = vec![
        json!({"name": guard, "targets": [{"name": "testsuite"}], "features": {"dev": ["dep:prw-dev"]}}),
        json!({"name": "prw-ui", "targets": [{"name": "all"}], "features": {}}),
    ];
    for name in dev {
        packages.push(json!({"name": name, "targets": [], "features": {"dev": ["dep:puffin", "dep:prw-dev"]}}));
    }
    json!({"packages": packages}).to_string()
}

#[test]
fn a_renamed_guard_and_new_dev_packages_are_found() {
    let found = Packages::of(&metadata("ticket-workflow", &["prw-window", "prw-app"])).unwrap();
    assert_eq!(found.guard, "ticket-workflow");
    assert_eq!(found.dev, ["ticket-workflow", "prw-window", "prw-app"]);
    assert_eq!(
        found.dev_clippy().join(" "),
        "clippy -p ticket-workflow -p prw-window -p prw-app --all-targets --features dev --message-format=json"
    );
    assert_eq!(
        found.dev_test().join(" "),
        "nextest run --no-fail-fast -p prw-window -p prw-app --features dev"
    );
    assert_eq!(
        found.guard_test("test(/^code::/)").join(" "),
        "nextest run --no-fail-fast -p ticket-workflow -E test(/^code::/)"
    );
    assert!(found
        .app_filter()
        .contains("package(=ticket-workflow) & test(/^code::/)"));
}

#[test]
fn today_s_tree_keeps_prw_and_prw_window() {
    let found = Packages::of(&metadata("prw", &["prw-window"])).unwrap();
    assert_eq!(found.guard, "prw");
    assert_eq!(
        found.dev_test().join(" "),
        "nextest run --no-fail-fast -p prw-window --features dev"
    );
    assert_eq!(
        found,
        Packages::of(&metadata("prw", &["prw-window"])).unwrap()
    );
}

#[test]
fn no_metadata_means_the_old_names() {
    assert_eq!(Packages::of("nonsense"), None);
    assert_eq!(Packages::default().guard, "ticket-workflow");
    assert_eq!(
        Packages::default().dev_clippy().join(" "),
        "clippy -p prw-app -p prw-window --all-targets --features dev --message-format=json"
    );
}
