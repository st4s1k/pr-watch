// An item's kind is any one word of lowercase letters and hyphens (the maintainer, 2026-11-04): the six known ones keep their
// order in a size, an unknown word builds after polish and shows as written; an empty or two-word kind is refused.
use prw_dev::reader::items::Kind;

fn kind(word: &str) -> Result<Kind, serde_json::Error> {
    serde_json::from_value(serde_json::Value::String(word.to_string()))
}

#[test]
fn an_unknown_kind_is_accepted_and_shows_as_written() {
    let k = kind("ui-fix").unwrap();
    assert_eq!(k, Kind::Other("ui-fix".to_string()));
    assert_eq!(k.word(), "ui-fix");
    assert_eq!(serde_json::to_string(&k).unwrap(), "\"ui-fix\"");
}

#[test]
fn the_six_known_kinds_stay_themselves() {
    for (w, k) in [
        ("bug", Kind::Bug),
        ("parity", Kind::Parity),
        ("behaviour", Kind::Behaviour),
        ("feature", Kind::Feature),
        ("docs", Kind::Docs),
        ("polish", Kind::Polish),
    ] {
        assert_eq!(kind(w).unwrap(), k);
        assert_eq!(k.word(), w);
    }
}

#[test]
fn an_unknown_kind_orders_after_polish() {
    let mut kinds = vec![
        kind("zzz").unwrap(),
        kind("polish").unwrap(),
        kind("aaa").unwrap(),
        kind("bug").unwrap(),
        kind("docs").unwrap(),
    ];
    kinds.sort();
    let words: Vec<&str> = kinds.iter().map(Kind::word).collect();
    assert_eq!(words, ["bug", "docs", "polish", "aaa", "zzz"]);
}

#[test]
fn an_empty_or_two_word_kind_is_refused() {
    for bad in ["", "two words", "Weird", "a_b", "-a", "a-", "a--b"] {
        assert!(kind(bad).is_err(), "{bad:?}");
    }
}
