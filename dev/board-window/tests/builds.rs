// The Builds row of the Status popup, between Watchdog and Read (the maintainer, 2026-10-31, "Build as drawn"): which Mac holds
// the build lock, from the typed lock the reader made (reader/originlock.rs). Another Mac building is normal: a plain row with a
// dashed mark, not in Status's number. No network is not: amber and counted.
mod common;
use common::saved;
use common::{drawn_from, open_status, set_build_lock, settle, status, H, WIDE};
use eframe::egui::{Order, Rect};
use egui_kittest::kittest::Queryable;
use jiff::{tz::TimeZone, Timestamp, ToSpan};
use prw_dev::reader::originlock::BuildLock;
use prw_dev::Board;
use serde_json::Value;

const HOST: &str = "Studio Mac";

/// `days` days ago at `hour`:`min` of this Mac's own time, in UTC as the runner writes a time (2026-10-31T12:02:00Z)
fn ago_at(days: i64, hour: i8, min: i8) -> String {
    let tz = TimeZone::system();
    let day = Timestamp::now()
        .to_zoned(tz.clone())
        .date()
        .checked_sub(days.days())
        .expect("a day");
    let at = day.at(hour, min, 0, 0).to_zoned(tz).expect("a time");
    at.timestamp().strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn other(since: &str) -> BuildLock {
    BuildLock::Other {
        host: HOST.into(),
        since: since.into(),
    }
}

/// The saved read, calm, with the lock given
fn calm(lock: BuildLock) -> Value {
    let mut r = saved();
    set_build_lock(&mut r, lock);
    r
}

fn opened(r: Value) -> H {
    let mut h = drawn_from(Board::new(r), WIDE);
    open_status(&mut h);
    h
}

/// The weekday `days` days ago, as the Builds row says a time within the week ("Wed")
fn weekday(days: i64) -> String {
    let day = Timestamp::now()
        .to_zoned(TimeZone::system())
        .date()
        .checked_sub(days.days())
        .expect("a day");
    day.strftime("%a").to_string()
}

/// The rect of the open popup, in points
fn popup_rect(h: &H) -> Rect {
    h.ctx.memory(|m| {
        m.layer_ids()
            .filter(|l| l.order == Order::Foreground)
            .filter_map(|l| m.area_rect(l.id))
            .fold(Rect::NOTHING, |all, r| all.union(r))
    })
}

#[test]
fn builds_says_what_the_lock_file_says() {
    let took = ago_at(0, 14, 2);
    let cases = [
        (
            BuildLock::Here {
                since: took.clone(),
            },
            "Here".to_string(),
            "Status",
        ),
        (
            other(&took),
            "On Studio Mac since 14:02".to_string(),
            "Status",
        ),
        (
            other(&ago_at(1, 14, 2)),
            "On Studio Mac since yesterday 14:02".to_string(),
            "Status",
        ),
        (
            other(&ago_at(3, 14, 2)),
            format!("On Studio Mac since {} 14:02", weekday(3)),
            "Status",
        ),
        (other(""), "On Studio Mac".to_string(), "Status"),
        (BuildLock::NoneHeld, "No lock held".to_string(), "Status"),
        (
            BuildLock::NoNetwork { mine: false },
            "No network".to_string(),
            "Status 1",
        ),
        (
            BuildLock::NoNetwork { mine: true },
            "No network".to_string(),
            "Status 1",
        ),
    ];
    for (lock, state, button) in cases {
        let h = opened(calm(lock.clone()));
        assert_eq!(status(&h), button, "{lock:?}");
        h.get_by_label(&state);
    }
    opened(calm(BuildLock::NoNetwork { mine: false }))
        .get_by_label("The lock cannot be taken, so no build starts.");
    opened(calm(BuildLock::NoNetwork { mine: true }))
        .get_by_label("The lock is not renewed, so no new build starts.");
}

#[test]
fn the_pointer_on_builds_says_what_the_lock_is() {
    let mut h = opened(calm(other(&ago_at(0, 14, 2))));
    let popup = popup_rect(&h);
    let at = h
        .query_all_by_label("Builds")
        .map(|n| n.rect())
        .find(|r| popup.contains(r.center()))
        .expect("the Builds row");
    h.hover_at(at.center());
    for _ in 0..6 {
        settle(&mut h);
    }
    h.get_by_label_contains(
        "One Mac builds at a time, the one that holds the build lock on origin",
    );
}

#[test]
fn a_lock_the_reader_could_not_read_is_no_lock_and_is_counted_in_the_read_row() {
    let mut r = saved();
    r["build_lock"] =
        serde_json::json!(Err::<BuildLock, _>("state/origin-lock.json does not parse"));
    common::set_unread(&mut r, &["Builds: state/origin-lock.json does not parse"]);
    let mut h = drawn_from(Board::new(r), WIDE);
    assert_eq!(status(&h), "Status 1", "the Read row counts it");
    open_status(&mut h);
    h.get_by_label_contains("state/origin-lock.json does not parse");
}

/// A very long host name wraps inside the popup, which keeps its width
#[test]
fn a_long_host_wraps_inside_the_popup() {
    let host = "Studio-Mac-Pro-16-inch-2024-the-one-in-the-hallway-next-to-the-big-window";
    let h = opened(calm(BuildLock::Other {
        host: host.into(),
        since: ago_at(0, 14, 2),
    }));
    let popup = popup_rect(&h);
    assert!(
        popup.width() <= 480.0 + 2.0 * 9.0,
        "the popup is {} points wide",
        popup.width()
    );
    let state = h.get_by_label_contains(host);
    assert!(
        state.rect().max.x <= popup.max.x,
        "the words run past the popup"
    );
    assert!(
        state.rect().height() > 25.0,
        "a host that long takes more than a line"
    );
}
