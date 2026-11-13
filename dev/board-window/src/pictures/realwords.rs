// The real words a picture still shows. It reads the picture's words (readwords.swift: the Mac's own text reading, headless) and
// finds a team's ticket key (XYZ-4672; the gallery's API- and ABC- keys aside) and each real word neutral.rs swaps: the word
// lists', PR Watch's config's, and the logins and names in its authors.json. PR Watch's tracked files keep no real names, and a
// picture's words count: found 2026-10-13, redrawn tests/looks/ pictures kept a teammate's login in a mockup half, and real data
// in 11 built halves. prw-dev run side-by-side refuses a picture that shows one, or blurs the built half's (--blur-built);
// ship-docs checks a build's tests/looks/ pictures (cmds/shipdocs/checks.rs). Pure: the Swift tools are run
// by the caller's Swift (swifttool.rs). It was pictures/realwords.ts.
use super::neutral::{named, Pair, KEPT};
use crate::Error;
use fancy_regex::Regex;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

const CAPTION: &str = r"(?<![A-Za-z])Mockup\s*[·•∙]"; // side-by-side's name line over the mockup, where that half starts
pub const BUILT: &str = "the built half";
pub const MOCKUP: &str = "the mockup half";
pub const WHOLE: &str = "the picture";
const UNREAD: &str = r#"its name line "Mockup · …" did not read, so its other words may not have either"#;
pub const ROUNDS: usize = 3; // a blur can make the word beside it read as another (API-12 as APT-12)

/// A Swift tool run (swifttool.rs): its output; the last is what goes to its input; an error when it could not
pub type Swift<'a> = &'a dyn Fn(&str, &[String], &str) -> Result<String, Error>;

/// A word the picture shows, and its box in the picture's device px
#[derive(Deserialize, Clone, Debug)]
pub struct Word {
    pub word: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// A real word and the half it is in
pub type Shown = (String, String);

/// One regular expression for the real words and the mockup's name line, read alike by Rust and Swift (ICU)
pub fn pattern(pairs: &[Pair]) -> String {
    let kept = KEPT.iter().copied().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join("|");
    let mut found = vec![format!(r"(?<![\w-])(?!(?:{kept})-)[A-Z][A-Z0-9]{{1,9}}-\d+(?!\w)")]; // a key neutral::swap swaps
    let mut reals: Vec<String> = pairs
        .iter()
        .filter(|(real, made)| real.to_lowercase() != made.to_lowercase())
        .map(|(real, _)| real.to_lowercase())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    reals.sort_by(|a, b| b.chars().count().cmp(&a.chars().count()).then_with(|| a.cmp(b)));
    if !reals.is_empty() {
        found.push(named(&reals)); // a word neutral::swap swaps: whole, or one part of a CamelCase name
    }
    found.push(CAPTION.to_string());
    found.join("|")
}

fn is_caption(word: &Word) -> bool {
    Regex::new(&format!("^(?:{CAPTION})$")).is_ok_and(|re| re.is_match(&word.word).unwrap_or(false))
}

/// The half a word is in, by its middle: the built one left of the edge; with no edge, the whole picture
pub fn half(word: &Word, edge: Option<f64>) -> &'static str {
    match edge {
        None => WHOLE,
        Some(edge) if word.x + word.w / 2.0 < edge => BUILT,
        Some(_) => MOCKUP,
    }
}

/// A number as JavaScript writes it: a whole one without a point
fn number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 { format!("{}", n as i64) } else { n.to_string() }
}

/// The word's box for blurboxes.swift, cut at the edge: the mockup half stays as drawn
pub fn box_of(word: &Word, edge: f64) -> String {
    let w = word.w.min((edge - word.x).trunc()).max(1.0);
    format!("{},{},{},{}", number(word.x), number(word.y), number(w), number(word.h))
}

fn by_place(a: &Word, b: &Word) -> std::cmp::Ordering {
    a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal).then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
}

/// The real words the picture shows, from the top, and the edge: the one given, which needs the mockup's name line to read (else
/// an error), or that line's left, the top one; None when the picture has none
fn read(swift: Swift, png: &Path, pairs: &[Pair], edge: Option<f64>) -> Result<(Vec<Word>, Option<f64>), Error> {
    let out = swift("readwords", &[png.to_string_lossy().to_string()], &pattern(pairs))?;
    let mut found: Vec<Word> = Vec::new();
    for line in out.split(['\r', '\n']).filter(|l| !l.trim().is_empty()) {
        found.push(serde_json::from_str(line).map_err(|e| Error::Unread(format!("readwords: {e}")))?);
    }
    let mut captions: Vec<&Word> = found.iter().filter(|w| is_caption(w)).collect();
    captions.sort_by(|a, b| by_place(a, b));
    if edge.is_some() && captions.is_empty() {
        return Err(Error::Unread(UNREAD.to_string()));
    }
    let at = edge.or(captions.first().map(|w| w.x));
    let mut words: Vec<Word> = found.iter().filter(|w| !is_caption(w)).cloned().collect();
    words.sort_by(by_place);
    Ok((words, at))
}

/// The real words the picture shows: (word, half), each once, from the top. `edge`: where the mockup half starts, in device px,
/// for a picture side-by-side has just drawn: its name line ("Mockup · …") must read, else the reading failed (an error). With no
/// edge, the name line's left; a picture with none is one part (a shot from before the build) and is read whole. `blur`: the
/// built half's words are blurred, and the picture read again, until none is left, at most ROUNDS times
pub fn check(swift: Swift, png: &Path, pairs: &[Pair], edge: Option<f64>, blur: bool) -> Result<Vec<Shown>, Error> {
    let (mut words, mut at) = read(swift, png, pairs, edge)?;
    for _ in 0..(if blur && at.is_some() { ROUNDS } else { 0 }) {
        let here = at.unwrap_or(0.0);
        let built: Vec<String> = words.iter().filter(|w| half(w, at) == BUILT).map(|w| box_of(w, here)).collect();
        if built.is_empty() {
            break;
        }
        swift("blurboxes", &[vec![png.to_string_lossy().to_string()], built].concat(), "")?;
        (words, at) = read(swift, png, pairs, at)?;
    }
    let mut shown: Vec<Shown> = Vec::new();
    for w in &words {
        // a word read in two tiles is named once
        let entry = (w.word.clone(), half(w, at).to_string());
        if !shown.iter().any(|(s, h)| s.to_lowercase() == entry.0.to_lowercase() && *h == entry.1) {
            shown.push(entry);
        }
    }
    Ok(shown)
}

/// What a refusal says: the picture, then each real word and its half
pub fn said(shown: &[Shown], picture: &str) -> String {
    let lines: Vec<String> = shown.iter().map(|(word, half)| format!("  {word}, in {half}")).collect();
    format!("{picture} still shows real words, and PR Watch's tracked files keep none:\n{}", lines.join("\n"))
}
