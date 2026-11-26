// An item built in parts: how many parts, which one is built and which is next, from the item's own text, and the title the
// In flight card shows for it (the read in Rust, part 7). A part's build writes "Part N built <date>: <what>" and "Next, part
// N: <what it does>" in the item's file; a part's commit says "<title before its colon>, part N: <what>". A part too big for
// one build is cut into more parts. Rust only.
use super::items::{dots_off, is_id};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Where a part stands in the item's build: built, in hand now, or still to come
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartMark {
    Done,
    Hand,
    ToCome,
}

/// One line of the Parts list: its number, its mark, when it was built ("MM-DD" from text, "MM-DD HH:MM" from git), its commit and its words
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PartLine {
    pub n: u32,
    pub mark: PartMark,
    pub when: String,
    pub commit: String,
    pub words: String,
}

const NUMBERS: [&str; 12] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve",
];

static TOTAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:^|[^"“])\bBuilt in (\w+) parts\b"#).expect("a fixed pattern")
});
static BUILT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bPart (\d+) built\b").expect("a fixed pattern"));
static BUILT_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bPart (\d+) built(?: (\d{4})-(\d{2}-\d{2}))?[^:.]*: (.+)")
        .expect("a fixed pattern")
});
static PART_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*Part (\d+): (.+)").expect("a fixed pattern"));
static NEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bNext, part (\d+): (.+)").expect("a fixed pattern"));
static SAID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?), part (\d+): (.+)$").expect("a fixed pattern"));

/// The part that builds next: its number and what it does ("" when the item's text does not say)
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub n: u32,
    pub words: String,
}

/// How many parts the item has (none: it does not say), how many are built whole, and the next: the part in hand
#[derive(Clone, Debug, PartialEq)]
pub struct Parts {
    pub total: Option<u32>,
    pub built: u32,
    pub next: Option<Part>,
}

impl Parts {
    /// The parts still to build: the total less the built, none with no total
    pub fn left(&self) -> u32 {
        self.total.unwrap_or(0).saturating_sub(self.built)
    }

    /// More parts to build, by the item's text
    pub fn more(text: &str) -> bool {
        parts_left(text) > 0
    }

    /// A build that shipped with no part text was not the last part: two or more parts are left by the item's text. With one left
    /// it was the last part (the prompt tells the last part to write no file), and the item is done
    pub fn not_last(text: &str) -> bool {
        Self::not_last_after(text, 0)
    }

    pub fn not_last_after(text: &str, ahead: u32) -> bool {
        parts_left(text) > 1 + ahead
    }

    /// More parts to build after a build: by the part file it wrote when it wrote one, else by the item's queue text
    pub fn left_by(part: &str, text: &str) -> bool {
        if part.is_empty() {
            Self::not_last(text)
        } else {
            Self::more(part)
        }
    }

    pub fn hand(text: &str) -> u32 {
        parts_of(text).map_or(1, |p| p.built + 1)
    }

    /// An item with a part built and more to build: the one a lane keeps building
    pub fn half_built(text: &str) -> bool {
        parts_of(text).is_some_and(|p| p.built > 0 && p.left() > 0)
    }
}

/// The parts still to build by an item's text: the one count the ship, the landing, the VIP mark and the card all use
pub fn parts_left(md: &str) -> u32 {
    parts_of(md).map_or(0, |p| p.left())
}

/// The title before its colon: "One look across the app" for "One look across the app: each section one surface, ..."
pub fn head_of(title: &str) -> String {
    let t = dots_off(title);
    t.split(':').next().unwrap_or("").trim().to_string()
}

/// The most characters a need keeps in a short line, "Guard tests hold the code's shape" for a whole title
const SHORT_HEAD: usize = 40;

/// A title's head for a short line: what stands before its first ':' or its first full stop, cut to about 40 characters at a
/// word with a '…'
pub fn short_head(title: &str) -> String {
    let one = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let stop = one.char_indices().find(|(i, c)| {
        *c == ':' || (*c == '.' && one[i + 1..].chars().next().is_none_or(char::is_whitespace))
    });
    let head = one[..stop.map_or(one.len(), |(i, _)| i)].trim();
    let Some((cut, _)) = head.char_indices().nth(SHORT_HEAD) else {
        return head.to_string();
    };
    let at = head[..cut]
        .rfind(' ')
        .filter(|at| *at >= SHORT_HEAD / 2)
        .unwrap_or(cut);
    format!("{}…", head[..at].trim_end())
}

