use super::items::{dots_off, is_id, same_title};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::LazyLock;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartMark {
    Done,
    Check,
    Hand,
    ToCome,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PartLine {
    pub n: u32,
    pub mark: PartMark,
    pub when: String,
    pub commit: String,
    pub words: String,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub at: i64,
}

const NUMBERS: [&str; 12] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve",
];

static TOTAL: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r#"(?i)(?:^|[^"“])\bBuilt in (\w+) parts\b"#));
static BUILT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"\bPart (\d+) built\b"));
static BUILT_WORDS: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(r"\bPart (\d+) built(?: (\d{4})-(\d{2}-\d{2}))?[^:.]*: (.+)")
});
static PART_LINE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?m)^\s*Part (\d+): (.+)"));
static NEXT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"\bNext, part (\d+): (.+)"));
const BUILT_TAIL: &str = " (built)";
static SAID: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^(.+?), part (\d+): (.+)$"));

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub n: u32,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parts {
    pub total: Option<u32>,
    pub built: u32,
    pub next: Option<Part>,
}

impl Parts {
    pub fn hand_n(&self) -> u32 {
        self.next
            .as_ref()
            .map(|next| next.n)
            .filter(|n| *n > self.built)
            .unwrap_or(self.built + 1)
    }

    pub fn left(&self) -> u32 {
        self.total.unwrap_or(0).saturating_sub(self.hand_n() - 1)
    }

    pub fn all_built(text: &str) -> bool {
        parts_of(text).is_some_and(|p| p.total.is_some() && p.left() == 0)
    }

    pub fn more(text: &str) -> bool {
        parts_left(text) > 0
    }

    pub fn not_last(text: &str) -> bool {
        Self::not_last_after(text, 0)
    }

    pub fn not_last_after(text: &str, ahead: u32) -> bool {
        parts_left(text) > 1 + ahead
    }

    pub fn left_by(part: &str, text: &str) -> bool {
        if part.is_empty() {
            Self::not_last(text)
        } else {
            Self::more(part)
        }
    }

    pub fn hand(text: &str) -> u32 {
        parts_of(text).map_or(1, |p| p.hand_n())
    }

    pub fn half_built(text: &str) -> bool {
        parts_of(text).is_some_and(|p| p.built > 0 && p.left() > 0)
    }
}

pub fn parts_left(md: &str) -> u32 {
    parts_of(md).map_or(0, |p| p.left())
}

pub fn head_of(title: &str) -> String {
    let t = dots_off(title);
    t.split(':').next().unwrap_or("").trim().to_string()
}

const SHORT_HEAD: usize = 40;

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

fn total_of(marks: &str) -> Option<u32> {
    let said = TOTAL.captures_iter(marks).find_map(|c| {
        let said = c[1].to_lowercase();
        said.parse().ok().or_else(|| {
            NUMBERS
                .iter()
                .position(|n| *n == said)
                .and_then(|i| u32::try_from(i + 1).ok())
        })
    })?;
    Some(said)
}

fn blank_spans(line: &str, out: &mut String) {
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let close = match c {
            '`' | '"' => Some(c),
            '\u{201c}' => Some('\u{201d}'),
            _ => None,
        };
        let span = close
            .and_then(|close| rest[c.len_utf8()..].find(close).map(|i| (i, close)))
            .map(|(i, close)| c.len_utf8() + i + close.len_utf8());
        match span {
            Some(end) => blank(&rest[..end], out),
            None => out.push(c),
        }
        rest = &rest[span.unwrap_or(c.len_utf8())..];
    }
}

fn blank(text: &str, out: &mut String) {
    for c in text.chars() {
        if c.is_whitespace() {
            out.push(c);
        } else {
            out.extend(std::iter::repeat_n('_', c.len_utf8()));
        }
    }
}

fn marks_text(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let mut fenced = false;
    for line in md.split_inclusive('\n') {
        let fence = line.trim_start().starts_with("```");
        if fenced || fence || line.trim_start().starts_with('>') {
            blank(line, &mut out);
        } else {
            blank_spans(line, &mut out);
        }
        fenced ^= fence;
    }
    out
}

fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn listed_built(md: &str) -> u32 {
    (1u32..)
        .zip(titles_of(md))
        .filter(|(_, title)| title.ends_with(BUILT_TAIL))
        .map(|(n, _)| n)
        .last()
        .unwrap_or(0)
}

