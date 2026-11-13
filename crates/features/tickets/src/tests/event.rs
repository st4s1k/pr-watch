use super::*;

#[test]
fn every_word_parses_to_its_variant_and_back() {
    for event in StepEvent::ALL {
        assert_eq!(StepEvent::parse(event.as_str()), Some(*event));
    }
}

#[test]
fn a_word_that_is_no_variant_is_refused() {
    assert_eq!(StepEvent::parse("build-it"), None);
    assert_eq!(StepEvent::parse(""), None);
}

#[test]
fn every_word_of_the_table_is_a_variant() {
    let table = crate::step::table();
    for row in &table.rows {
        assert!(StepEvent::parse(row.event).is_some(), "{}", row.event);
    }
}
