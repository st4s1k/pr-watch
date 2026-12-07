use prw_store::store;

use super::*;

#[test]
fn a_settled_card_forgets_its_kept_comments() {
    let dir = std::env::temp_dir().join(format!("prw-commentbefore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let pr: PrKey = "orders#1".parse().unwrap();
    let comment = CommentBefore { pr: &pr, id: "55" };
    let kept = Kept {
        last: 1,
        edits: vec![Before {
            mark: 1,
            review: true,
            body: "old".into(),
            wrote: "new".into(),
            shown: false,
        }],
    };
    comment.keep(&conn, &kept).unwrap();
    let mut picture = Picture {
        key: pr.to_string(),
        ..Picture::default()
    };

    CommentBefore::forget_closed(&conn, &picture).unwrap();
    assert_eq!(comment.get(&conn).unwrap(), kept);

    picture.merged = true;
    CommentBefore::forget_closed(&conn, &picture).unwrap();
    assert_eq!(comment.get(&conn).unwrap(), Kept::default());
    let _ = std::fs::remove_dir_all(dir);
}
