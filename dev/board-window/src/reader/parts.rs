// An item built in parts: how many parts, which one is built and which is next, from the item's own text, and the title the
// In flight card shows for it (the read in Rust, part 7). A part's build writes "Part N built <date>: <what>" and "Next, part
// N: <what it does>" in the item's file; a part's commit says "<title before its colon>, part N: <what>". A part built in
// slices writes "Part N, first slice built <date>" for each: that part is in hand, at its next slice. Rust only.
use super::items::{dots_off, is_id};
use regex::Regex;
use std::sync::LazyLock;

const NUMBERS: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];

static TOTAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bBuilt in (\w+) parts\b").expect("a fixed pattern"));
/// The slices of a part, as a build names them: "Part 4, first slice built"
const ORDINALS: [&str; 12] = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth"];

static BUILT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bPart (\d+)(?:, (\w+) slice)? built\b").expect("a fixed pattern"));
static NEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bNext, part (\d+): (.+)").expect("a fixed pattern"));
static SAID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+?), part (\d+): (.+)$").expect("a fixed pattern"));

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
    /// The slice of the next part that builds now, its slices built plus one; none while no slice of it is built
    pub slice: Option<u32>,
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
    let stop = one.char_indices().find(|(i, c)| *c == ':' || (*c == '.' && one[i + 1..].chars().next().is_none_or(char::is_whitespace)));
    let head = one[..stop.map_or(one.len(), |(i, _)| i)].trim();
    let Some((cut, _)) = head.char_indices().nth(SHORT_HEAD) else { return head.to_string() };
    let at = head[..cut].rfind(' ').filter(|at| *at >= SHORT_HEAD / 2).unwrap_or(cut);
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
    let said = TOTAL.captures(text)?[1].to_lowercase();
    said.parse().ok().or_else(|| NUMBERS.iter().position(|n| *n == said).map(|i| i as u32 + 1))
}

/// An item's parts, from its own text; none when the text says it has none
pub fn parts_of(md: &str) -> Option<Parts> {
    let own = md.split_whitespace().collect::<Vec<_>>().join(" ");
    // each built line: its part and, for a slice line, which slice of it
    let line = |c: regex::Captures| {
        let slice = match c.get(2) {
            Some(word) => Some(ORDINALS.iter().position(|o| *o == word.as_str())? as u32 + 1),
            None => None,
        };
        Some((c[1].parse::<u32>().ok()?, slice))
    };
    let lines: Vec<(u32, Option<u32>)> = BUILT.captures_iter(&own).filter_map(line).collect();
    let built = lines.iter().filter(|(_, slice)| slice.is_none()).map(|(n, _)| *n).max().unwrap_or(0);
    let total = total_of(&own);
    if total.is_none() && lines.is_empty() {
        return None;
    }
    // the part in hand: the one after the whole parts built, or the highest part past them with a slice built (and its last slice)
    let sliced = lines.iter().filter_map(|(n, slice)| Some((*n, (*slice)?))).filter(|(n, _)| *n > built).max();
    let hand = sliced.map_or(built + 1, |(n, _)| n);
    // the item's own "Next, part N:" counts only from the part in hand on (a later part's build may leave it as it was)
    let said = NEXT.captures(&own).and_then(|c| Some(Part { n: c[1].parse().ok()?, words: words_of(&c[2]) })).filter(|p| p.n >= hand);
    let next = said.or_else(|| (!lines.is_empty()).then(|| Part { n: hand, words: String::new() }));
    let slice = sliced.filter(|(n, _)| next.as_ref().is_some_and(|p| p.n == *n)).map(|(_, last)| last + 1);
    Some(Parts { total, built, next, slice })
}

/// A need's item id and its part: "x#5" is ("x", Some(5)), "x" is ("x", None)
pub fn need_of(need: &str) -> (&str, Option<u32>) {
    need.split_once('#').map_or((need, None), |(id, n)| (id, n.parse().ok()))
}

/// A need is an item id, or an item id, "#" and a part number from 1 (no leading zero)
pub fn is_need(t: &str) -> bool {
    t.split_once('#').map_or_else(|| is_id(t), |(id, n)| is_id(id) && !n.starts_with('0') && n.bytes().all(|c| c.is_ascii_digit()) && n.parse::<u32>().is_ok())
}

