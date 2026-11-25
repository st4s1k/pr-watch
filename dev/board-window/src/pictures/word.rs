// A word a picture shows (readwords.swift's line), and what realwords.rs asks of it: whether it is the mockup's name line, which
// half it is in and its box for blurboxes.swift.
use super::realwords::{BUILT, CAPTION, MOCKUP, WHOLE};
use fancy_regex::Regex;
use serde::Deserialize;

/// A word the picture shows, and its box in the picture's device px
#[derive(Deserialize, Clone, Debug)]
pub struct Word {
    pub word: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Word {
    /// Whether it is the mockup's name line ("Mockup ·"), where that half starts
    pub fn is_caption(&self) -> bool {
        Regex::new(&format!("^(?:{CAPTION})$"))
            .is_ok_and(|re| re.is_match(&self.word).unwrap_or(false))
    }

    /// The half a word is in, by its middle: the built one left of the edge; with no edge, the whole picture
    pub fn half(&self, edge: Option<f64>) -> &'static str {
        match edge {
            None => WHOLE,
            Some(edge) if self.x + self.w / 2.0 < edge => BUILT,
            Some(_) => MOCKUP,
        }
    }

    /// A number as JavaScript writes it: a whole one without a point
    fn number(n: f64) -> String {
        if n.fract() == 0.0 && n.abs() < 1e15 {
            format!("{}", n as i64)
        } else {
            n.to_string()
        }
    }

    /// The word's box for blurboxes.swift, cut at the edge: the mockup half stays as drawn
    pub fn box_of(&self, edge: f64) -> String {
        let w = self.w.min((edge - self.x).trunc()).max(1.0);
        format!(
            "{},{},{},{}",
            Self::number(self.x),
            Self::number(self.y),
            Self::number(w),
            Self::number(self.h)
        )
    }

    /// From the top, then from the left
    pub fn by_place(&self, other: &Word) -> std::cmp::Ordering {
        self.y
            .partial_cmp(&other.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                self.x
                    .partial_cmp(&other.x)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    }
}
