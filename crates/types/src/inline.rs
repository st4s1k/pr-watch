use serde_json::{json, Value};

const CODE: char = '\u{E000}';

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlinePiece {
    Text(String),
    Code(String),
    Bold(Vec<InlinePiece>),
}

impl InlinePiece {
    fn into_json(self) -> Value {
        match self {
            InlinePiece::Text(text) => json!({"kind": "text", "text": text}),
            InlinePiece::Code(text) => json!({"kind": "code", "text": text}),
            InlinePiece::Bold(pieces) => {
                let held: Vec<Value> = pieces.into_iter().map(Self::into_json).collect();
                json!({"kind": "b", "pieces": held})
            }
        }
    }
}

pub struct Inline;

impl Inline {
    pub fn parse(words: &str) -> Vec<InlinePiece> {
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
            if let (Some(inner), Some(close)) = (inner, close) {
                Self::plain(&rest[..open], &mut codes, &mut pieces);
                let mut held = Vec::new();
                Self::plain(inner, &mut codes, &mut held);
                pieces.push(InlinePiece::Bold(held));
                rest = &after[close + 2..];
            } else {
                Self::plain(&rest[..=open], &mut codes, &mut pieces);
                rest = &rest[open + 1..];
            }
        }
        Self::plain(rest, &mut codes, &mut pieces);
        pieces
    }

    pub fn pieces(words: &str) -> Vec<Value> {
        Self::parse(words)
            .into_iter()
            .map(InlinePiece::into_json)
            .collect()
    }

    fn cut_code(words: &str) -> (String, Vec<String>) {
        let (mut marked, mut codes) = (String::new(), Vec::new());
        let mut rest = words;
        while let Some(open) = rest.find('`') {
            let after = &rest[open + 1..];
            let close = after
                .find('`')
                .filter(|close| *close > 0 && !after[..*close].contains('\n'));
            if let Some(close) = close {
                marked.push_str(&rest[..open]);
                marked.push(CODE);
                codes.push(after[..close].to_string());
                rest = &after[close + 1..];
            } else {
                marked.push_str(&rest[..=open]);
                rest = after;
            }
        }
        marked.push_str(rest);
        (marked, codes)
    }

    fn plain(words: &str, codes: &mut impl Iterator<Item = String>, pieces: &mut Vec<InlinePiece>) {
        for (n, part) in words.split(CODE).enumerate() {
            if n > 0 {
                let code = codes.next().unwrap_or_default();
                pieces.push(InlinePiece::Code(code));
            }
            if !part.is_empty() {
                pieces.push(InlinePiece::Text(part.to_string()));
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
