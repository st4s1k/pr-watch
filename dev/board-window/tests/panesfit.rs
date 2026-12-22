use crate::common;
use crate::paneswidth::draw_card;
use crate::tableslot::all_shown;
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use prw_dev::panes::DevCard;
use prw_dev::reader::when::When;
use prw_dev::Board;
use serde_json::Value;

#[test]
fn a_time_with_no_room_for_its_hour_keeps_its_whole_day() {
    for width in [300.0, 360.0, 480.0] {
        let h = draw_card(DevCard::BuildAlerts, width, Board::new(common::saved()));
        let whens: Vec<_> = all_shown(&h)
            .into_iter()
            .filter(|s| s.words.starts_with("yest"))
            .collect();
        assert!(!whens.is_empty());
        for s in whens {
            assert!(!s.cut, "{} is cut at {width}", s.words);
        }
    }
}

#[test]
fn buttons_that_wrap_under_a_heading_start_under_its_title() {
    let h = draw_card(DevCard::BuildAlerts, 300.0, Board::new(common::saved()));
    let title = all_shown(&h)
        .into_iter()
        .find(|s| s.words == "Errors")
        .expect("no Errors heading")
        .seen;
    let clear = h
        .get(By::new().label("Clear done").role(Role::Button))
        .rect();
    assert!(
        clear.top() > title.bottom() - 1.0,
        "the buttons did not wrap"
    );
    assert!((clear.left() - title.left()).abs() < 1.0);
}

#[test]
fn topics_and_digs_nobody_read_yet_are_not_called_none() {
    let mut read = common::saved();
    read["topics"] = Value::Null;
    read["digs"] = Value::Null;
    let h = draw_card(DevCard::Topics, 480.0, Board::new(read));
    h.get_by_label("Topics not read yet.");
    h.get_by_label("Digs not read yet.");
    assert!(h.query_by_label("No open topics.").is_none());
}

#[test]
fn an_error_of_last_week_keeps_its_day_and_month_in_a_narrow_pane() {
    let mut read = common::saved();
    let seen: jiff::Timestamp = "2026-12-05T14:41:00Z".parse().unwrap();
    let now: jiff::Timestamp = "2026-12-13T14:41:00Z".parse().unwrap();
    let said = When::said(seen, &now.to_zoned(jiff::tz::TimeZone::UTC));
    let rows = read["errors"]["Ok"]["rows"].as_array_mut().unwrap();
    for row in rows {
        row["when"] = said.clone().into();
    }
    let h = draw_card(DevCard::BuildAlerts, 360.0, Board::new(read));
    let whens: Vec<_> = all_shown(&h)
        .into_iter()
        .filter(|s| s.words.starts_with('5'))
        .collect();
    assert!(!whens.is_empty());
    for s in whens {
        assert_eq!((s.words.as_str(), s.cut), ("5 Dec", false));
    }
}
