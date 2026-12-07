use mockall::predicate::eq;
use prw_core::jira::ticket::Ticket;
use prw_core::ticketboard::{MockTicketBoard, TicketScope};
use prw_types::TicketKey;
use serde_json::json;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

#[test]
fn a_file_is_saved_under_a_safe_name_and_read_only_when_it_is_missing() {
    let mut board = MockTicketBoard::new();
    board
        .expect_read_ticket()
        .with(eq(tk("PRJ-1")), eq(TicketScope::Attachments))
        .returning(|_, _| {
            Ok(Ticket::from_rest(
                &json!({"key": "PRJ-1", "fields": {"attachment": [{"id": "5",
                "filename": "shot one.png", "size": 3, "created": "2026-10-28",
                "author": {"displayName": "Ann"}}]}}),
                None,
                &[],
                false,
            )
            .unwrap())
        });
    board
        .expect_attachment_bytes()
        .with(eq("5"))
        .times(1)
        .returning(|_| Ok(b"abc".to_vec()));
    let folder = std::env::temp_dir().join(format!("prw-attachments-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let dir = folder.to_string_lossy().into_owned();
    let files = Attachments {
        board: &board,
        key: "PRJ-1",
        dir: &dir,
    };
    let said = files.save().unwrap();
    assert!(said.contains("shot_one.png 3 Ann 2026-10-28"), "{said}");
    files.save().unwrap();
    assert_eq!(fs::read(folder.join("shot_one.png")).unwrap(), b"abc");
    let _ = fs::remove_dir_all(folder);
}
