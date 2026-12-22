use super::*;
use prw_core::log;
use prw_store::store;
use prw_types::fresh_dir;

const KEY: &str = "orders#5";

#[test]
fn a_broken_row_refuses_each_read_in_plain_words_and_logs_the_parsers_once() {
    let folder = fresh_dir("prw-shelf-broken-row");
    let conn = store::open(&folder.join("state.db")).unwrap();
    keep::Keep::on(&conn)
        .put_picture(PR, KEY, 1_000_000, "{")
        .unwrap();
    let parser = serde_json::from_str::<Picture>("{")
        .unwrap_err()
        .to_string();
    let shelf = PictureShelf::new();

    let (reads, lines) =
        log::captured(|| [shelf.get(&conn, KEY), shelf.fresh(&conn, KEY)].map(Result::unwrap_err));

    for refused in reads {
        assert_eq!(
            refused,
            usage(
                "PR Watch cannot read what it stored about orders#5; the next check reads it again"
            )
        );
    }
    assert_eq!(
        lines,
        [format!(
            "the stored picture of orders#5 is not readable: {parser}"
        )]
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(folder);
}
