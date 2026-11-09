//! A PR closed by hand and opened again leaves Closed at the next check: In review (Draft for a draft). Merged stays
//! final, and what the closing dropped stays dropped.
use crate::common;

use common::ghworld::{answer, thread_quiet};
use common::gitworld::{kept, picture, remote, send};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const KEY: &str = "orders#167";

fn world() -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(
        &json!({"answers": [thread_quiet(), answer(&["api", "graphql"], &[], "{}".into())]})
            .to_string(),
    );
    s
}

#[test]
fn a_closed_pr_that_github_shows_open_again_goes_back_to_in_review() {
    let s = world();
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    send(&s, vec![picture(&remote.head, json!({"closed": true}))]);
    assert_eq!(kept(&s, KEY)["state"], "closed");

    send(&s, vec![picture(&remote.head, json!({}))]);
    assert_eq!(kept(&s, KEY)["state"], "in_review");
}

#[test]
fn a_closed_draft_that_github_shows_open_again_goes_back_to_draft() {
    let s = world();
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    send(&s, vec![picture(&remote.head, json!({"closed": true}))]);
    send(&s, vec![picture(&remote.head, json!({"draft": true}))]);
    assert_eq!(kept(&s, KEY)["state"], "draft");
}

#[test]
fn a_merged_pr_stays_merged() {
    let s = world();
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    send(&s, vec![picture(&remote.head, json!({"merged": true}))]);
    assert_eq!(kept(&s, KEY)["state"], "merged");

    send(&s, vec![picture(&remote.head, json!({}))]);
    assert_eq!(kept(&s, KEY)["state"], "merged");
}

#[test]
fn a_closed_and_reopened_pr_keeps_no_dropped_reply() {
    let s = world();
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    let drafted = s.prw(&["reply", "orders", "167", "t-1", "Fixed: renamed it."]);
    assert_eq!(drafted.code, 0, "{}", drafted.err);
    send(&s, vec![picture(&remote.head, json!({"closed": true}))]);
    send(&s, vec![picture(&remote.head, json!({}))]);

    let open = s.prw(&["open", "orders", "167"]).out;
    assert!(!open.contains("Your drafted reply"), "{open}");
}
