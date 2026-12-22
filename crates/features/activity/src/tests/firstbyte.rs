use super::*;

struct Word(String);

impl Needle for Word {
    fn needle(&self) -> &str {
        &self.0
    }
}

fn two_hundred_words() -> Vec<String> {
    let firsts = ["a", "ab", "b", "/", "~/", "é", "è", "orders"];
    (0..200)
        .map(|n| format!("{}{}", firsts[n % firsts.len()], n / firsts.len()))
        .collect()
}

#[test]
fn the_groups_give_what_trying_every_word_gives_in_the_same_order() {
    let words = two_hundred_words();
    let grouped = ByFirstByte::of(words.iter().cloned().map(Word).collect());
    let text = "ab1 é12 è2x ~/3 /24/ orders10 orders1 none a b19 ü";
    let mut met = 0;
    for (at, _) in text.char_indices() {
        let rest = &text[at..];
        let every: Vec<(&str, &str)> = words
            .iter()
            .filter_map(|word| Some((word.as_str(), rest.strip_prefix(word.as_str())?)))
            .collect();
        let found: Vec<(&str, &str)> = grouped
            .starting(rest)
            .map(|(word, tail)| (word.needle(), tail))
            .collect();
        assert_eq!(found, every, "at {rest:?}");
        met += found.len();
    }
    assert!(met > 0);
}

#[test]
fn whole_finds_only_the_same_word() {
    let grouped = ByFirstByte::of(vec![Word("orders-api".into()), Word("orders".into())]);
    assert_eq!(grouped.whole("orders").map(Needle::needle), Some("orders"));
    assert!(grouped.whole("order").is_none());
    assert!(grouped.whole("orders-ap").is_none());
    assert!(grouped.whole("").is_none());
}

#[test]
fn an_empty_word_matches_nowhere() {
    let grouped = ByFirstByte::of(vec![Word(String::new())]);
    assert_eq!(grouped.starting("a").count(), 0);
    assert_eq!(grouped.starting("").count(), 0);
}