pub fn parts_of(md: &str) -> Option<Parts> {
    let (own, marks) = (flat(md), flat(&marks_text(md)));
    let listed = listed_built(md);
    let built = BUILT
        .captures_iter(&marks)
        .filter_map(|c| c[1].parse::<u32>().ok())
        .fold(listed, u32::max);
    let any_built = BUILT.is_match(&marks) || listed > 0;
    let total = total_of(&marks);
    if total.is_none() && !any_built {
        return None;
    }
    let said = NEXT
        .find(&marks)
        .and_then(|at| NEXT.captures(&own[at.start()..]))
        .and_then(|c| {
            Some(Part {
                n: c[1].parse().ok()?,
                words: words_of(&c[2]),
            })
        })
        .filter(|p| p.n > built);
    let next = said.or_else(|| {
        any_built.then(|| Part {
            n: built + 1,
            words: String::new(),
        })
    });
    Some(Parts { total, built, next })
}

pub fn need_of(need: &str) -> (&str, Option<u32>) {
    need.split_once('#')
        .map_or((need, None), |(id, n)| (id, n.parse().ok()))
}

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

pub fn list_line(md: &str) -> String {
    let marks = marks_text(md);
    marks
        .lines()
        .zip(md.lines())
        .find(|(mark, _)| TOTAL.is_match(mark))
        .map_or(String::new(), |(_, line)| line.trim().to_string())
}

pub fn total_of_item(md: &str) -> Option<u32> {
    parts_of(md).and_then(|p| p.total)
}

pub fn remaining_titles(md: &str, from: u32) -> Vec<String> {
    let Some(after) = list_of(md) else {
        return vec![];
    };
    let mut spans: Vec<(usize, usize)> = vec![];
    loop {
        let k = from + u32::try_from(spans.len()).unwrap_or(0);
        let at = spans.last().map_or(0, |s| s.1);
        let lead = if spans.is_empty() { "[;:]" } else { ";" };
        let Ok(re) = Regex::new(&format!(r"\({k}\)|{lead}\s*{k}\s+")) else {
            break;
        };
        let Some(f) = re.find(&after[at..]) else {
            break;
        };
        spans.push((at + f.start(), at + f.end()));
    }
    let clean = |s: &str| {
        let trimmed = s.trim_matches(|c: char| c.is_whitespace() || c == ';' || c == '.');
        trimmed
            .strip_suffix("(built)")
            .unwrap_or(trimmed)
            .trim()
            .to_string()
    };
    spans
        .iter()
        .enumerate()
        .map(|(i, &(_, start))| {
            if let Some(&(to, _)) = spans.get(i + 1) {
                clean(&after[start..to])
            } else {
                let rest = &after[start..];
                clean(&rest[..rest.find(". ").unwrap_or(rest.len())])
            }
        })
        .collect()
}

fn is_part_marker(line: &str) -> bool {
    line.trim()
        .strip_prefix("Part ")
        .and_then(|n| n.parse::<u32>().ok())
        .is_some_and(|n| n >= 2)
}

pub fn split_parts(md: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut fenced = false;
    for line in md.split_inclusive('\n') {
        let fence = line.trim_start().starts_with("```");
        if !fenced && !fence && is_part_marker(line) {
            let trimmed = cur.trim();
            out.push(if trimmed.is_empty() {
                String::new()
            } else {
                format!("{trimmed}\n")
            });
            cur.clear();
        } else {
            cur.push_str(line);
        }
        fenced ^= fence;
    }
    let trimmed = cur.trim();
    if !trimmed.is_empty() || !out.is_empty() {
        out.push(if trimmed.is_empty() {
            String::new()
        } else {
            format!("{trimmed}\n")
        });
    }
    out
}

pub fn join_parts(parts: &[String]) -> String {
    if parts.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            let _ = write!(out, "\n\nPart {}\n\n", i + 1);
        }
        out.push_str(part.trim());
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

pub fn part_title(head: &str, n: u32, total: Option<u32>, words: &str) -> String {
    let of = total.map_or(String::new(), |t| format!(" of {t}"));
    let words = if words.is_empty() {
        String::new()
    } else {
        format!(": {words}")
    };
    format!("{head}, part {n}{of}{words}")
}

pub fn part_said(subject: &str) -> Option<(String, u32, String)> {
    let text = dots_off(subject);
    let c = SAID.captures(&text)?;
    Some((c[1].to_string(), c[2].parse().ok()?, c[3].to_string()))
}

pub(crate) fn same_item(subject: &str, item: &str) -> bool {
    same_title(subject, item) || part_said(subject).is_some_and(|(head, ..)| head == head_of(item))
}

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
        .filter(|_| head_of(item) == head);
    part_title(&head, n, total, &words)
}

