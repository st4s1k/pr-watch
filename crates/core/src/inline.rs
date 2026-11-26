use serde_json::{json, Value};

const CODE: char = '\u{E000}';

pub struct Inline;

impl Inline {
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
                    Self::plain(&rest[..=open], &mut codes, &mut pieces);
                    rest = &rest[open + 1..];
                }
            }
        }
        Self::plain(rest, &mut codes, &mut pieces);
        pieces
    }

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

pub fn inline(words: &str) -> Vec<Value> {
    Inline::pieces(words)
}

#[cfg(test)]
#[path = "tests/inline.rs"]
mod tests;
