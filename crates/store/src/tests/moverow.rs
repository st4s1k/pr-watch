use std::path::Path;

use super::MoveRow;
use crate::store::{open, Db, SqlError};

fn moved() -> Db {
    let db = open(Path::new(":memory:")).unwrap();
    db.write(|tx| {
        tx.exec(
            "INSERT INTO moves (id, tbl, key, event, frm, \"to\", \"by\", at, why, version, refused) VALUES
             (1, 'pr', 'shop#1', 'seen', '', 'draft', 'app', 50, '', 1, 0),
             (2, 'pass', 'shop#1', 'start', '', 'running', 'app', 40, '', 1, 0),
             (3, 'pr', 'shop#1', 'opened', 'draft', 'open', 'app', 30, '', 2, 0),
             (4, 'pr', 'shop#2', 'seen', '', 'draft', 'app', 20, '', 1, 0),
             (5, 'pr', 'shop#1', 'closed', 'open', 'closed', 'app', 10, '', 3, 1)",
            [],
        )?;
        Ok::<(), SqlError>(())
    })
    .unwrap();
    db
}

fn ids(rows: &[MoveRow]) -> Vec<i64> {
    rows.iter().map(|row| row.id).collect()
}

#[test]
fn the_newest_moves_come_newest_first_without_the_refused_one() {
    let rows = MoveRow::newest_first(&moved(), 3).unwrap();
    assert_eq!(ids(&rows), [4, 3, 2]);
}

#[test]
fn the_moves_of_a_key_come_in_order_without_a_refused_one_or_another_tables() {
    let rows = MoveRow::of_key(&moved(), "pr", "shop#1").unwrap();
    assert_eq!(ids(&rows), [1, 3]);
}

#[test]
fn the_last_time_a_state_was_left_counts_only_the_keys_asked_for_and_no_refused_move() {
    let db = moved();
    let left = |state: &str, keys| MoveRow::last_left(&db, "pr", state, &keys).unwrap();
    assert_eq!(left("draft", "shop#".."shop#2"), Some(30));
    assert_eq!(left("draft", "shop#2".."shop#3"), None);
    assert_eq!(left("open", "shop#".."shop#2"), None);
}
