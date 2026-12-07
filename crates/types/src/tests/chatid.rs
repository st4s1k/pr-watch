use super::*;

#[test]
fn a_chat_id_is_eight_lowercase_hex_digits() {
    let id = ChatId::parse("0a1b2c3d").expect("eight lowercase hex digits");
    assert_eq!(id.as_str(), "0a1b2c3d");
    for raw in ["0a1b2c3", "0a1b2c3d4", "0A1b2c3d", "0a1b2c3g"] {
        assert!(ChatId::parse(raw).is_none(), "{raw} is no chat id");
    }
}
