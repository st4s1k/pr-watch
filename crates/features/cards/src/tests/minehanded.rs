use super::HandedBody;
use crate::items::HandedChange;
use crate::owncard::OwnCard;

#[test]
fn a_windows_conflict_file_path_keeps_only_its_file_name() {
    let mut pr = OwnCard::calm();
    pr.handed = vec![HandedChange {
        id: "1".into(),
        closed: None,
        what: r"Stopped. It conflicts in C:\work\orders\src\a.rs.".into(),
        why: String::new(),
        by: "me".into(),
        finding: String::new(),
        at: "2026-12-20T10:00:00Z".into(),
        open: false,
        done: None,
    }];
    let body = HandedBody::build(&pr, "1", 1_700_000_000).unwrap();
    assert_eq!(body.files[0].name, "a.rs");
    assert_eq!(body.files[0].path, r"C:\work\orders\src\a.rs");
}
