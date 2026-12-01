use super::realwords::{BUILT, CAPTION, MOCKUP, WHOLE};
use crate::whole::Whole;
use fancy_regex::Regex;
use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
pub struct Word {
    pub word: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Word {
    pub fn is_caption(&self) -> bool {
        Regex::new(&format!("^(?:{CAPTION})$"))
            .is_ok_and(|re| re.is_match(&self.word).unwrap_or(false))
    }

    pub fn half(&self, edge: Option<f64>) -> &'static str {
        match edge {
            None => WHOLE,
            Some(edge) if self.x + self.w / 2.0 < edge => BUILT,
            Some(_) => MOCKUP,
        }
    }

    fn number(n: f64) -> String {
        if n.fract() == 0.0 && n.abs() < 1e15 {
            format!("{}", Whole::of(n))
        } else {
            n.to_string()
        }
    }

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
