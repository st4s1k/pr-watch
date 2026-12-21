use prw_answers::tickets::{StepsView, TicketGroup, TicketRow, Tickets};
use serde_json::json;

use crate::tabjson::TabJson;

fn stepped(key: &str) -> TicketRow {
    TicketRow {
        key: key.into(),
        steps: Some(StepsView {
            done: "Done".into(),
            ..StepsView::default()
        }),
        ..TicketRow::default()
    }
}

fn answer() -> Tickets {
    let fold = TicketGroup {
        id: "status:2:open".into(),
        rows: vec![
            TicketRow {
                subtasks: vec![stepped("SHOP-2")],
                ..stepped("SHOP-1")
            },
            stepped("SHOP-4"),
        ],
        ..TicketGroup::default()
    };
    Tickets {
        checking: true,
        groups: vec![
            TicketGroup {
                id: "active:2".into(),
                sprints: vec![fold],
                ..TicketGroup::default()
            },
            TicketGroup {
                id: "waiting".into(),
                ..TicketGroup::default()
            },
            TicketGroup {
                id: "backlog".into(),
                rows: vec![stepped("SHOP-9")],
                ..TicketGroup::default()
            },
        ],
        ..Tickets::default()
    }
}

#[test]
fn the_printed_answer_has_no_checking_word_as_the_tab_never_knew_it() {
    assert!(TabJson::of(&answer()).get("checking").is_none());
}

#[test]
fn steps_without_a_pr_print_a_null_pr_as_they_always_did_and_send_none() {
    let printed = TabJson::of(&answer());
    let groups = &printed["groups"];
    assert_eq!(groups[2]["rows"][0]["steps"]["pr"], json!(null));
    assert_eq!(
        groups[0]["sprints"][0]["rows"][0]["subtasks"][0]["steps"]["pr"],
        json!(null)
    );
    let sent = serde_json::to_value(answer()).unwrap();
    assert!(sent["groups"][2]["rows"][0]["steps"].get("pr").is_none());
}

#[test]
fn every_group_but_the_waiting_one_prints_sprints_and_only_status_fold_rows_print_subtasks() {
    let printed = TabJson::of(&answer());
    let groups = &printed["groups"];
    assert_eq!(groups[2].get("sprints"), Some(&json!(null)));
    assert!(groups[1].get("sprints").is_none());
    assert!(groups[0]["sprints"][0].get("sprints").is_none());
    let fold_rows = &groups[0]["sprints"][0]["rows"];
    assert_eq!(fold_rows[1].get("subtasks"), Some(&json!(null)));
    assert_eq!(fold_rows[0]["subtasks"][0]["key"], "SHOP-2");
    assert!(groups[2]["rows"][0].get("subtasks").is_none());
}
