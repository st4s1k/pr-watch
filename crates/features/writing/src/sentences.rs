//! The sentences of a text and the words in them.
use crate::blocks::blocks;
use crate::plain::plain;

/// Closing marks that may follow the full stop of a sentence.
const CLOSERS: &str = "\"'”’)]*_";

/// Where each sentence of the block ends: a run of `.`, `!` or `?`, the closing marks after it, then a space or the end.
fn ends(chars: &[char]) -> Vec<usize> {
    let (mut found, mut at) = (Vec::new(), 0);
    while at < chars.len() {
        if !".!?".contains(chars[at]) {
            at += 1;
            continue;
        }
        let dots = chars[at..]
            .iter()
            .take_while(|c| ".!?".contains(**c))
            .count();
        let mut end = at + dots;
        end += chars[end..]
            .iter()
            .take_while(|c| CLOSERS.contains(**c))
            .count();
        if end == chars.len() || chars[end].is_whitespace() {
            found.push(end);
            at = end;
        } else {
            at += dots;
        }
    }
    found
}

/// A word is letters and digits; an apostrophe or a hyphen joins two parts, and `.`, `,` or `:` between two digits too
/// (v1.10.2, 10:30 and 1,000 are one word). `(start, end)` of the first word in `chars`, from `from`.
fn word_at(chars: &[char], from: usize) -> Option<(usize, usize)> {
    let start = (from..chars.len()).find(|at| chars[*at].is_alphanumeric())?;
    let mut end = start;
    loop {
        while end < chars.len() && chars[end].is_alphanumeric() {
            end += 1;
        }
        let joins = match chars.get(end) {
            Some('\'' | '’' | '-') => true,
            Some('.' | ',' | ':') => {
                chars[end - 1].is_numeric() && chars.get(end + 1).is_some_and(|c| c.is_numeric())
            }
            _ => false,
        };
        if joins && chars.get(end + 1).is_some_and(|c| c.is_alphanumeric()) {
            end += 1;
        } else {
            return Some((start, end));
        }
    }
}

/// The sentences of a text: `(line, words)` of each, in order.
pub struct Sentences(Vec<(usize, Vec<String>)>);

impl std::ops::Deref for Sentences {
    type Target = Vec<(usize, Vec<String>)>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Sentences {
    /// The sentences of the text; a stand-in word is shown as the text it stands for.
    pub fn of(text: &str) -> Self {
        let mut found = Vec::new();
        for (line, block) in blocks(text.trim_start_matches('\u{feff}')) {
            let (chars, shown) = plain(&block);
            let mut at = 0;
            let stops: Vec<usize> = ends(&chars).into_iter().chain([chars.len()]).collect();
            for stop in stops {
                let mut spans = Vec::new();
                let mut cursor = at;
                while let Some(span) = word_at(&chars[..stop], cursor) {
                    cursor = span.1;
                    spans.push(span);
                }
                if let Some((first, _)) = spans.first() {
                    let breaks = chars[..*first].iter().filter(|c| **c == '\n').count();
                    let words = spans
                        .iter()
                        .map(|(from, to)| {
                            shown
                                .of(&chars[*from..*to].iter().collect::<String>())
                                .to_string()
                        })
                        .collect();
                    found.push((line + breaks, words));
                }
                at = stop;
            }
        }
        Sentences(found)
    }

    // The Flesch-Kincaid reading grade below: the school years a reader needs.

    /// A word's syllables, counted the usual way: groups of vowels, less a silent e at the end. A name in backticks or
    /// a quote counts as one.
    fn syllables(word: &str) -> usize {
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
        let silent_ed = base.ends_with("ed")
            && !(ends_with_any(base, &["ted", "ded"]) || consonant_before("led"));
        let silent_e = base.ends_with('e') && !base.ends_with("ee") && !consonant_before("le");
        if (silent_ed || silent_e) && count > 1 {
            count -= 1;
        }
        count.max(1)
    }

    /// The grade of these sentences, or None when there are no words.
    pub fn grade(&self) -> Option<f64> {
        let words = self.0.iter().map(|(_, words)| words.len()).sum::<usize>();
        if words == 0 {
            return None;
        }
        let syllables: usize = self
            .0
            .iter()
            .flat_map(|(_, words)| words)
            .map(|word| Self::syllables(word))
            .sum();
        Some(
            0.39 * words as f64 / self.0.len() as f64 + 11.8 * syllables as f64 / words as f64
                - 15.59,
        )
    }
}

/// Whether `word` ends with any of `tails`.
fn ends_with_any(word: &str, tails: &[&str]) -> bool {
    tails.iter().any(|tail| word.ends_with(tail))
}

fn is_vowel(c: char) -> bool {
    "aeiouy".contains(c)
}
