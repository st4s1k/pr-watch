// An item built in parts: how many parts, which one is built and which is next, from the item's own text, and the title the
// In flight card shows for it (the read in Rust, part 7). A part's build writes "Part N built <date>: <what>" and "Next, part
// N: <what it does>" in the item's file; a part's commit says "<title before its colon>, part N: <what>". Twin of
// devboard/hooks/reader/parts.ts, which /progress still uses until parts 14 and 15.
use super::items::dots_off;
use regex::Regex;
use std::sync::LazyLock;

const NUMBERS: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];

static TOTAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bBuilt in (\w+) parts\b").expect("a fixed pattern"));
static BUILT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bPart (\d+) built\b").expect("a fixed pattern"));
static NEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bNext, part (\d+): (.+)").expect("a fixed pattern"));
static SAID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+?), part (\d+): (.+)$").expect("a fixed pattern"));

/// The part that builds next: its number and what it does ("" when the item's text does not say)
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub n: u32,
    pub words: String,
}

/// How many parts the item has (none: it does not say), how many are built, and the next
#[derive(Clone, Debug, PartialEq)]
pub struct Parts {
    pub total: Option<u32>,
    pub built: u32,
    pub next: Option<Part>,
}

/// The title before its colon: "One look across the app" for "One look across the app: each section one surface, ..."
pub fn head_of(title: &str) -> String {
    let t = dots_off(title);
    t.split(':').next().unwrap_or("").trim().to_string()
}

/// A part's words on one line, up to its first bracket, semicolon or full stop
fn words_of(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let stop = s.char_indices().find(|(i, c)| match c {
        ';' => true,
        ' ' => s[i + 1..].starts_with('('),
        '.' => s[i + 1..].is_empty() || s[i + 1..].starts_with(' '),
        _ => false,
    });
    s[..stop.map_or(s.len(), |(i, _)| i)].trim().to_string()
}

/// "Built in five parts" (or "5 parts"): how many; none when the text does not say
fn total_of(text: &str) -> Option<u32> {
    let said = TOTAL.captures(text)?[1].to_lowercase();
    said.parse().ok().or_else(|| NUMBERS.iter().position(|n| *n == said).map(|i| i as u32 + 1))
}

/// An item's parts, from its own text; none when the text says it has none
pub fn parts_of(md: &str) -> Option<Parts> {
    let own = md.split_whitespace().collect::<Vec<_>>().join(" ");
    let built = BUILT.captures_iter(&own).filter_map(|c| c[1].parse().ok()).max().unwrap_or(0);
    let total = total_of(&own);
    if total.is_none() && built == 0 {
        return None;
    }
    // the item's own "Next, part N:" counts only past the parts built (a later part's build may leave it as it was)
    let said = NEXT.captures(&own).and_then(|c| Some(Part { n: c[1].parse().ok()?, words: words_of(&c[2]) })).filter(|p| p.n > built);
    let next = said.or_else(|| (built > 0).then(|| Part { n: built + 1, words: String::new() }));
    Some(Parts { total, built, next })
}

/// "One look across the app, part 2 of 5: the main page's rows"; without a total "…, part 2: …"
pub fn part_title(head: &str, n: u32, total: Option<u32>, words: &str) -> String {
    let of = total.map_or(String::new(), |t| format!(" of {t}"));
    let words = if words.is_empty() { String::new() } else { format!(": {words}") };
    format!("{head}, part {n}{of}{words}")
}

/// A part's commit title, "<head>, part N: <what it does>": its head, number and words; none for any other title
pub fn part_said(subject: &str) -> Option<(String, u32, String)> {
    let text = dots_off(subject);
    let c = SAID.captures(&text)?;
    Some((c[1].to_string(), c[2].parse().ok()?, c[3].to_string()))
}

/// The In flight card's words for an item: a part built says its own number and words, from its commit's title (`said`, the
/// subject), and the total from the item's file (`md`); a part being built, from the item's file. An item with no parts keeps
/// its own title
pub fn in_flight(item: &str, md: &str, said: Option<&str>) -> String {
    let parts = parts_of(md);
    let Some(subject) = said else {
        let next = parts.and_then(|p| Some((p.next?, p.total)));
        return next.map_or_else(|| item.to_string(), |(next, total)| part_title(&head_of(item), next.n, total, &next.words));
    };
    let Some((head, n, words)) = part_said(subject) else { return item.to_string() };
    let total = parts.and_then(|p| p.total).filter(|_| head_of(item) == head); // else `item` is the commit's own title: no total
    part_title(&head, n, total, &words)
}
