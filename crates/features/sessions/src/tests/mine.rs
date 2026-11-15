use super::*;

#[test]
fn your_session_on_a_ticket_is_named_like_every_session() {
    let record = Mine::ticket_record("API-8086", "orders");
    assert_eq!(record.id, "API-8086-orders-mine");
    assert_eq!(record.key, "API-8086");
}
