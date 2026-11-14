use super::WorkingHours;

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
