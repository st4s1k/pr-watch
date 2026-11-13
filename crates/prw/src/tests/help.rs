use super::*;

#[test]
fn help_knows_a_listed_word_and_a_switch_and_leaves_out_the_old_and_the_checkout_presses() {
    for word in ["version", "report", "writing", "auto-fix-on"] {
        assert!(answer(&[word]).is_ok(), "{word} has no help");
    }
    for word in [
        "nope",
        "not-mine",
        "comment",
        "change-done",
        "checkout-keep",
        "checkout-throw",
    ] {
        assert!(answer(&[word]).is_err(), "{word} has help");
    }
    let line = unknown(&["nope"]);
    assert!(
        line.starts_with("nope is not a word of prw: version, db, paths, "),
        "{line}"
    );
    assert!(
        line.ends_with(", watch, update, writing, and the switches `<id>-on` and `<id>-off`"),
        "{line}"
    );
}

#[test]
fn a_session_s_help_names_its_own_kind_in_the_words_line() {
    let line = answer_for(&["resolve"], Some("review")).unwrap();
    assert!(line.contains("`prw guard words review`"), "{line}");
    assert!(!line.contains("<kind>"), "{line}");
    let line = answer_for(&["version"], None).unwrap();
    assert!(line.contains("`prw guard words <kind>`"), "{line}");
}
