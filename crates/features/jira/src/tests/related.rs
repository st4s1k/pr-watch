use super::*;

#[test]
fn a_ticket_named_twice_is_related_once() {
    let named = Related::named("PRJ-6, PRJ-7,PRJ-6,").unwrap();
    assert_eq!(named.to_string(), "PRJ-6, PRJ-7");
}
