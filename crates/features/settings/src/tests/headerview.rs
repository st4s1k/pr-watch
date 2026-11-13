use super::text;

#[test]
fn the_hours_say_when_they_start() {
    assert_eq!(text(false, ("08:00", "19:00"), true, 0), "always");
    assert_eq!(text(true, ("08:00", "08:00"), true, 0), "all day");
    assert_eq!(text(true, ("08:00", "19:00"), true, 600), "active now");
    assert_eq!(
        text(true, ("08:00", "19:00"), false, 300),
        "waits until 08:00"
    );
    assert_eq!(
        text(true, ("08:00", "19:00"), false, 1200),
        "waits until tomorrow 08:00"
    );
}
