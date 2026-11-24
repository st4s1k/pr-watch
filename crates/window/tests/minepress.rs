// The presses of a My PRs card as `prw` takes them: each is the page's own request, with the PR it is for.
use prw_window::minepress::MinePress;
use serde_json::json;

#[test]
fn a_mark_is_the_pages_mark_finding_with_the_finding_and_its_value() {
    let (path, body) = MinePress::Mark {
        id: "f1".into(),
        mark: "not relevant".into(),
    }
    .wire("api", 221);
    assert_eq!(path, "/api/action");
    assert_eq!(
        body,
        json!({"action": "mark-finding", "repo": "api", "pr": 221, "id": "f1", "mark": "not relevant"})
    );
}

#[test]
fn send_all_names_no_finding_and_send_names_one() {
    let (_, all) = MinePress::Send { id: None }.wire("api", 221);
    assert_eq!(
        all,
        json!({"action": "thread-send", "repo": "api", "pr": 221})
    );
    let (_, one) = MinePress::Send {
        id: Some("f2".into()),
    }
    .wire("api", 221);
    assert_eq!(one["id"], "f2");
}

#[test]
fn rebase_names_the_keys_and_no_pr_of_its_own() {
    let (_, body) = MinePress::Rebase {
        keys: vec!["api#1".into(), "api#2".into()],
    }
    .wire("api", 1);
    assert_eq!(
        body,
        json!({"action": "rebase-now", "prs": ["api#1", "api#2"]})
    );
}

#[test]
fn a_comments_mark_and_post_go_to_the_teamcomments_addresses() {
    let mark = MinePress::TeamMark {
        id: "PRRT_1".into(),
        mark: "done".into(),
    };
    assert_eq!(mark.wire("api", 221).0, "/api/teamcomments/mark");
    let post = MinePress::TeamPost {
        id: "PRRT_1".into(),
    };
    let (path, body) = post.wire("api", 221);
    assert_eq!(path, "/api/teamcomments/post");
    assert_eq!(body, json!({"repo": "api", "pr": 221, "id": "PRRT_1"}));
}

#[test]
fn the_waits_go_to_the_waits_addresses() {
    let set = MinePress::WaitSet {
        ticket: "API-12".into(),
        who: "Lena".into(),
        what: "which markets count as void?".into(),
        link: String::new(),
        story: false,
    };
    let (path, body) = set.wire("api", 221);
    assert_eq!(path, "/api/waits/set");
    assert_eq!(body["ticket"], "API-12");
    assert_eq!(body["story"], false);
    assert_eq!(
        MinePress::AfterClear.wire("api", 221).0,
        "/api/waits/after/clear"
    );
    let clear = MinePress::WaitClear {
        ticket: "API-12".into(),
    };
    assert_eq!(clear.wire("api", 221).0, "/api/waits/clear");
}

#[test]
fn a_second_press_of_another_finding_is_another_control() {
    let mark = |id: &str| MinePress::Mark {
        id: id.into(),
        mark: "done".into(),
    };
    assert_eq!(mark("f1").control(), mark("f1").control());
    assert_ne!(mark("f1").control(), mark("f2").control());
}
