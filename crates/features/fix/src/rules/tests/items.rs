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
