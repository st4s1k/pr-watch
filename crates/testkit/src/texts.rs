use proptest::prelude::*;
use proptest::sample::{select, Index};

const PIECES: &[&str] = &[
    "**",
    "*",
    "`",
    "```",
    "[",
    "](",
    ")",
    "|",
    "#",
    "- ",
    "1. ",
    "> ",
    "<",
    "</",
    "&amp;",
    "\"",
    "\\",
    "$(",
    "{",
    "}",
    "@",
    "://",
    "\t",
    "\r\n",
    "\n",
    "\0",
    "\u{1b}[31m",
    " ",
    "   ",
    "0",
    "42",
    "7",
    "\u{e9}",
    "\u{2014}",
    "\u{65e5}\u{672c}",
    "\u{1f469}\u{200d}\u{1f469}\u{200d}\u{1f467}",
    "\u{5e9}\u{5dc}\u{5d5}\u{5dd}",
    "e\u{301}",
    "\u{a0}",
    "\u{200b}",
    "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}",
    "",
];

#[derive(Clone, Default)]
#[must_use]
pub struct Texts {
    pieces: Vec<String>,
    samples: Vec<String>,
}

impl Texts {
    pub fn new() -> Texts {
        Texts::default()
    }

    pub fn pieces(mut self, more: &[&str]) -> Texts {
        self.pieces.extend(more.iter().map(|piece| (*piece).into()));
        self
    }

    pub fn samples(mut self, more: &[&str]) -> Texts {
        self.samples.extend(more.iter().map(|text| (*text).into()));
        self
    }

    pub fn strategy(&self) -> BoxedStrategy<String> {
        let mut pieces: Vec<String> = PIECES.iter().map(|piece| (*piece).into()).collect();
        pieces.extend(self.pieces.iter().cloned());
        let piece = select(pieces).boxed();
        let letters = "[a-zA-Z0-9 .,:/_-]{0,8}".boxed();
        let mut parts = vec![(4, piece), (1, letters)];
        if !self.samples.is_empty() {
            parts.push((3, Self::cut(self.samples.clone())));
            parts.push((1, select(self.samples.clone()).boxed()));
        }
        let part = proptest::strategy::Union::new_weighted(parts);
        proptest::collection::vec(part, 0..24)
            .prop_map(|parts| parts.concat())
            .boxed()
    }

    fn cut(samples: Vec<String>) -> BoxedStrategy<String> {
        (select(samples), any::<Index>(), any::<bool>())
            .prop_map(|(text, at, head)| {
                let letters: Vec<char> = text.chars().collect();
                let cut = at.index(letters.len() + 1);
                let kept = if head {
                    &letters[..cut]
                } else {
                    &letters[cut..]
                };
                kept.iter().collect()
            })
            .boxed()
    }
}
