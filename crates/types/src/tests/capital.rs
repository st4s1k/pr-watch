use super::capital;

#[test]
fn empty_text_gives_empty_text() {
    assert_eq!(capital(""), "");
}

#[test]
fn first_letter_goes_up_and_the_rest_stays() {
    assert_eq!(capital("draft"), "Draft");
    assert_eq!(capital("Draft"), "Draft");
    assert_eq!(capital("dRAFT"), "DRAFT");
}

#[test]
fn a_non_ascii_letter_goes_up() {
    assert_eq!(capital("élan"), "Élan");
}

#[test]
fn a_letter_that_goes_up_to_two_letters() {
    assert_eq!(capital("ßa"), "SSa");
}

#[test]
fn a_first_character_that_has_no_upper_case_stays() {
    assert_eq!(capital("1 pr"), "1 pr");
    assert_eq!(capital(" x"), " x");
}
