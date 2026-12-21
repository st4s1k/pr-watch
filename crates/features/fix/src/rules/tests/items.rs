use super::*;

#[test]
fn decide_ack_and_validate_reply() {
    let snap = AckSnap {
        key: "orders#1".into(),
        requested: Vec::new(),
        candidates: vec![
            AckCandidate {
                id: "f1".into(),
                mark: "f1@2".into(),
                comment_ids: Vec::new(),
                is_answerable_item: true,
            },
            AckCandidate {
                id: "f2".into(),
                mark: "f2".into(),
                comment_ids: Vec::new(),
                is_answerable_item: false,
            },
            AckCandidate {
                id: "t-1".into(),
                mark: "c42".into(),
                comment_ids: vec![42],
                is_answerable_item: true,
            },
        ],
        now: 500,
    };
    let (ack, out) = ItemsRule::decide_ack(&snap).unwrap();
    assert_eq!(ack.changes.len(), 2);
    assert_eq!(out, "orders#1: read f1, t-1\n");

    for asked in ["42", "c42"] {
        let (_, named_out) = ItemsRule::decide_ack(&AckSnap {
            requested: vec![asked.into()],
            ..AckSnap {
                key: snap.key.clone(),
                requested: Vec::new(),
                candidates: vec![AckCandidate {
                    id: "t-1".into(),
                    mark: "c42".into(),
                    comment_ids: vec![42],
                    is_answerable_item: true,
                }],
                now: 500,
            }
        })
        .unwrap();
        assert_eq!(named_out, format!("orders#1: read {asked}\n"));
    }

    let reply_err = ItemsRule::validate_reply(
        &ReplyCheckSnap {
            is_item: true,
            local_path_error: None,
            reworded: false,
        },
        Some("ok"),
    )
    .unwrap_err();
    assert_eq!(reply_err.line, GONE);
}

#[test]
fn an_ack_names_an_item_by_its_id_or_one_of_its_comment_numbers_and_nothing_else() {
    let thread = AckCandidate {
        id: "t-1".into(),
        mark: "c42".into(),
        comment_ids: vec![42],
        is_answerable_item: true,
    };
    assert!(thread.matches("t-1"));
    assert!(thread.matches("c42"));
    assert!(thread.matches("42"));
    assert!(!thread.matches("c7"));
    assert!(!thread.matches("t-2"));

    let unknown = AckSnap {
        key: "orders#1".into(),
        requested: vec!["c7".into()],
        candidates: vec![thread],
        now: 500,
    };
    let err = ItemsRule::decide_ack(&unknown).unwrap_err();
    assert!(err.line.contains("has no open c7"), "{}", err.line);
}

#[test]
fn a_shown_draft_is_one_line_cut_at_its_limit() {
    assert_eq!(ItemsRule::cut("Fixed\n  the   helper"), "Fixed the helper");
    let at_limit = "x".repeat(DRAFT_SHOWN);
    assert_eq!(ItemsRule::cut(&at_limit), at_limit);
    let over = "x".repeat(DRAFT_SHOWN + 1);
    assert_eq!(ItemsRule::cut(&over), format!("{at_limit}…"));
}
