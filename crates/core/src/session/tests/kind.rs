use super::Kind;

#[test]
fn every_stored_kind_word_parses_back_to_the_same_kind() {
    for kind in Kind::ALL {
        assert_eq!(Kind::parse(kind.word()), Some(kind));
    }
    assert_eq!(Kind::parse("its"), None);
}