/// The needs not met yet (as written): a need is met when its item is `done`, a part need also when the item's text (`text_of`:
/// queued, later or parked items) says that part is built. A part need beside a need of the whole item is left out: the whole
/// one waits
pub fn unmet(needs: &[String], done: impl Fn(&str) -> bool, mut text_of: impl FnMut(&str) -> Option<String>) -> Vec<String> {
    let waits = |need: &&String| {
        let (id, part) = need_of(need);
        match part {
            _ if done(id) => false,
            None => true,
            Some(_) if needs.iter().any(|n| n == id) => false,
            Some(n) => text_of(id).and_then(|md| parts_of(&md)).is_none_or(|p| p.built < n),
        }
    };
    needs.iter().filter(waits).cloned().collect()
}

/// How many parts an item has: its part files when 2 or more, else the "Built in <n> parts" of its text
pub fn total_of_item(content_len: usize, md: &str) -> Option<u32> {
    if content_len >= 2 { Some(content_len as u32) } else { parts_of(md).and_then(|p| p.total) }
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

#[cfg(test)]
mod tests {
    use super::super::vipneeds::lifted_of;
    use super::*;
    use serde_json::Value;
    use std::collections::HashMap;

    fn strings(v: &Value) -> Vec<String> {
        v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
    }

    fn texts(v: &Value) -> HashMap<String, String> {
        v.as_object().unwrap().iter().map(|(k, t)| (k.clone(), t.as_str().unwrap().to_string())).collect()
    }

    #[test]
    fn the_shared_need_cases() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../runner/ts/tests/fixtures/needs-on-parts.json");
        let all: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for c in all["unmet"].as_array().unwrap() {
            let (done, texts) = (strings(&c["done"]), texts(&c["texts"]));
            let got = unmet(&strings(&c["needs"]), |id| done.iter().any(|d| d == id), |id| texts.get(id).cloned());
            assert_eq!(got, strings(&c["unmet"]), "{}", c["name"]);
        }
        for c in all["lifted"].as_array().unwrap() {
            let items = texts(&c["texts"]).into_iter().map(|(id, md)| {
                let needs = md.lines().filter_map(|l| l.strip_prefix("Needs: item ")?.strip_suffix(" done")).map(String::from).collect();
                (id, (needs, md))
            });
            assert_eq!(lifted_of(&strings(&c["marked"]), &items.collect()), strings(&c["lifted"]), "{}", c["name"]);
        }
    }

    #[test]
    fn a_slice_built_names_the_part_in_hand_and_its_next_slice() {
        let md = "Built in 8 parts: (1) the oak; (2) the elm.\nPart 1 built 2026-10-27: the oak.\nPart 2 built 2026-10-28: the elm.\n\
            Part 3, first slice built 2026-10-29: a.\nPart 3, second slice built 2026-10-29. b.\nPart 4, first slice built 2026-10-30. c.\n";
        let p = parts_of(md).unwrap();
        assert_eq!((p.total, p.built, p.next.as_ref().map(|n| n.n), p.slice), (Some(8), 2, Some(4), Some(2)));
        assert_eq!(in_flight("The tools move: all of them", md, None), "The tools move, part 4 of 8");
        // an item's file may hold its lines twice: a slice counts once
        let twice = format!("{md}{}\n", md.lines().skip(3).collect::<Vec<_>>().join("\n"));
        assert_eq!(parts_of(&twice).unwrap().slice, Some(2));
        // a whole part built: the part after it, with no slice of it yet
        let p = parts_of(&format!("{md}Part 4 built 2026-10-31: d.\n")).unwrap();
        assert_eq!((p.built, p.next.map(|n| n.n), p.slice), (4, Some(5), None));
        // the item's own "Next, part N:" counts only from the part in hand on
        let p = parts_of(&format!("{md}Next, part 3: the ash.\n")).unwrap();
        assert_eq!(p.next, Some(Part { n: 4, words: String::new() }));
    }

    #[test]
    fn a_need_reads_as_an_id_and_a_part() {
        assert_eq!(need_of("x#5"), ("x", Some(5)));
        assert_eq!(need_of("x"), ("x", None));
        assert!(is_need("x#5") && is_need("x-1") && !is_need("x#05") && !is_need("x#0") && !is_need("x#") && !is_need("#5"));
    }
}