pub fn running(item: &str, md: &str) -> String {
    if parts_left(md) > 1 {
        head_of(item)
    } else {
        in_flight(item, md, None)
    }
}

fn list_of(md: &str) -> Option<String> {
    let end = TOTAL.find(&marks_text(md))?.end();
    let mut lines = md[end..].lines();
    let mut list = lines.next().unwrap_or("").to_string();
    if list.trim().trim_matches([':', '.']).is_empty() {
        let next = lines.map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
        if next.starts_with("(1)") || next.starts_with("1 ") {
            list = format!("{list} {next}");
        }
    }
    Some(list.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn titles_of(md: &str) -> Vec<String> {
    let Some(after) = list_of(md) else {
        return vec![];
    };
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
        .map(|(i, &(_, from))| {
            if let Some(&(to, _)) = spans.get(i + 1) {
                trim(&after[from..to])
            } else {
                let rest = &after[from..];
                trim(&rest[..rest.find(". ").unwrap_or(rest.len())])
            }
        })
        .collect()
}

fn part_lines_of(md: &str) -> HashMap<u32, String> {
    PART_LINE
        .captures_iter(md)
        .filter_map(|c| Some((c[1].parse().ok()?, words_of(&c[2]))))
        .collect()
}

fn built_lines_of(md: &str) -> HashMap<u32, (String, String)> {
    let mut lines = HashMap::new();
    let marks = marks_text(md);
    let notes = BUILT
        .find_iter(&marks)
        .filter_map(|at| BUILT_WORDS.captures(&md[at.start()..]));
    for c in notes {
        if let Ok(n) = c[1].parse::<u32>() {
            let when = c.get(3).map_or(String::new(), |m| m.as_str().to_string());
            lines.insert(n, (when, words_of(&c[4])));
        }
    }
    lines
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanPart {
    pub n: u32,
    pub size: String,
    pub words: String,
}

pub fn plan_parts(plan: &str) -> Vec<PlanPart> {
    plan.lines()
        .filter_map(|line| line.strip_prefix("###").or_else(|| line.strip_prefix("##")))
        .filter_map(|rest| rest.strip_prefix(" Part "))
        .filter_map(|rest| {
            let (head, tail) = rest.split_once(':')?;
            let (n, size) = match head.split_once(" (") {
                Some((n, rest)) => {
                    let size = rest.strip_suffix(')').unwrap_or("");
                    let size = if matches!(size, "S" | "M" | "L" | "XL") {
                        size.to_string()
                    } else {
                        String::new()
                    };
                    (n, size)
                }
                None => (head, String::new()),
            };
            Some(PlanPart {
                n: n.trim().parse().ok()?,
                size,
                words: words_of(tail),
            })
        })
        .collect()
}

pub fn plan_sizes(plan: &str) -> HashMap<u32, String> {
    plan_parts(plan)
        .into_iter()
        .filter(|p| !p.size.is_empty())
        .map(|p| (p.n, p.size))
        .collect()
}

pub fn built_words(md: &str, n: u32) -> Option<String> {
    built_lines_of(md)
        .remove(&n)
        .map(|(_, words)| words)
        .filter(|w| !w.is_empty())
}

pub fn lines_of(md: &str) -> Vec<PartLine> {
    let Some(parts) = parts_of(md) else {
        return vec![];
    };
    let titles = titles_of(md);
    let lone = part_lines_of(md);
    let mut built_lines = built_lines_of(md);
    let hand = parts.hand_n();
    let count = parts.total.map_or_else(
        || hand.max(u32::try_from(titles.len()).unwrap_or(u32::MAX)),
        |total| total.max(parts.built),
    );
    (1..=count)
        .map(|n| {
            let title = titles
                .get((n - 1) as usize)
                .map(|t| t.strip_suffix(BUILT_TAIL).unwrap_or(t).to_string())
                .or_else(|| lone.get(&n).cloned())
                .unwrap_or_default();
            let mark = match n.cmp(&hand) {
                Ordering::Less => PartMark::Done,
                Ordering::Equal => PartMark::Hand,
                Ordering::Greater => PartMark::ToCome,
            };
            let (when, said) = match mark {
                PartMark::Done => built_lines.remove(&n).unwrap_or_default(),
                _ => Default::default(),
            };
            PartLine {
                n,
                mark,
                when,
                commit: String::new(),
                words: if said.is_empty() { title } else { said },
                size: String::new(),
                at: 0,
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "tests/parts.rs"]
mod tests;
