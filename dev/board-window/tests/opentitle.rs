// An opened table row shows its title once, whole and wrapped in its own Title cell, and the Later table has no Kept because
// column (the item devboard-queue-tables-three-changes; the maintainer, 2026-11-14 01:42: "Yes, one item"). With
// BOARD_PICTURES=<folder> each test also saves its picture.
mod common;
use common::{picture, running, saved, settle, tall, WIDE};

use egui_kittest::kittest::Queryable;
use serde_json::json;

const LONG: &str = "Every lane header counts its later items and the Later table gives its titles the room that Kept because took, so that a long title is read whole and wrapped inside its own Title cell without a second copy of it under the row";

#[test]
fn the_later_table_has_no_kept_because_column_and_its_opened_row_still_shows_the_valuable_line() {
    let mut read = saved();
    read["later"] = json!({"queue": {"rows": [{"title": "A later item", "day": "10-22 23:24", "valuable": "Valuable: kept for the picture", "id": "later-item", "md": "Why: later."}]}});
    let mut h = running(read, &prw_dev::Recorder::new(), WIDE);
    tall(&mut h);
    h.state_mut().folded.remove("FEATURES LATER");
    settle(&mut h);
    assert_eq!(
        h.query_all_by_label("Kept because").count(),
        0,
        "the column is gone"
    );
    assert!(
        h.query_by_label_contains("A later item").is_some(),
        "the Later table is drawn, open"
    );
    h.state_mut().selected = Some("FEATURES LATER".into());
    h.get_by_label_contains("A later item").click();
    settle(&mut h);
    assert_eq!(
        h.query_all_by_label_contains("Valuable: kept for the picture")
            .count(),
        1
    );
    picture(&mut h, "later-table-opened", None);
}

#[test]
fn an_opened_row_shows_its_whole_title_once_wrapped_in_its_title_cell() {
    let mut read = saved();
    read["done"]["queue"] = json!({"Ok": [
        {"day": "10-29 12:00", "title": LONG, "sonar": "clean", "sha": "abc1234", "md": "Why: the old zip is slow."},
    ]});
    let mut h = running(read, &prw_dev::Recorder::new(), WIDE);
    tall(&mut h);
    h.state_mut().selected = Some("FEATURES DONE".into());
    assert_eq!(
        h.query_all_by_label_contains(LONG).count(),
        1,
        "closed: once, cut"
    );
    let closed = h.get_by_label_contains(LONG).rect();
    h.get_by_label_contains(LONG).click();
    settle(&mut h);
    settle(&mut h);
    assert_eq!(
        h.query_all_by_label_contains(LONG).count(),
        1,
        "opened: the title is not drawn again under the row"
    );
    let opened = h.get_by_label_contains(LONG).rect();
    assert!(
        opened.height() > closed.height() * 1.5,
        "wrapped: {opened:?} vs {closed:?}"
    );
    assert!(
        (opened.min.x - closed.min.x).abs() < 0.5,
        "it stays in its Title cell"
    );
    assert_eq!(
        h.query_all_by_label_contains("Why: the old zip is slow.")
            .count(),
        1
    );
    picture(&mut h, "opened-row-long-title", None);
}