/// A part's words on one line, up to its first bracket, semicolon or full stop
pub(super) fn words_of(s: &str) -> String {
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
    let said = TOTAL.captures_iter(text).find_map(|c| {
        let said = c[1].to_lowercase();
        said.parse().ok().or_else(|| {
            NUMBERS
                .iter()
                .position(|n| *n == said)
                .map(|i| i as u32 + 1)
        })
    })?;
    Some(said)
}

/// An item's parts, from its own text; none when the text says it has none
pub fn parts_of(md: &str) -> Option<Parts> {
    let own = md.split_whitespace().collect::<Vec<_>>().join(" ");
    let built = BUILT
        .captures_iter(&own)
        .filter_map(|c| c[1].parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    let total = total_of(&own);
    if total.is_none() && !BUILT.is_match(&own) {
        return None;
    }
    let hand = built + 1; // the part in hand: the one after the highest built
                          // the item's own "Next, part N:" counts only from the part in hand on (a later part's build may leave it as it was)
    let said = NEXT
        .captures(&own)
        .and_then(|c| {
            Some(Part {
                n: c[1].parse().ok()?,
                words: words_of(&c[2]),
            })
        })
        .filter(|p| p.n > built);
    let next = said.or_else(|| {
        BUILT.is_match(&own).then(|| Part {
            n: hand,
            words: String::new(),
        })
    });
    Some(Parts { total, built, next })
}

/// A need's item id and its part: "x#5" is ("x", Some(5)), "x" is ("x", None)
pub fn need_of(need: &str) -> (&str, Option<u32>) {
    need.split_once('#')
        .map_or((need, None), |(id, n)| (id, n.parse().ok()))
}

/// A need is an item id, or an item id, "#" and a part number from 1 (no leading zero)
pub fn is_need(t: &str) -> bool {
    t.split_once('#').map_or_else(
        || is_id(t),
        |(id, n)| {
            is_id(id)
                && !n.starts_with('0')
                && n.bytes().all(|c| c.is_ascii_digit())
                && n.parse::<u32>().is_ok()
        },
    )
}

/// The needs not met yet (as written): a need is met when its item is `done`, a part need also when the item's text (`text_of`:
/// queued, later or parked items) says that part is built. A part need beside a need of the whole item is left out: the whole
/// one waits
pub fn unmet(
    needs: &[String],
    done: impl Fn(&str) -> bool,
    mut text_of: impl FnMut(&str) -> Option<String>,
) -> Vec<String> {
    let waits = |need: &&String| {
        let (id, part) = need_of(need);
        match part {
            _ if done(id) => false,
            None => true,
            Some(_) if needs.iter().any(|n| n == id) => false,
            Some(n) => text_of(id)
                .and_then(|md| parts_of(&md))
                .is_none_or(|p| p.built < n),
        }
    };
    needs.iter().filter(waits).cloned().collect()
}

/// How many parts an item has: its part files when 2 or more, else the "Built in <n> parts" of its text
pub fn total_of_item(content_len: usize, md: &str) -> Option<u32> {
    if content_len >= 2 {
        Some(content_len as u32)
    } else {
        parts_of(md).and_then(|p| p.total)
    }
}

/// "One look across the app, part 2 of 5: the main page's rows"; without a total "…, part 2: …"
pub fn part_title(head: &str, n: u32, total: Option<u32>, words: &str) -> String {
    let of = total.map_or(String::new(), |t| format!(" of {t}"));
    let words = if words.is_empty() {
        String::new()
    } else {
        format!(": {words}")
    };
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
        return next.map_or_else(
            || item.to_string(),
            |(next, total)| part_title(&head_of(item), next.n, total, &next.words),
        );
    };
    let Some((head, n, words)) = part_said(subject) else {
        return item.to_string();
    };
    let total = parts
        .and_then(|p| p.total)
        .filter(|_| head_of(item) == head); // else `item` is the commit's own title: no total
    part_title(&head, n, total, &words)
}

