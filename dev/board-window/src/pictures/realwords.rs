use super::neutral::{Neutral, Pair, KEPT};
use super::word::Word;
use crate::Error;
use std::collections::BTreeSet;
use std::path::Path;

pub const CAPTION: &str = r"(?<![A-Za-z])Mockup\s*[·•∙]";
pub const BUILT: &str = "the built half";
pub const MOCKUP: &str = "the mockup half";
pub const WHOLE: &str = "the picture";
const UNREAD: &str =
    r#"its name line "Mockup · …" did not read, so its other words may not have either"#;
pub const ROUNDS: usize = 3;

pub type Swift<'a> = &'a dyn Fn(&str, &[String], &str) -> Result<String, Error>;

pub type Shown = (String, String);

pub struct RealWords;

impl RealWords {
    pub fn pattern(pairs: &[Pair]) -> String {
        let kept = KEPT
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join("|");
        let mut found = vec![format!(
            r"(?<![\w-])(?!(?:{kept})-)[A-Z][A-Z0-9]{{1,9}}-\d+(?!\w)"
        )];
        let mut reals: Vec<String> = pairs
            .iter()
            .filter(|(real, made)| real.to_lowercase() != made.to_lowercase())
            .map(|(real, _)| real.to_lowercase())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        reals.sort_by(|a, b| {
            b.chars()
                .count()
                .cmp(&a.chars().count())
                .then_with(|| a.cmp(b))
        });
        if !reals.is_empty() {
            found.push(Neutral::named(&reals));
        }
        found.push(CAPTION.to_string());
        found.join("|")
    }

    fn read(
        swift: Swift,
        png: &Path,
        pairs: &[Pair],
        edge: Option<f64>,
    ) -> Result<(Vec<Word>, Option<f64>), Error> {
        let out = swift(
            "readwords",
            &[png.to_string_lossy().to_string()],
            &Self::pattern(pairs),
        )?;
        let mut found: Vec<Word> = Vec::new();
        for line in out.split(['\r', '\n']).filter(|l| !l.trim().is_empty()) {
            found.push(
                serde_json::from_str(line).map_err(|e| Error::Unread(format!("readwords: {e}")))?,
            );
        }
        let mut captions: Vec<&Word> = found.iter().filter(|w| w.is_caption()).collect();
        captions.sort_by(|a, b| a.by_place(b));
        if edge.is_some() && captions.is_empty() {
            return Err(Error::Unread(UNREAD.to_string()));
        }
        let at = edge.or(captions.first().map(|w| w.x));
        let mut words: Vec<Word> = found.iter().filter(|w| !w.is_caption()).cloned().collect();
        words.sort_by(super::word::Word::by_place);
        Ok((words, at))
    }

    pub fn check(
        swift: Swift,
        png: &Path,
        pairs: &[Pair],
        edge: Option<f64>,
        blur: bool,
    ) -> Result<Vec<Shown>, Error> {
        let (mut words, mut at) = Self::read(swift, png, pairs, edge)?;
        for _ in 0..(if blur && at.is_some() { ROUNDS } else { 0 }) {
            let here = at.unwrap_or(0.0);
            let built: Vec<String> = words
                .iter()
                .filter(|w| w.half(at) == BUILT)
                .map(|w| w.box_of(here))
                .collect();
            if built.is_empty() {
                break;
            }
            swift(
                "blurboxes",
                &[vec![png.to_string_lossy().to_string()], built].concat(),
                "",
            )?;
            (words, at) = Self::read(swift, png, pairs, at)?;
        }
        let mut shown: Vec<Shown> = Vec::new();
        for w in &words {
            let entry = (w.word.clone(), w.half(at).to_string());
            if !shown
                .iter()
                .any(|(s, h)| s.to_lowercase() == entry.0.to_lowercase() && *h == entry.1)
            {
                shown.push(entry);
            }
        }
        Ok(shown)
    }

    pub fn said(shown: &[Shown], picture: &str) -> String {
        let lines: Vec<String> = shown
            .iter()
            .map(|(word, half)| format!("  {word}, in {half}"))
            .collect();
        format!(
            "{picture} still shows real words, and PR Watch's tracked files keep none:\n{}",
            lines.join("\n")
        )
    }
}
