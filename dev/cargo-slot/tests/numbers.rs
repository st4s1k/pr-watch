use prw_cargo_slot::slots::Slots;

#[test]
fn normal_gives_half_the_cores() {
    assert_eq!(Slots::count_for(Some("normal"), 10), 5);
}

#[test]
fn away_gives_all_the_cores() {
    assert_eq!(Slots::count_for(Some("away"), 10), 10);
}

#[test]
fn a_missing_mode_gives_half_the_cores() {
    assert_eq!(Slots::count_for(None, 10), 5);
}

#[test]
fn one_core_still_gives_one_slot() {
    assert_eq!(Slots::count_for(Some("normal"), 1), 1);
    assert_eq!(Slots::count_for(None, 0), 1);
}

#[test]
fn the_mode_is_read_from_the_json_file_text() {
    assert_eq!(
        Slots::mode_in("{\n \"mode\": \"away\"\n}").as_deref(),
        Some("away")
    );
    assert_eq!(
        Slots::mode_in("{\"mode\":\"normal\"}").as_deref(),
        Some("normal")
    );
    assert_eq!(Slots::mode_in("{}"), None);
    assert_eq!(Slots::mode_in("not json"), None);
}

#[test]
fn a_build_that_goes_first_has_two_slots_more() {
    assert_eq!(Slots::first_count(5), 7);
    assert_eq!(Slots::first_count(1), 3);
}
