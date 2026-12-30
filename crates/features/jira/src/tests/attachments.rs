use mockall::predicate::eq;
use prw_core::jira::ticket::Ticket;
use prw_core::ticketboard::{MockTicketBoard, TicketScope};
use prw_types::TicketKey;
use serde_json::json;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn board_with_attachments(
    attachments: serde_json::Value,
    bytes: Option<(&'static str, &'static [u8])>,
) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_read_ticket()
        .with(eq(tk("PRJ-1")), eq(TicketScope::Attachments))
        .returning(move |_, _| {
            Ok(Ticket::from_rest(
                json!({"key": "PRJ-1", "fields": {"attachment": attachments}}),
                None,
                &[],
                false,
            )
            .unwrap())
        });
    if let Some((id, payload)) = bytes {
        board
            .expect_attachment_bytes()
            .with(eq(id))
            .times(1)
            .returning(move |_| Ok(payload.to_vec()));
    }
    board
}

#[test]
fn a_file_is_saved_under_a_safe_name_and_read_only_when_it_is_missing() {
    let board = board_with_attachments(
        json!([{"id": "5",
            "filename": "shot one.png", "size": 3, "created": "2026-10-28",
            "author": {"displayName": "Ann"}}]),
        Some(("5", b"abc")),
    );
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

#[test]
fn attachments_reject_traversal_ids_and_filenames() {
    let folder = std::env::temp_dir().join(format!("prw-attachments-bad-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let dir = folder.to_string_lossy().into_owned();

    for (id, filename) in [
        ("../../etc/passwd", "dup.png"),
        ("..", "dup.png"),
        ("/abs", "dup.png"),
        ("a/b", "dup.png"),
        ("5", ".."),
        ("5", "."),
        ("5", "../../etc/passwd"),
        ("5", "/abs"),
        ("5", "a/b"),
    ] {
        let board = board_with_attachments(
            json!([
                {"id": id, "filename": filename, "size": 3, "created": "2026-10-28", "author": {"displayName": "Ann"}},
                {"id": "6", "filename": filename, "size": 3, "created": "2026-10-29", "author": {"displayName": "Ann"}}
            ]),
            None,
        );
        let files = Attachments {
            board: &board,
            key: "PRJ-1",
            dir: &dir,
        };
        assert!(files.save().is_err(), "id={id} filename={filename}");
    }
    let _ = fs::remove_dir_all(folder);
}

#[cfg(unix)]
#[test]
fn jira_exports_and_early_logs_use_private_permissions() {
    use std::os::unix::fs::PermissionsExt;

    use crate::export::Export;
    use crate::Filing;
    use prw_types::statedir::StateDir;

    let root = prw_types::fresh_dir("prw-jira-private-perms");
    let state_dir = StateDir::new(root.join("state"));
    let tickets_dir = root.join("tickets");
    prw_core::config::Settings::put(
        &state_dir,
        &["tickets_dir"],
        json!(tickets_dir.to_string_lossy().into_owned()),
    )
    .unwrap();
    prw_core::config::Settings::put(&state_dir, &["jira_team"], json!("Mine")).unwrap();
    prw_core::config::Settings::put(
        &state_dir,
        &["repos"],
        json!([{"repo": "acme/acme-orders", "name": "orders"}]),
    )
    .unwrap();

    let mut board = board_with_attachments(
        json!([{"id": "5",
            "filename": "spec.txt", "size": 6, "created": "2026-10-28",
            "author": {"displayName": "Ann"}}]),
        Some(("5", b"secret")),
    );
    board.expect_export_xml().returning(|key| {
        Ok(if key.as_str() == "PRJ-100" {
            "<rss><channel><item><key id=\"1\">PRJ-100</key><type id=\"5\">Epic</type></item></channel></rss>".into()
        } else {
            "<rss><channel><item><key id=\"1\">PRJ-1</key><type id=\"5\">Story</type><parent id=\"9\">PRJ-100</parent></item></channel></rss>".into()
        })
    });
    let filing = Filing::of(&state_dir).unwrap();
    Export::new(&board, None, &state_dir)
        .sync(&filing, "PRJ-1", Some("acme-orders"))
        .unwrap();

    let epic_dir = tickets_dir.join("acme-orders").join("PRJ-100");
    let story_dir = epic_dir.join("PRJ-1");
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

    assert_eq!(mode(&tickets_dir), 0o700);
    assert_eq!(mode(&tickets_dir.join("acme-orders")), 0o700);
    assert_eq!(mode(&epic_dir), 0o700);
    assert_eq!(mode(&story_dir), 0o700);
    assert_eq!(mode(&epic_dir.join("PRJ-100.xml")), 0o600);
    assert_eq!(mode(&story_dir.join("PRJ-1.xml")), 0o600);

    let att_dir = story_dir.join("attachments");
    let att_dir_str = att_dir.to_string_lossy().into_owned();
    Attachments {
        board: &board,
        key: "PRJ-1",
        dir: &att_dir_str,
    }
    .save()
    .unwrap();
    assert_eq!(mode(&att_dir), 0o700);
    assert_eq!(mode(&att_dir.join("spec.txt")), 0o600);

    let _ = fs::remove_dir_all(&root);
}
