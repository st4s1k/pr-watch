use mockall::predicate::eq;
use prw_core::jira::ticket::Ticket;
use prw_core::ticketboard::ticketfields::TicketFields;
use prw_core::ticketboard::{MockTicketBoard, TicketScope};
use prw_types::TicketKey;
use serde_json::json;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn board() -> MockTicketBoard {
    MockTicketBoard::new()
}

#[test]
fn a_description_is_put_once_as_the_document_it_is() {
    let description = json!({"type": "doc", "version": 1, "content": []});
    let expected = TicketFields::from(json!({"description": description.clone()}));
    let mut board = board();
    board.expect_site().returning(|| "https://jira.test".into());
    board
        .expect_edit_ticket()
        .with(eq(tk("PRJ-1")), eq(expected))
        .times(1)
        .returning(|_, _| Ok(()));
    let said = Description {
        board: &board,
        key: "PRJ-1",
    }
    .replace(&description)
    .unwrap();
    assert_eq!(said, "204 https://jira.test/browse/PRJ-1\n");
}

#[test]
fn a_description_is_saved_to_the_file() {
    let mut board = board();
    board
        .expect_read_ticket()
        .with(eq(tk("PRJ-1")), eq(TicketScope::Description))
        .returning(|key, _| {
            Ok(Ticket {
                description: json!({"type": "doc"}),
                ..Ticket::stub(key.clone())
            })
        });
    let file = std::env::temp_dir().join(format!("prw-description-{}.json", std::process::id()));
    let path = file.to_string_lossy().into_owned();
    Description {
        board: &board,
        key: "PRJ-1",
    }
    .save(&path)
    .unwrap();
    let saved: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved, json!({"type": "doc"}));
    let _ = fs::remove_file(file);
}