/// The list after the TOTAL match, "(1) … ; (2) …" or "1 … ; 2 …": each part's title in order (1, 2, 3…), stopping where the
/// numbers stop
fn titles_of(own: &str) -> Vec<String> {
    let Some(m) = TOTAL.find(own) else {
        return vec![];
    };
    let after = &own[m.end()..];
    let mut spans: Vec<(usize, usize)> = vec![];
    loop {
        let k = spans.len() + 1;
        let from = spans.last().map_or(0, |s| s.1);
        let lead = if k == 1 { "[;:]" } else { ";" };
        let Ok(re) = Regex::new(&format!(r"\({k}\)|{lead}\s*{k}\s+")) else {
            break;
        };
        let Some(f) = re.find(&after[from..]) else {
            break;
        };
        spans.push((from + f.start(), from + f.end()));
    }
    let trim = |s: &str| {
        s.trim_matches(|c: char| c.is_whitespace() || c == ';' || c == '.')
            .to_string()
    };
    spans
        .iter()
        .enumerate()
        .map(|(i, &(_, from))| match spans.get(i + 1) {
            Some(&(to, _)) => trim(&after[from..to]),
            None => {
                let rest = &after[from..];
                trim(&rest[..rest.find(". ").unwrap_or(rest.len())])
            }
        })
        .collect()
}

/// The titles from "Part N: <title>" lines, by part number
fn part_lines_of(md: &str) -> HashMap<u32, String> {
    PART_LINE
        .captures_iter(md)
        .filter_map(|c| Some((c[1].parse().ok()?, words_of(&c[2]))))
        .collect()
}

/// The "Part N built <date>: <what>" lines by part number: the date ("MM-DD", "" when none) and the words
fn built_lines_of(md: &str) -> HashMap<u32, (String, String)> {
    let mut lines = HashMap::new();
    let notes = BUILT
        .find_iter(md)
        .filter_map(|at| BUILT_WORDS.captures(&md[at.start()..]));
    for c in notes {
        if let Ok(n) = c[1].parse::<u32>() {
            let when = c.get(3).map_or(String::new(), |m| m.as_str().to_string());
            lines.insert(n, (when, words_of(&c[4])));
        }
    }
    lines
}

/// What part `n` did, from the item's "Part N built" line; none when it has no such line or no words
pub fn built_words(md: &str, n: u32) -> Option<String> {
    built_lines_of(md)
        .remove(&n)
        .map(|(_, words)| words)
        .filter(|w| !w.is_empty())
}

/// An item's parts as lines for the Parts list; none when the text says it has no parts
pub fn lines_of(md: &str) -> Vec<PartLine> {
    let Some(parts) = parts_of(md) else {
        return vec![];
    };
    let own = md.split_whitespace().collect::<Vec<_>>().join(" ");
    let titles = titles_of(&own);
    let lone = part_lines_of(md);
    let mut built_lines = built_lines_of(md);
    let count = parts
        .total
        .unwrap_or(0)
        .max(parts.built + 1)
        .max(titles.len() as u32);
    (1..=count)
        .map(|n| {
            let title = titles
                .get((n - 1) as usize)
                .cloned()
                .or_else(|| lone.get(&n).cloned())
                .unwrap_or_default();
            if n <= parts.built {
                let (when, said) = built_lines.remove(&n).unwrap_or_default();
                let words = if said.is_empty() { title } else { said };
                PartLine {
                    n,
                    mark: PartMark::Done,
                    when,
                    commit: String::new(),
                    words,
                }
            } else if n == parts.built + 1 {
                PartLine {
                    n,
                    mark: PartMark::Hand,
                    when: String::new(),
                    commit: String::new(),
                    words: title,
                }
            } else {
                PartLine {
                    n,
                    mark: PartMark::ToCome,
                    when: String::new(),
                    commit: String::new(),
                    words: title,
                }
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "tests/parts.rs"]
mod tests;
