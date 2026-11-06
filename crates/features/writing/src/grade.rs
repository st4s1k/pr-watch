//! The Flesch-Kincaid reading grade: the school years a reader needs.

fn ends_with_any(word: &str, tails: &[&str]) -> bool {
    tails.iter().any(|tail| word.ends_with(tail))
}

fn is_vowel(c: char) -> bool {
    "aeiouy".contains(c)
}

/// A word's syllables, counted the usual way: groups of vowels, less a silent e at the end. A name in backticks or a
/// quote counts as one.
pub fn syllables(word: &str) -> usize {
    if word.starts_with(['`', '"', '“']) {
        return 1;
    }
    let word: String = word
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_lowercase)
        .collect();
    let mut count = 0;
    let mut in_group = false;
    for c in word.chars() {
        if is_vowel(c) && !in_group {
            count += 1;
        }
        in_group = is_vowel(c);
    }
    let base = if word.ends_with("es")
        && !ends_with_any(&word, &["ses", "xes", "zes", "ches", "shes", "ces", "ges"])
    {
        &word[..word.len() - 1]
    } else {
        &word[..]
    };
    let consonant_before = |tail: &str| {
        base.strip_suffix(tail)
            .and_then(|head| head.chars().last())
            .is_some_and(|c| !is_vowel(c))
    };
    // an "ed" or a final "e" that is not said
    let silent_ed =
        base.ends_with("ed") && !(ends_with_any(base, &["ted", "ded"]) || consonant_before("led"));
    let silent_e = base.ends_with('e') && !base.ends_with("ee") && !consonant_before("le");
    if (silent_ed || silent_e) && count > 1 {
        count -= 1;
    }
    count.max(1)
}

/// The grade of these sentences (each a list of words), or None when there are no words.
pub fn grade(found: &[(usize, Vec<String>)]) -> Option<f64> {
    let words = found.iter().map(|(_, words)| words.len()).sum::<usize>();
    if words == 0 {
        return None;
    }
    let syllables: usize = found
        .iter()
        .flat_map(|(_, words)| words)
        .map(|word| syllables(word))
        .sum();
    Some(0.39 * words as f64 / found.len() as f64 + 11.8 * syllables as f64 / words as f64 - 15.59)
}
