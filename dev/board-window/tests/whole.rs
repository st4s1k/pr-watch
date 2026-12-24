use prw_dev::whole::WholeNumber;

#[test]
fn number_formats_whole_and_fractional_values() {
    assert_eq!(WholeNumber::text(3.0), "3");
    assert_eq!(WholeNumber::text(2.5), "2.5");
    assert_eq!(WholeNumber::text(1e15), 1e15_f64.to_string());
}
