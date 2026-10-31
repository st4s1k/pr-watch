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

/// `(line, words)` of each sentence in the text, in order; a stand-in word is shown as the text it stands for.
pub fn sentences(text: &str) -> Vec<(usize, Vec<String>)> {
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
    found
}
