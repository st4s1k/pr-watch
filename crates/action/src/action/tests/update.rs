use super::*;
use prw_types::binary::Binary;

#[test]
fn a_word_of_the_updates_parses_once_and_any_other_shape_into_the_usage_line() {
    assert_eq!(parse(&["apply"]), Ok(Update::Apply));
    assert_eq!(parse(&["releases"]), Ok(Update::Releases));
    for rest in [
        &[][..],
        &["apply", "now"],
        &["releases", "extra"],
        &["later"],
    ] {
        assert_eq!(parse(rest), Err(usage(Binary::said(USAGE))), "{rest:?}");
    }
}
