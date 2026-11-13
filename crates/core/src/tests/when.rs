use super::*;

fn at(stamp: &str) -> i64 {
    clock::parse(stamp).unwrap()
}

#[test]
fn a_time_is_said_by_how_far_it_is() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let now = at("2026-11-02T10:00:00Z");
    assert_eq!(when(at("2026-11-02T09:22:00Z"), now), "09:22");
    assert_eq!(when(at("2026-11-01T23:50:00Z"), now), "yesterday 23:50");
    assert_eq!(when(at("2026-11-03T08:00:00Z"), now), "tomorrow 08:00");
    assert_eq!(when(at("2026-10-31T14:41:00Z"), now), "Sat 14:41");
    assert_eq!(when(at("2026-09-26T14:41:00Z"), now), "26 Sept 14:41");
    assert_eq!(when(at("2025-12-24T07:05:00Z"), now), "24 Dec 2025 07:05");
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

#[test]
fn a_span_is_rounded_as_the_pages_do() {
    assert_eq!(span(42), "42 s");
    assert_eq!(span(38 * 60), "38 min");
    assert_eq!(span(59 * 60 + 40), "1 h");
    assert_eq!(span(3 * 3600), "3 h");
    assert_eq!(span(23 * 3600 + 40 * 60), "1 d");
    assert_eq!(span(2 * 86400), "2 d");
    assert_eq!(span(6 * 86400 + 80_000), "1 w");
    assert_eq!(span(18 * 604_800), "18 w");
    assert_eq!(span(-5), "0 s");
}
