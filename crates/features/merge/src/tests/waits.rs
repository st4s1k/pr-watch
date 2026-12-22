use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::waits::Held;
use prw_store::chat::Chat;
use prw_store::claimed::Claims;
use serde_json::json;
use std::sync::Arc;

use crate::waits::{Said, Waits};
use crate::world::World;

const KEY: &str = "orders#42";
const NOW: i64 = 1_000_000;

fn behind_picture() -> Picture {
    let mut picture = Picture::default();
    picture.main_diff.behind_main = true;
    picture
}

fn findings_picture() -> Picture {
    Picture {
        findings: 1,
        ..Picture::default()
    }
}

#[test]
fn clear_moves_wait_held_your_call_to_behind_main() {
    let mut world = World::new("wait-clear-behind");
    world.pr(KEY, Pr::YourCall, behind_picture());
    let said = Said {
        who: "you",
        what: "Run smoke check",
        link: "",
    };
    Waits::set(&mut world.ctx(NOW), KEY, &said, false).unwrap();

    let message = Waits::clear(&mut world.ctx(NOW), KEY, "").unwrap();
    assert_eq!(message, format!("{KEY} waits for nobody now"));
    assert_eq!(world.state(KEY), Pr::BehindMain);
}

#[test]
fn clear_moves_wait_held_your_call_to_fixing() {
    let mut world = World::new("wait-clear-fixing");
    world.pr(KEY, Pr::YourCall, findings_picture());
    let said = Said {
        who: "you",
        what: "Run smoke check",
        link: "",
    };
    Waits::set(&mut world.ctx(NOW), KEY, &said, false).unwrap();

    let message = Waits::clear(&mut world.ctx(NOW), KEY, "").unwrap();
    assert_eq!(message, format!("{KEY} waits for nobody now"));
    assert_eq!(world.state(KEY), Pr::Fixing);
}

#[test]
fn clear_leaves_pr_unchanged_when_no_wait_mark_existed() {
    let mut world = World::new("wait-clear-none");
    world.pr(KEY, Pr::YourCall, behind_picture());

    let message = Waits::clear(&mut world.ctx(NOW), KEY, "").unwrap();
    assert_eq!(message, format!("{KEY} had no wait mark"));
    assert_eq!(world.state(KEY), Pr::YourCall);
}

#[test]
fn user_wait_mark_posts_visible_unread_ask_to_pr_chat() {
    let mut world = World::new("wait-chat-user");
    world.pr(KEY, Pr::YourCall, behind_picture());
    let said = Said {
        who: "you",
        what: "Run the smoke check in Chat",
        link: "https://example.test/runbook",
    };
    Waits::set(&mut world.ctx(NOW), KEY, &said, false).unwrap();

    let chats = Chat::all(&world.conn).unwrap();
    assert_eq!(chats.len(), 1);
    let chat = &chats[0];
    assert_eq!(chat.args["pr"], KEY);
    let messages = Chat::messages(&world.conn, &chat.id, 0);
    assert_eq!(messages.len(), 1);
    let msg = &messages[0];
    assert_eq!(msg["who"], "session");
    assert_eq!(msg["kind"], "ask");
    assert!(msg["text"]
        .as_str()
        .unwrap()
        .contains("Run the smoke check in Chat"));
    assert!(msg["text"]
        .as_str()
        .unwrap()
        .contains("https://example.test/runbook"));
    assert_ne!(msg["fields"]["from"].as_str().unwrap_or(""), "");
    assert!(msg["n"].as_i64().unwrap() > chat.seen);

    Waits::set(&mut world.ctx(NOW + 10), KEY, &said, false).unwrap();
    assert_eq!(Chat::messages(&world.conn, &chat.id, 0).len(), 1);

    Waits::clear(&mut world.ctx(NOW + 20), KEY, "").unwrap();
    assert_eq!(Chat::messages(&world.conn, &chat.id, 0).len(), 1);
}

#[test]
fn non_user_wait_mark_does_not_post_to_pr_chat() {
    let mut world = World::new("wait-chat-other");
    world.pr(KEY, Pr::YourCall, behind_picture());
    let said = Said {
        who: "Lena",
        what: "Confirm the API schema",
        link: "",
    };
    Waits::set(&mut world.ctx(NOW), KEY, &said, false).unwrap();
    assert!(Chat::all(&world.conn).unwrap().is_empty());
}

#[test]
fn story_user_wait_mark_posts_to_each_open_story_pr_chat() {
    let mut world = World::new("wait-chat-story");
    let ticket: prw_types::TicketKey = "API-42".parse().unwrap();
    let pr_picture = || Picture {
        ticket: Some(ticket.clone()),
        ..behind_picture()
    };
    world.pr("orders#42", Pr::YourCall, pr_picture());
    world.pr("orders#43", Pr::YourCall, pr_picture());
    let said = Said {
        who: "you",
        what: "Check both services before merge",
        link: "",
    };
    Waits::set(&mut world.ctx(NOW), "orders#42", &said, true).unwrap();

    let chats = Chat::all(&world.conn).unwrap();
    assert_eq!(chats.len(), 2);
    for pr_key in ["orders#42", "orders#43"] {
        let chat = chats
            .iter()
            .find(|chat| chat.args["pr"] == pr_key)
            .unwrap_or_else(|| panic!("missing chat for {pr_key}"));
        let messages = Chat::messages(&world.conn, &chat.id, 0);
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["kind"], "ask");
        assert_eq!(messages[0]["text"], "Check both services before merge");
    }
}

