use super::{FlightPart, QueueRow};

#[test]
fn suppresses_duplicate_building_row_for_matching_or_shortened_shipping_item() {
    let row = QueueRow {
        title: "In-flight board reads each worker's stage and queue once".into(),
        building: true,
        ..QueueRow::default()
    };
    assert!(!FlightPart::shows_building_row(
        &row,
        "In-flight board reads each worker's stage and queue once"
    ));
    assert!(!FlightPart::shows_building_row(
        &row,
        "In-flight board reads each worker's stage"
    ));
    assert!(FlightPart::shows_building_row(
        &row,
        "A different item being shipped"
    ));
}
