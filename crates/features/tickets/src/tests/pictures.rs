use mockall::predicate::eq;
use prw_core::jira::ticket::Ticket;
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use serde_json::json;

use super::*;

const NO_LOGIN: &str = "Can't read Jira pictures: no Jira login";

fn file(id: &str, name: &str) -> Attachment {
    Attachment {
        id: id.into(),
        filename: name.into(),
        ..Attachment::default()
    }
}

fn picture(id: &str, name: &str) -> TicketPicture {
    TicketPicture {
        id: id.into(),
        name: name.into(),
    }
}

fn why<T: std::fmt::Debug>(read: Result<T, PicturesError>) -> String {
    read.unwrap_err().to_string()
}

fn mock_board() -> MockTicketBoard {
    MockTicketBoard::new()
}

#[test]
fn duplicate_attachment_filenames_are_kept_deterministically() {
    let files = vec![
        file("7", "diagram-flow.png"),
        file("5", "image-1.png"),
        file("6", "diagram-flow.png"),
    ];
    assert_eq!(
        Pictures::listed_files(files),
        [
            picture("6", "diagram-flow.png"),
            picture("7", "diagram-flow.png"),
            picture("5", "image-1.png"),
        ]
    );
}

#[test]
fn missing_thumbnail_falls_back_to_full_attachment_bytes() {
    let mut board = mock_board();
    board
        .expect_attachment_thumb()
        .with(eq("8"), eq(480), eq(240))
        .times(1)
        .returning(|_, _, _| {
            Err(Fail::Failed {
                status: Some(404),
                line: "HTTP 404".into(),
            })
        });
    board
        .expect_attachment_thumb()
        .with(eq("9"), eq(480), eq(240))
        .times(1)
        .returning(|_, _, _| Ok(Vec::new()));
    board.expect_attachment_bytes().returning(|id| match id {
        "8" => Ok(b"full-from-404".to_vec()),
        "9" => Ok(b"full-from-empty".to_vec()),
        _ => Err(Fail::Refused("403".into())),
    });
    let pictures = Pictures { board: Ok(&board) };
    assert_eq!(
        pictures.bytes("8", PictureSize::Thumb).unwrap(),
        b"full-from-404"
    );
    assert_eq!(
        pictures.bytes("9", PictureSize::Thumb).unwrap(),
        b"full-from-empty"
    );
}

#[test]
fn signed_out_of_jira_every_read_says_there_is_no_login() {
    let out = Pictures {
        board: Err(SignedOut::NothingSaved),
    };
    assert_eq!(why(out.listed("PRJ-1")), NO_LOGIN);
    assert_eq!(why(out.bytes("5", PictureSize::Thumb)), NO_LOGIN);
    assert_eq!(why(out.listed("bad")), "That is not a Jira key.");
}

#[test]
fn a_login_that_cannot_be_read_is_not_a_missing_one() {
    let out = Pictures {
        board: Err(SignedOut::Unread(Fail::Failed {
            status: None,
            line: "the keychain is locked".into(),
        })),
    };
    let locked = "Can't read Jira pictures: the keychain is locked";
    assert_eq!(why(out.listed("PRJ-1")), locked);
    assert_eq!(why(out.bytes("5", PictureSize::Thumb)), locked);
}

#[test]
fn each_read_asks_jira_for_its_own_part_and_a_failed_one_says_the_reason() {
    let mut board = mock_board();
    board
        .expect_read_ticket()
        .withf(|_, scope| *scope == TicketScope::Attachments)
        .returning(|key, _| {
            if key.as_str() != "PRJ-1" {
                return Err(Fail::Refused("401".into()));
            }
            let raw = json!({"key": "PRJ-1", "fields": {"attachment": [
                {"id": "5", "filename": "image-1.png"}
            ]}});
            Ok(Ticket::from_rest(raw, None, &[], false).unwrap())
        });
    board
        .expect_attachment_thumb()
        .with(eq("5"), eq(480), eq(240))
        .times(1)
        .returning(|_, _, _| Ok(b"small".to_vec()));
    board.expect_attachment_bytes().returning(|id| match id {
        "5" => Ok(b"whole".to_vec()),
        _ => Err(Fail::Refused("403".into())),
    });
    let pictures = Pictures { board: Ok(&board) };
    assert_eq!(
        pictures.listed("PRJ-1").unwrap(),
        [picture("5", "image-1.png")]
    );
    assert_eq!(pictures.bytes("5", PictureSize::Thumb).unwrap(), b"small");
    assert_eq!(pictures.bytes("5", PictureSize::Full).unwrap(), b"whole");
    assert_eq!(
        why(pictures.listed("PRJ-2")),
        "Can't read Jira pictures: 401"
    );
    assert_eq!(
        why(pictures.bytes("6", PictureSize::Full)),
        "Can't read Jira pictures: 403"
    );
}

#[test]
fn attachment_id_with_traversal_is_refused_before_calling_board() {
    let board = mock_board();
    let pictures = Pictures { board: Ok(&board) };
    for bad in ["../../myself", "10/20", ""] {
        for size in [PictureSize::Thumb, PictureSize::Full] {
            let err = pictures.bytes(bad, size).unwrap_err();
            assert!(
                matches!(err, PicturesError::Refused(_)),
                "bad={bad:?} size={size:?} err={err:?}"
            );
            assert!(
                err.to_string().contains("invalid attachment id"),
                "bad={bad:?} size={size:?} err={err:?}"
            );
        }
    }
}