#[test]
fn story_user_wait_mark_skips_a_teammates_open_story_pr() {
    let mut world = World::new("wait-chat-story-teammate");
    prw_store::claimed::Claims(&world.conn)
        .keep_read(std::sync::Arc::new(serde_json::json!({
            "rows": [
                {"key": "API-45", "subtask": true, "parent": {"key": "API-40"}},
                {"key": "API-46", "subtask": true, "parent": {"key": "API-40"}}
            ],
            "family": []
        })))
        .unwrap();
    let on = |ticket: &str| Picture {
        ticket: Some(ticket.parse().unwrap()),
        ..behind_picture()
    };
    world.pr("orders#42", Pr::YourCall, on("API-45"));
    let theirs = Picture {
        key: "orders#43".into(),
        mine: false,
        ..on("API-46")
    };
    prw_store::keep::Keep::on(&world.conn)
        .put_picture(
            prw_pr::engine::PR,
            &theirs.key,
            0,
            &serde_json::to_string(&theirs).unwrap(),
        )
        .unwrap();
    let said = Said {
        who: "you",
        what: "Check both services before merge",
        link: "",
    };
    Waits::set(&mut world.ctx(NOW), "orders#42", &said, true).unwrap();

    let chats = Chat::all(&world.conn).unwrap();
    let written: Vec<&str> = chats
        .iter()
        .filter(|chat| !Chat::messages(&world.conn, &chat.id, 0).is_empty())
        .filter_map(|chat| chat.args["pr"].as_str())
        .collect();
    assert_eq!(written, ["orders#42"]);
}

#[test]
fn clearing_a_merge_after_mark_alone_resumes_the_pr() {
    let mut world = World::new("wait-clear-after-only");
    world.pr(KEY, Pr::YourCall, behind_picture());
    let pr: prw_types::prkey::PrKey = KEY.parse().unwrap();

    Waits::word(&mut world.ctx(NOW), &pr, &[], None, false, Some("99")).unwrap();
    let answer = Waits::unwait(&mut world.ctx(NOW), &pr).unwrap();

    assert!(
        answer.trim_end().ends_with("waits for nobody now"),
        "{answer}"
    );
    assert_eq!(world.state(KEY), Pr::BehindMain);
}

#[test]
fn a_wait_on_a_list_of_chats_that_cannot_be_read_opens_no_second_chat_and_asks_nothing() {
    let mut world = World::new("wait-chat-broken-list");
    world.pr(KEY, Pr::YourCall, behind_picture());
    let first = Said {
        who: "you",
        what: "Run the smoke check in Chat",
        link: "",
    };
    Waits::set(&mut world.ctx(NOW), KEY, &first, false).unwrap();
    world
        .conn
        .write(|tx| {
            tx.exec(
                "INSERT INTO chats (id, spec, args, state, at, last) VALUES ('c-broken', 'Chat', '{}', 'stopped', 'soon', 0)",
                [],
            )
        })
        .unwrap();
    let (chats, messages) = (rows(&world, "chats"), rows(&world, "chat_messages"));

    let second = Said {
        who: "you",
        what: "Check the rollout notes",
        link: "",
    };
    Waits::set(&mut world.ctx(NOW + 10), KEY, &second, false).unwrap();

    assert_eq!(rows(&world, "chats"), chats);
    assert_eq!(rows(&world, "chat_messages"), messages);
}

fn rows(world: &World, table: &str) -> i64 {
    world
        .conn
        .rx()
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
}

fn on_ticket(key: &str, ticket: &str) -> Picture {
    Picture {
        key: key.into(),
        ticket: Some(ticket.parse().unwrap()),
        ..behind_picture()
    }
}

#[test]
fn story_wait_is_refused_while_jira_read_has_no_row_for_the_ticket() {
    let mut world = World::new("wait-story-missing-row");
    Claims(&world.conn)
        .keep_read(Arc::new(json!({
            "rows": [
                {"key": "API-46", "subtask": true, "parent": {"key": "API-40"}}
            ],
            "family": []
        })))
        .unwrap();
    let picture = on_ticket("orders#42", "API-45");
    world.pr("orders#42", Pr::YourCall, picture.clone());
    let said = Said {
        who: "Lena",
        what: "Confirm the API schema",
        link: "",
    };

    let err = Waits::set(&mut world.ctx(NOW), "orders#42", &said, true).unwrap_err();
    assert_eq!(
        err.line,
        "orders#42: Jira has not said yet which story API-45 is on, so its other PRs would stay free. Try again after the next check, or wait on this PR alone, without --story"
    );
    assert!(Held::of(&world.conn, &picture).unwrap().is_none());
}

