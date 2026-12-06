use super::*;

#[test]
fn your_session_on_a_ticket_is_named_like_every_session() {
    let record = Mine::ticket_record("PRJ-1725", "orders").unwrap();
    assert_eq!(record.id.as_str(), "PRJ-1725-orders-mine");
    assert_eq!(record.key, crate::sessionkey::SessionKey::parse("PRJ-1725"));
}
