use prw_dev::flight::FlightPart;
use prw_dev::reader::queue::QueueRow;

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

#[test]
fn at_words_prefixes_bare_time_only() {
    assert_eq!(FlightPart::at_words("21:58"), "at 21:58");
    assert_eq!(FlightPart::at_words("yesterday 21:58"), "yesterday 21:58");
    assert_eq!(FlightPart::at_words("Mon 21:58"), "Mon 21:58");
    assert_eq!(FlightPart::at_words("20 Dec 21:58"), "20 Dec 21:58");
}