#[test]
fn story_wait_is_refused_while_subtask_row_has_no_parent_key() {
    let mut world = World::new("wait-story-no-parent");
    Claims(&world.conn)
        .keep_read(Arc::new(json!({
            "rows": [
                {"key": "API-45", "subtask": true}
            ],
            "family": []
        })))
        .unwrap();
    let picture = on_ticket("orders#42", "API-45");
    world.pr("orders#42", Pr::YourCall, picture.clone());
    let said = Said {
        who: "Lena",
        what: "Confirm the API schema",
        link: "",
    };

    let err = Waits::set(&mut world.ctx(NOW), "orders#42", &said, true).unwrap_err();
    assert_eq!(
        err.line,
        "orders#42: Jira has not said yet which story API-45 is on, so its other PRs would stay free. Try again after the next check, or wait on this PR alone, without --story"
    );
    assert!(Held::of(&world.conn, &picture).unwrap().is_none());
}

#[test]
fn story_wait_on_known_subtask_holds_sibling_pr_under_the_story() {
    let mut world = World::new("wait-story-known-subtask");
    Claims(&world.conn)
        .keep_read(Arc::new(json!({
            "rows": [
                {"key": "API-45", "subtask": true, "parent": {"key": "API-40"}},
                {"key": "API-46", "subtask": true, "parent": {"key": "API-40"}}
            ],
            "family": []
        })))
        .unwrap();
    let first = on_ticket("orders#42", "API-45");
    let sibling = on_ticket("orders#43", "API-46");
    world.pr("orders#42", Pr::YourCall, first);
    world.pr("orders#43", Pr::YourCall, sibling.clone());
    let said = Said {
        who: "Lena",
        what: "Confirm the API schema",
        link: "",
    };

    Waits::set(&mut world.ctx(NOW), "orders#42", &said, true).unwrap();
    let held = Held::of(&world.conn, &sibling).unwrap().unwrap();
    assert_eq!(held.place, "API-40");
}

#[test]
fn story_wait_on_non_subtask_keeps_mark_under_the_ticket() {
    let mut world = World::new("wait-story-non-subtask");
    Claims(&world.conn)
        .keep_read(Arc::new(json!({
            "rows": [
                {"key": "API-40", "subtask": false}
            ],
            "family": []
        })))
        .unwrap();
    let picture = on_ticket("orders#42", "API-40");
    world.pr("orders#42", Pr::YourCall, picture.clone());
    let said = Said {
        who: "Lena",
        what: "Confirm the API schema",
        link: "",
    };

    Waits::set(&mut world.ctx(NOW), "orders#42", &said, true).unwrap();
    let held = Held::of(&world.conn, &picture).unwrap().unwrap();
    assert_eq!(held.place, "API-40");
}

#[test]
fn story_wait_with_no_kept_jira_read_keeps_mark_under_the_ticket() {
    let mut world = World::new("wait-story-no-read");
    let picture = on_ticket("orders#42", "API-45");
    world.pr("orders#42", Pr::YourCall, picture.clone());
    let said = Said {
        who: "Lena",
        what: "Confirm the API schema",
        link: "",
    };

    Waits::set(&mut world.ctx(NOW), "orders#42", &said, true).unwrap();
    let held = Held::of(&world.conn, &picture).unwrap().unwrap();
    assert_eq!(held.place, "API-45");
}

#[test]
fn pr_wait_without_story_succeeds_while_story_is_not_known() {
    let mut world = World::new("wait-pr-unknown-story");
    Claims(&world.conn)
        .keep_read(Arc::new(json!({
            "rows": [
                {"key": "API-46", "subtask": true, "parent": {"key": "API-40"}}
            ],
            "family": []
        })))
        .unwrap();
    let picture = on_ticket("orders#42", "API-45");
    world.pr("orders#42", Pr::YourCall, picture.clone());
    let said = Said {
        who: "Lena",
        what: "Confirm the API schema",
        link: "",
    };

    Waits::set(&mut world.ctx(NOW), "orders#42", &said, false).unwrap();
    let held = Held::of(&world.conn, &picture).unwrap().unwrap();
    assert_eq!(held.place, "orders#42");
}

#[test]
fn press_set_returns_400_with_refusal_line_while_story_is_not_known() {
    let mut world = World::new("wait-press-set-unknown-story");
    Claims(&world.conn)
        .keep_read(Arc::new(json!({
            "rows": [
                {"key": "API-46", "subtask": true, "parent": {"key": "API-40"}}
            ],
            "family": []
        })))
        .unwrap();
    let picture = on_ticket("orders#42", "API-45");
    world.pr("orders#42", Pr::YourCall, picture.clone());
    let request = json!({
        "repo": "orders",
        "pr": 42,
        "who": "Lena",
        "what": "Confirm the API schema",
        "story": true
    });

    let (status, body) = Waits::press_set(&mut world.ctx(NOW), &request);
    assert_eq!(status, 400);
    assert_eq!(body["ok"], false);
    assert_eq!(
        body["message"],
        "orders#42: Jira has not said yet which story API-45 is on, so its other PRs would stay free. Try again after the next check, or wait on this PR alone, without --story"
    );
    assert!(Held::of(&world.conn, &picture).unwrap().is_none());
}
