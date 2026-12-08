use prw_window::minepress::MinePress;
use prw_window::pending::{Control, Intent};
use serde_json::json;

#[test]
fn a_mark_is_the_pages_mark_finding_with_the_finding_and_its_value() {
    let (path, body) = MinePress::Mark {
        id: "f1".into(),
        mark: "not relevant".into(),
    }
    .wire(&prw_types::PrKey::new(
        "api".parse().unwrap(),
        prw_types::PrNumber::new(221),
    ));
    assert_eq!(path, "/api/action");
    assert_eq!(
        body,
        json!({"action": "mark-finding", "repo": "api", "pr": 221, "id": "f1", "mark": "not relevant"})
    );
}

#[test]
fn send_all_names_no_finding_and_send_names_one() {
    let (_, all) = MinePress::Send { id: None }.wire(&prw_types::PrKey::new(
        "api".parse().unwrap(),
        prw_types::PrNumber::new(221),
    ));
    assert_eq!(
        all,
        json!({"action": "thread-send", "repo": "api", "pr": 221})
    );
    let (_, one) = MinePress::Send {
        id: Some("f2".into()),
    }
    .wire(&prw_types::PrKey::new(
        "api".parse().unwrap(),
        prw_types::PrNumber::new(221),
    ));
    assert_eq!(one["id"], "f2");
}

#[test]
fn rebase_names_the_keys_and_no_pr_of_its_own() {
    let (_, body) = MinePress::Rebase {
        keys: vec!["api#1".into(), "api#2".into()],
    }
    .wire(&prw_types::PrKey::new(
        "api".parse().unwrap(),
        prw_types::PrNumber::new(1),
    ));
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
    assert_eq!(
        mark.wire(&prw_types::PrKey::new(
            "api".parse().unwrap(),
            prw_types::PrNumber::new(221),
        ))
        .0,
        "/api/teamcomments/mark"
    );
    let post = MinePress::TeamPost {
        id: "PRRT_1".into(),
    };
    let (path, body) = post.wire(&prw_types::PrKey::new(
        "api".parse().unwrap(),
        prw_types::PrNumber::new(221),
    ));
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
    let (path, body) = set.wire(&prw_types::PrKey::new(
        "api".parse().unwrap(),
        prw_types::PrNumber::new(221),
    ));
    assert_eq!(path, "/api/waits/set");
    assert_eq!(body["ticket"], "API-12");
    assert_eq!(body["story"], false);
    assert_eq!(
        MinePress::AfterClear
            .wire(&prw_types::PrKey::new(
                "api".parse().unwrap(),
                prw_types::PrNumber::new(221),
            ))
            .0,
        "/api/waits/after/clear"
    );
    let clear = MinePress::WaitClear {
        ticket: "API-12".into(),
    };
    assert_eq!(
        clear
            .wire(&prw_types::PrKey::new(
                "api".parse().unwrap(),
                prw_types::PrNumber::new(221),
            ))
            .0,
        "/api/waits/clear"
    );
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

#[test]
fn each_press_has_its_own_control_and_intent() {
    let text = |words: &str| words.to_string();
    let tell = |how: &str| MinePress::Tell {
        how: text(how),
        session: text("s1"),
        name: text("fix"),
    };
    let words = Intent::Words;
    let picked = || Intent::Picked(text("done"));
    let table = [
        (
            MinePress::Mark {
                id: text("f1"),
                mark: text("done"),
            },
            picked(),
        ),
        (
            MinePress::TeamMark {
                id: text("f1"),
                mark: text("done"),
            },
            picked(),
        ),
        (
            MinePress::Send {
                id: Some(text("f1")),
            },
            words("Sending\u{2026}"),
        ),
        (MinePress::Send { id: None }, words("Sending\u{2026}")),
        (tell("start"), words("Starting\u{2026}")),
        (tell("stop"), words("Stopping\u{2026}")),
        (tell("again"), words("Telling\u{2026}")),
        (tell("keep"), words("Keeping\u{2026}")),
        (tell("throw"), words("Setting aside\u{2026}")),
        (
            MinePress::Rebase {
                keys: vec![text("api#221")],
            },
            words("Rebasing\u{2026}"),
        ),
        (
            MinePress::Rerun { check: text("ci") },
            words("Re-running\u{2026}"),
        ),
        (
            MinePress::TeamPost { id: text("f1") },
            words("Posting\u{2026}"),
        ),
        (
            MinePress::WaitSet {
                ticket: text("API-12"),
                who: text("Lena"),
                what: text("markets"),
                link: String::new(),
                story: false,
            },
            words("Setting the wait\u{2026}"),
        ),
        (
            MinePress::WaitClear {
                ticket: text("API-12"),
            },
            words("Clearing\u{2026}"),
        ),
        (MinePress::AfterClear, words("Clearing\u{2026}")),
        (MinePress::ConditionMet { n: 4 }, words("Marking\u{2026}")),
    ];
    let mut controls: Vec<Control> = Vec::new();
    for (press, intent) in &table {
        assert_eq!(press.intent().as_ref(), Some(intent), "{press:?}");
        assert!(!controls.contains(&press.control()), "{press:?}");
        controls.push(press.control());
    }
    assert!(controls.contains(&MinePress::wait_set("API-12")));
}

#[test]
fn condition_met_goes_to_the_waits_met_address() {
    let press = MinePress::ConditionMet { n: 4 };
    let (path, body) = press.wire(&prw_types::PrKey::new(
        "api".parse().unwrap(),
        prw_types::PrNumber::new(221),
    ));
    assert_eq!(path, "/api/waits/met");
    assert_eq!(body, json!({"repo": "api", "pr": 221, "n": 4}));
    assert_eq!(press.control(), Control::Word("condition-met:4".into()));
}
