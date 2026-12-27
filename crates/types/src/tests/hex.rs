use super::{BadHex, Hex};

#[test]
fn decodes_valid_hex_in_either_case() {
    assert_eq!(Hex::decode("").unwrap(), Vec::<u8>::new());
    assert_eq!(Hex::decode("000aFf").unwrap(), vec![0x00, 0x0a, 0xff]);
}

#[test]
fn rejects_odd_length_and_non_hex_input() {
    assert_eq!(Hex::decode("abc"), Err(BadHex));
    assert_eq!(Hex::decode("zz"), Err(BadHex));
    assert_eq!(Hex::decode("é"), Err(BadHex));
}
