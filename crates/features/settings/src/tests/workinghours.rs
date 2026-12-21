use super::WorkingHours;
use prw_core::config::Settings;
use serde_json::json;

fn hours(on: bool, from: &str, to: &str) -> WorkingHours {
    WorkingHours {
        from: from.into(),
        to: to.into(),
        on,
    }
}

#[test]
fn the_hours_say_when_they_start() {
    assert_eq!(hours(false, "08:00", "19:00").text(true, 0), "always");
    assert_eq!(hours(true, "08:00", "08:00").text(true, 0), "all day");
    assert_eq!(hours(true, "08:00", "19:00").text(true, 600), "active now");
    assert_eq!(
        hours(true, "08:00", "19:00").text(false, 300),
        "waits until 08:00"
    );
    assert_eq!(
        hours(true, "08:00", "19:00").text(false, 1200),
        "waits until tomorrow 08:00"
    );
}

#[test]
fn the_checker_keeps_the_hours_the_page_shows() {
    let rows = [
        (
            json!({"working_hours": {"on": true}}),
            "08:00",
            "19:00",
            (480, 1140),
        ),
        (
            json!({"working_hours": {"on": true, "from": "9", "to": "19:00"}}),
            "08:00",
            "19:00",
            (480, 1140),
        ),
        (
            json!({"working_hours": {"on": true, "from": "25:00", "to": "19:00"}}),
            "08:00",
            "19:00",
            (480, 1140),
        ),
        (
            json!({"working_hours": {"to": "19:00"}}),
            "08:00",
            "19:00",
            (480, 1140),
        ),
        (
            json!({"auto_review": {"hours": {"on": true, "from": "09:00", "to": "17:00"}}}),
            "09:00",
            "17:00",
            (540, 1020),
        ),
    ];
    for (raw, from, to, checker) in rows {
        let page = WorkingHours::of(&raw);
        assert!(page.on, "{raw}");
        assert_eq!((page.from.as_str(), page.to.as_str()), (from, to), "{raw}");
        assert_eq!(
            Settings::from(raw.clone()).working_hours(),
            Some(checker),
            "{raw}"
        );
    }
}
