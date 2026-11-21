//! Inline formatting pieces for plain text, `code` between backticks on one line, and **bold** spans.
use serde_json::{json, Value};

/// Stands for one `code` span while the bold is looked for, so bold may hold code as the page's two replaces did.
const CODE: char = '\u{E000}';

/// Turns a line of text into inline pieces (`text`, `code`, `b`).
pub struct Inline;

impl Inline {
    /// A text as pieces: `code` between backticks on one line, **bold** (which may hold code) between double stars,
    /// the rest plain. Code is cut out first and bold looked for over the whole text.
    pub fn pieces(words: &str) -> Vec<Value> {
        let (marked, codes) = Self::cut_code(words);
        let mut codes = codes.into_iter();
        let mut pieces = Vec::new();
        let mut rest = marked.as_str();
        while let Some(open) = rest.find("**") {
            let after = &rest[open + 2..];
            let close = after.find("**").filter(|close| *close > 0);
            let inner = close
                .map(|close| &after[..close])
                .filter(|inner| !inner.contains(['*', '\n']));
            match (inner, close) {
                (Some(inner), Some(close)) => {
                    Self::plain(&rest[..open], &mut codes, &mut pieces);
                    let mut held = Vec::new();
                    Self::plain(inner, &mut codes, &mut held);
                    pieces.push(json!({"kind": "b", "pieces": held}));
                    rest = &after[close + 2..];
                }
                _ => {
                    // one star on, as a pattern would: `***word***` keeps its bold
                    Self::plain(&rest[..=open], &mut codes, &mut pieces);
                    rest = &rest[open + 1..];
                }
            }
        }
        Self::plain(rest, &mut codes, &mut pieces);
        pieces
    }

    /// The words with each `code` span taken out for a mark, and the spans in order.
    fn cut_code(words: &str) -> (String, Vec<String>) {
        let (mut marked, mut codes) = (String::new(), Vec::new());
        let mut rest = words;
        while let Some(open) = rest.find('`') {
            let after = &rest[open + 1..];
            let close = after
                .find('`')
                .filter(|close| *close > 0 && !after[..*close].contains('\n'));
            match close {
                Some(close) => {
                    marked.push_str(&rest[..open]);
                    marked.push(CODE);
                    codes.push(after[..close].to_string());
                    rest = &after[close + 1..];
                }
                None => {
                    marked.push_str(&rest[..=open]);
                    rest = after;
                }
            }
        }
        marked.push_str(rest);
        (marked, codes)
    }

    /// Plain words as pieces, each mark given back as its code, the next of `codes`.
    fn plain(words: &str, codes: &mut impl Iterator<Item = String>, pieces: &mut Vec<Value>) {
        for (n, part) in words.split(CODE).enumerate() {
            if n > 0 {
                let code = codes.next().unwrap_or_default();
                pieces.push(json!({"kind": "code", "text": code}));
            }
            if !part.is_empty() {
                pieces.push(json!({"kind": "text", "text": part}));
            }
        }
    }
}

/// A text as pieces: `code` between backticks on one line, **bold** (which may hold code) between double stars, the
/// rest plain.
pub fn inline(words: &str) -> Vec<Value> {
    Inline::pieces(words)
}

#[cfg(test)]
#[path = "tests/inline.rs"]
mod tests;
