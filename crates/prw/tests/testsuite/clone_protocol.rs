//! The first clone is gh's: `gh repo clone` for the repo's host, so the clone's origin is the address gh gives that
//! host (ssh or https). `prw` builds no address. End to end with real git on a temp remote and the fake gh.
use crate::common;

use common::gitworld::{git, picture, remote, send};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

fn origin_after_checkout(host: &str, protocol: Option<&str>) -> (String, Vec<String>) {
    let s = Sandbox::new(PRW);
    let config =
        json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders", "host": host}]});
    s.config(&config.to_string());
    let remote = remote(&s);
    let protocols = protocol.map_or(json!({}), |word| json!({ host: word }));
    s.world(&json!({"answers": [], "git_protocol": protocols}).to_string());
    send(&s, vec![picture(&remote.head, json!({}))]);
    let run = s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let folder = std::path::PathBuf::from(run.out.trim());
    assert_eq!(git(&s, &folder, &["rev-parse", "HEAD"]), remote.head);
    let clone = s.state().join("checkouts").join(".repos").join("orders");
    let origin = git(&s, &clone, &["config", "remote.origin.url"]);
    let clones = s
        .gh_calls()
        .into_iter()
        .filter(|call| call.starts_with(&["repo".into(), "clone".into()]))
        .map(|call| call.join(" "))
        .collect();
    (origin, clones)
}

#[test]
fn a_host_set_to_ssh_gets_an_ssh_origin() {
    let (origin, clones) = origin_after_checkout("ghe.test", Some("ssh"));
    assert_eq!(origin, "git@ghe.test:acme/orders.git");
    assert_eq!(clones.len(), 1, "{clones:?}");
    assert!(
        clones[0].starts_with("repo clone acme/orders "),
        "{clones:?}"
    );
    assert!(
        clones[0].ends_with(" -- --quiet --no-checkout"),
        "{clones:?}"
    );
}

#[test]
fn a_host_set_to_https_keeps_an_https_origin() {
    let (origin, _) = origin_after_checkout("ghe.test", Some("https"));
    assert_eq!(origin, "https://ghe.test/acme/orders.git");
}

#[test]
fn a_host_gh_knows_nothing_of_clones_over_https() {
    let (origin, _) = origin_after_checkout("github.com", None);
    assert_eq!(origin, "https://github.com/acme/orders.git");
}

/// No test's git reaches a real host: a clone no temp remote stands in for is refused by git itself, at once. A real
/// clone hung while the network was down, and the check that asked for it never ended (2026-11-11).
#[test]
fn a_clone_with_no_temp_remote_never_leaves_this_computer() {
    let s = Sandbox::new(PRW);
    s.world(&json!({"answers": []}).to_string());
    let folder = s.home().join("orders");
    let run = s.gh(&["repo", "clone", "acme/orders", folder.to_str().unwrap()]);
    assert_eq!(run.code, 1, "{}", run.err);
    assert!(
        run.err.contains("transport 'https' not allowed"),
        "{}",
        run.err
    );
}
