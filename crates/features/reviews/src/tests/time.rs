use super::*;

fn at(text: &str) -> i64 {
    clock::parse(text).unwrap()
}

#[test]
fn the_hours_begin_at_their_start_in_the_zone() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let hours = Some((9 * 60, 17 * 60));
    assert_eq!(Day::hours_begin(hours, at("2026-11-02T10:00:00Z")), None);
    assert_eq!(
        Day::hours_begin(hours, at("2026-11-02T20:00:00Z")),
        Some(at("2026-11-03T09:00:00Z"))
    );
    assert_eq!(
        Day::hours_begin(hours, at("2026-11-03T07:00:30Z")),
        Some(at("2026-11-03T09:00:00Z"))
    );
    assert_eq!(Day::hours_begin(None, at("2026-11-02T03:00:00Z")), None);
}

#[test]
fn the_limit_resets_at_the_next_local_midnight() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    assert_eq!(
        Day::midnight(at("2026-11-02T10:10:00Z")),
        at("2026-11-03T00:00:00Z")
    );
    assert_eq!(Day::name(at("2026-11-02T23:59:59Z")), "2026-11-02");
    assert_ne!(
        Day::name(at("2026-11-02T23:59:59Z")),
        Day::name(at("2026-11-03T00:00:00Z"))
    );
}
