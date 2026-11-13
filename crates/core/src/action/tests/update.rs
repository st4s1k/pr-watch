use super::*;

#[test]
fn a_word_of_the_updates_parses_once_and_any_other_shape_into_the_usage_line() {
    assert_eq!(parse(&["apply"]), Ok(Update::Apply));
    for rest in [&[][..], &["apply", "now"], &["later"]] {
        assert_eq!(parse(rest), Err(usage(USAGE)), "{rest:?}");
    }
}
