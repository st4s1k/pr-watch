use super::*;

#[test]
fn your_session_on_a_ticket_is_named_like_every_session() {
    let record = Mine::ticket_record("API-4725", "orders");
    assert_eq!(record.id, "API-4725-orders-mine");
    assert_eq!(record.key, "API-4725");
}
