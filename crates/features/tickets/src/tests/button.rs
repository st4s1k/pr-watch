use super::*;
use prw_store::{keep, store};

fn button(step: &str, by_itself: bool) -> Value {
    let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    let row = json!({"key": "ABC-1", "mine": true, "category": "indeterminate"});
    Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(&Offer {
        state_dir: &StateDir::new("/nowhere"),
        row: &row,
        step: Some(step),
        prs: &[],
        head: false,
        nested: false,
        by_itself,
    })
}

#[test]
fn a_ready_plan_offers_build_it_while_build_by_itself_is_off() {
    assert_eq!(
        button("plan_ready", false),
        json!({"label": "Build it", "act": "build", "primary": true})
    );
}

#[test]
fn a_ready_plan_offers_no_build_it_while_build_by_itself_is_on() {
    assert_eq!(button("plan_ready", true), Value::Null);
}

#[test]
fn only_a_ready_plan_offers_build_it() {
    for step in ["plan", "build", "pr"] {
        assert_eq!(button(step, false), Value::Null, "{step}");
    }
}

#[test]
fn a_claimed_ticket_offers_red_claim_and_an_own_task_has_no_button() {
    let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    let row = json!({"key": "ABC-1", "mine": true, "category": "indeterminate"});
    keep::Keep::on(&conn)
        .note_put(
            claimed::NOTE,
            "ABC-1",
            &json!({"by": "ORD-034-orders", "who": "session", "at": "2026-11-19T14:02:00Z"})
                .to_string(),
        )
        .unwrap();
    let offered = Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(&Offer {
        state_dir: &StateDir::new("/nowhere"),
        row: &row,
        step: Some("not_yours"),
        prs: &[],
        head: false,
        nested: false,
        by_itself: false,
    });
    assert_eq!(offered["label"], "Claim");
    assert_eq!(offered["act"], "unclaim");

    keep::Keep::on(&conn)
        .note_put(
            claimed::NOTE,
            "ABC-1",
            &json!({"by": "me", "who": "session", "own": "by hand", "at": "2026-11-19T14:02:00Z"})
                .to_string(),
        )
        .unwrap();
    let own = Button {
        conn: &conn,
        key: "ABC-1",
    }
    .of(&Offer {
        state_dir: &StateDir::new("/nowhere"),
        row: &row,
        step: Some("not_yours"),
        prs: &[],
        head: false,
        nested: false,
        by_itself: false,
    });
    assert_eq!(own, Value::Null);
}
