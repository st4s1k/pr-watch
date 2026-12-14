use crate::common;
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
fn an_opened_row_shows_its_whole_title_wrapped_in_a_drawer_below_the_row() {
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
    let rects: Vec<_> = h
        .query_all_by_label_contains(LONG)
        .map(|n| n.rect())
        .collect();
    assert_eq!(
        rects.len(),
        2,
        "opened: row strip keeps its cut title and drawer shows the full title below"
    );
    let drawer = rects
        .into_iter()
        .max_by(|a, b| a.min.y.total_cmp(&b.min.y))
        .expect("drawer title");
    assert!(
        drawer.min.y > closed.max.y,
        "drawer renders below the row: {drawer:?} vs {closed:?}"
    );
    assert!(
        drawer.height() > closed.height() * 1.5,
        "wrapped: {drawer:?} vs {closed:?}"
    );
    assert!(
        drawer.min.x < closed.min.x,
        "drawer uses the full table width instead of column 2: {drawer:?} vs {closed:?}"
    );
    assert_eq!(
        h.query_all_by_label_contains("Why: the old zip is slow.")
            .count(),
        1
    );
    picture(&mut h, "opened-row-long-title", None);
}
