use super::*;

#[test]
fn every_step_word_is_an_event_the_step_table_has() {
    let table = crate::step::table();
    for (word, event, target) in STEPS {
        assert!(
            table
                .rows
                .iter()
                .any(|row| row.event == event.as_str() && row.to == target),
            "{word}"
        );
    }
}
