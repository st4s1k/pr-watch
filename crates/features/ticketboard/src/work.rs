//! A story's WORK.md as the ticket-workflow skill writes it (its section "What the ticket board reads" is the
//! contract): the heading, the subtask table, the blocker, the build order, Done, In progress, Todo per subtask,
//! Acceptance. Pure.
use std::collections::{BTreeMap, BTreeSet};

use crate::words::{code_len, first_clause, first_key, key_len, keys_in, plain, trim_chars};

#[derive(Clone)]
pub struct Bullet {
    pub text: String,
    pub boxed: Option<bool>,
    pub more: Vec<String>,
    pub full: String,
    pub loose: bool,
}

#[derive(Clone, Default)]
pub struct TodoBlock {
    pub heading: String,
    pub items: Vec<Bullet>,
    pub notes: Vec<String>,
    pub base: String,
    pub text: String,
}

pub struct AcTest {
    pub class: String,
    pub method: String,
}

pub struct AcRow {
    pub n: u32,
    pub nfr: String,
    pub what: String,
    pub story: String,
    pub tests: Vec<AcTest>,
    pub ignored: String,
    pub other: String,
}

/// The subtasks a blocker holds: `why` is the short reason (the row), `said` the blocker's own words.
pub struct Blocker {
    pub keys: Vec<String>,
    pub why: BTreeMap<String, String>,
    pub said: BTreeMap<String, String>,
}

/// A `## ` or `### ` block: its heading and the lines under it.
pub struct Section {
    pub name: String,
    pub lines: Vec<String>,
}

#[derive(Default)]
pub struct Work {
    pub key: String,
    pub code: String,
    pub title: String,
    pub kind: String,
    pub table: Vec<BTreeMap<String, String>>,
    pub sections: Vec<String>,
    pub blocker: Option<Blocker>,
    pub order: Vec<String>,
    pub covers: BTreeMap<String, Vec<u32>>,
    pub stack: String,
    pub done: Vec<Bullet>,
    pub progress: BTreeMap<String, String>,
    pub todo: BTreeMap<String, TodoBlock>,
    pub todo_blocks: BTreeMap<String, Vec<TodoBlock>>,
    pub acceptance: Vec<AcRow>,
    pub ac_total: u32,
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn lines(text: &str) -> Vec<String> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
        .collect()
}

/// The blocks that start with `mark` ("## "), in order; with `keep_head`, the lines before the first one are under "".
fn blocks(ls: &[String], mark: &str, keep_head: bool) -> Vec<Section> {
    let mut out = Vec::new();
    if keep_head {
        out.push(Section {
            name: String::new(),
            lines: Vec::new(),
        });
    }
    for line in ls {
        if let Some(name) = line.strip_prefix(mark) {
            out.push(Section {
                name: name.trim().to_string(),
                lines: Vec::new(),
            });
        } else if let Some(last) = out.last_mut() {
            last.lines.push(line.clone());
        }
    }
    out
}

/// The number the text starts with, and its length in characters; none when it starts with no digit.
fn number(s: &[char]) -> Option<(u32, usize)> {
    let end = s
        .iter()
        .position(|c| !c.is_ascii_digit())
        .unwrap_or(s.len());
    let value = s[..end].iter().collect::<String>().parse().ok()?;
    Some((value, end))
}

fn skip_space(s: &[char], from: usize) -> usize {
    (from..s.len())
        .find(|i| !s[*i].is_whitespace())
        .unwrap_or(s.len())
}

/// Every `\bAC (\d+)\b` of `text`, in order.
fn ac_plain(text: &str) -> Vec<u32> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    for at in 0..chars.len() {
        let starts = at == 0 || !is_word(chars[at - 1]);
        if !(starts && chars[at..].starts_with(&['A', 'C', ' '])) {
            continue;
        }
        if let Some((n, len)) = number(&chars[at + 3..]) {
            if !chars.get(at + 3 + len).is_some_and(|c| is_word(*c)) {
                found.push(n);
            }
        }
    }
    found
}

/// The numbers and signs of an "AC" mention at `at` ("AC 1–6", "ACs 2, 3", "AC 1 and 4"), and where it ends.
fn ac_group(chars: &[char], at: usize) -> Option<(String, usize)> {
    if !(chars[at..].starts_with(&['A', 'C']) && (at == 0 || !is_word(chars[at - 1]))) {
        return None;
    }
    let after = at + 2 + usize::from(chars.get(at + 2) == Some(&'s'));
    let from = skip_space(chars, after);
    if from == after {
        return None;
    }
    let (_, len) = number(&chars[from..]).filter(|(_, len)| *len > 0)?;
    let mut end = from + len;
    loop {
        let sep = skip_space(chars, end);
        let width = match chars.get(sep) {
            Some('–' | '-' | '+' | ',' | '&') => 1,
            Some('a') if chars[sep..].starts_with(&['a', 'n', 'd']) => 3,
            _ => break,
        };
        let next = skip_space(chars, sep + width);
        match number(&chars[next..]).filter(|(_, more)| *more > 0) {
            Some((_, more)) => end = next + more,
            None => break,
        }
    }
    Some((chars[from..end].iter().collect(), end))
}

/// A part of a mention: "1–4" is those four ACs, "7" is one.
fn ac_part(part: &str, out: &mut BTreeSet<u32>) {
    let chars: Vec<char> = part.trim().chars().collect();
    let Some((low, len)) = number(&chars).filter(|(_, len)| *len > 0) else {
        return;
    };
    let dash = skip_space(&chars, len);
    let high = if matches!(chars.get(dash), Some('–' | '-')) {
        number(&chars[skip_space(&chars, dash + 1)..]).filter(|(_, more)| *more > 0)
    } else {
        None
    };
    match high {
        Some((high, _)) => out.extend(low..=high),
        None if len == chars.len() => {
            out.insert(low);
        }
        None => {}
    }
}

/// A mention's text cut at its "+", ",", "&" and "and".
fn ac_parts(group: &str) -> Vec<String> {
    let chars: Vec<char> = group.chars().collect();
    let mut parts = vec![String::new()];
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], '+' | ',' | '&') {
            parts.push(String::new());
            i += 1;
        } else if chars[i..].starts_with(&['a', 'n', 'd']) {
            parts.push(String::new());
            i += 3;
        } else {
            if let Some(part) = parts.last_mut() {
                part.push(chars[i]);
            }
            i += 1;
        }
    }
    parts
}

/// What a heading says after "(blocked": "on ABC-1" in "(blocked on ABC-1)".
fn blocked_on(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    lower.match_indices("(blocked").find_map(|(at, word)| {
        let rest = &name[at + word.len()..];
        let after = rest.trim_start();
        let head = after.get(..3).filter(|h| h.eq_ignore_ascii_case("on "))?;
        let inside = after[3..]
            .split(')')
            .next()
            .filter(|inside| !inside.is_empty() && after[3..].contains(')'))?;
        (after.len() < rest.len()).then(|| format!("{head}{inside}"))
    })
}

/// The branch a Todo heading says it starts from: "from `main`".
fn base_of(name: &str) -> String {
    name.match_indices("from")
        .find_map(|(at, word)| {
            let rest = &name[at + word.len()..];
            let after = rest.trim_start();
            let after = after.strip_prefix('`').unwrap_or(after);
            let end = after
                .find(|c: char| !(is_word(c) || "/.-".contains(c)))
                .unwrap_or(after.len());
            (rest.starts_with(char::is_whitespace) && end > 0).then(|| after[..end].to_string())
        })
        .unwrap_or_default()
}

/// Whether the heading says "none" as a word.
fn has_none(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.match_indices("none").any(|(at, word)| {
        !lower[..at].chars().next_back().is_some_and(is_word)
            && !lower[at + word.len()..].chars().next().is_some_and(is_word)
    })
}

/// The heading without its "Blocker" or "Blockers" and the signs after it.
fn strip_blockers(name: &str) -> &str {
    let lower = name.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("blocker") else {
        return name;
    };
    let cut = "blocker".len() + usize::from(rest.starts_with('s'));
    name[cut..].trim_start_matches(|c: char| !is_word(c))
}

/// What a "NFR" cell says after the word, "NFR" when nothing; none when the cell does not start with NFR.
fn nfr_of(cell: &str) -> Option<String> {
    let head = cell.get(..3).filter(|h| h.eq_ignore_ascii_case("nfr"))?;
    let rest = &cell[head.len()..];
    if rest.chars().next().is_some_and(is_word) {
        return None;
    }
    Some(if rest.trim().is_empty() {
        "NFR".to_string()
    } else {
        rest.trim().to_string()
    })
}

/// How many UTF-16 units come before the character at `at` (the TypeScript counted its indexes so).
fn utf16_before(text: &str, at: usize) -> usize {
    text.chars().take(at).map(char::len_utf16).sum()
}

/// The key a text starts with, after any stars: "**ABC-1** first".
fn starred_key(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let at = chars.iter().position(|c| *c != '*').unwrap_or(chars.len());
    key_len(&chars, at).map(|len| chars[at..at + len].iter().collect())
}

/// The key of a build-order line: "2. **ABC-2** next".
fn numbered_key(line: &str) -> Option<String> {
    let chars: Vec<char> = line.chars().collect();
    let (_, len) = number(&chars).filter(|(_, len)| *len > 0)?;
    let from = skip_space(&chars, len + 1);
    if chars.get(len) != Some(&'.') || from == len + 1 {
        return None;
    }
    starred_key(&chars[from..].iter().collect::<String>())
}

/// The `Class#method` names a "Proven by" cell holds in backticks.
fn tests_of(cell: &str) -> Vec<AcTest> {
    let chars: Vec<char> = cell.chars().collect();
    let name_end = |from: usize, extra: &str| {
        (from..chars.len())
            .find(|i| !(is_word(chars[*i]) || extra.contains(chars[*i])))
            .unwrap_or(chars.len())
    };
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '`' {
            let class_end = name_end(i + 1, ".$");
            let method_end = name_end(class_end + 1, "");
            if class_end > i + 1
                && chars.get(class_end) == Some(&'#')
                && method_end > class_end + 1
                && chars.get(method_end) == Some(&'`')
            {
                found.push(AcTest {
                    class: chars[i + 1..class_end].iter().collect(),
                    method: chars[class_end + 1..method_end].iter().collect(),
                });
                i = method_end;
            }
        }
        i += 1;
    }
    found
}

/// What the heading line "# KEY — CODE: title" says: the key, the code and the title.
fn heading(line: &str) -> Option<[String; 3]> {
    let chars: Vec<char> = line.strip_prefix('#')?.chars().collect();
    let key_at = skip_space(&chars, 0);
    if key_at == 0 {
        return None;
    }
    let key_len = key_len(&chars, key_at)?;
    let dash = skip_space(&chars, key_at + key_len);
    if !matches!(chars.get(dash), Some('—' | '–' | '-')) {
        return None;
    }
    let at = skip_space(&chars, dash + 1);
    let code = code_len(&chars, at).filter(|len| chars.get(at + len) == Some(&':'));
    let key = chars[key_at..key_at + key_len].iter().collect();
    Some(match code {
        Some(len) => [
            key,
            chars[at..at + len].iter().collect(),
            chars[skip_space(&chars, at + len + 1)..].iter().collect(),
        ],
        None => [key, String::new(), chars[at..].iter().collect()],
    })
}

impl Work {
    /// The `## ` sections in order; the lines before the first one are under "".
    pub fn sections(text: &str) -> Vec<Section> {
        blocks(&lines(text), "## ", true)
    }

    /// The first section whose heading starts with `prefix`, in any case.
    pub fn section<'a>(secs: &'a [Section], prefix: &str) -> Option<&'a Section> {
        secs.iter()
            .find(|s| s.name.to_lowercase().starts_with(prefix))
    }

    /// The lines of the section `prefix`, none when it is not there.
    fn body<'a>(secs: &'a [Section], prefix: &str) -> &'a [String] {
        Self::section(secs, prefix).map_or(&[], |s| s.lines.as_slice())
    }

    /// Top-level list items with their continuation lines.
    pub fn bullets(ls: &[String]) -> Vec<Bullet> {
        let mut items: Vec<Bullet> = Vec::new();
        for line in ls {
            if let Some(rest) = line.strip_prefix("- ") {
                let mark: Vec<char> = rest.chars().take(4).collect();
                let boxed = matches!(mark.as_slice(), ['[', ' ' | 'x' | 'X', ']', ' ']);
                let (state, text) = if boxed {
                    (Some(mark[1] != ' '), &rest[4..])
                } else {
                    (None, rest)
                };
                items.push(Bullet {
                    text: text.to_string(),
                    boxed: state,
                    more: Vec::new(),
                    full: String::new(),
                    loose: false,
                });
            } else if !line.trim().is_empty()
                && (line.starts_with("  ") || line.starts_with('\t'))
                && !items.is_empty()
            {
                if let Some(last) = items.last_mut() {
                    last.more.push(line.trim().to_string());
                }
            } else if !line.trim().is_empty() && !line.starts_with('#') {
                items.push(Bullet {
                    text: line.trim().to_string(),
                    boxed: None,
                    more: Vec::new(),
                    full: String::new(),
                    loose: true,
                });
            }
        }
        for item in &mut items {
            let rest = item.more.iter().filter(|m| !m.starts_with("- "));
            item.full = std::iter::once(&item.text)
                .chain(rest)
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
        }
        items
    }

    /// `### ` blocks inside a section.
    pub fn subsections(ls: &[String]) -> Vec<Section> {
        blocks(ls, "### ", false)
    }

    /// The first markdown table whose header's first column starts with `first`: a map of column to cell per row.
    pub fn table(ls: &[String], first: &str) -> Vec<BTreeMap<String, String>> {
        let mut rows = Vec::new();
        let mut header: Option<Vec<String>> = None;
        for line in ls {
            if !line.starts_with('|') {
                if header.is_some() && !rows.is_empty() {
                    break;
                }
                continue;
            }
            let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
            let cells: Vec<String> = inner.split('|').map(|c| c.trim().to_string()).collect();
            if header.is_none() {
                if cells[0].to_lowercase().starts_with(first) {
                    header = Some(cells.iter().map(|c| c.to_lowercase()).collect());
                }
                continue;
            }
            let names = header.as_deref().unwrap_or_default();
            if cells.concat().chars().all(|c| "-: ".contains(c)) {
                continue;
            }
            rows.push(
                names
                    .iter()
                    .zip(&cells)
                    .map(|(h, c)| (h.clone(), c.clone()))
                    .collect(),
            );
        }
        rows
    }

    /// Every AC a line names: "AC 1–6", "AC 1+6", "ACs 2, 3", "AC 1–4, 7".
    pub fn ac_mentions(text: &str) -> Vec<u32> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = BTreeSet::new();
        let mut i = 0;
        while i < chars.len() {
            match ac_group(&chars, i) {
                Some((group, end)) => {
                    ac_parts(&group)
                        .iter()
                        .for_each(|part| ac_part(part, &mut out));
                    i = end;
                }
                None => i += 1,
            }
        }
        out.into_iter().collect()
    }

    /// The ACs an AC item covers: the one before its colon ("AC 2: ..."), else every AC it names.
    pub fn ac_numbers(text: &str) -> Vec<u32> {
        let chars: Vec<char> = text.chars().collect();
        if chars.starts_with(&['A', 'C', ' ']) {
            if let Some((n, len)) = number(&chars[3..]).filter(|(_, len)| *len > 0) {
                let mut at = skip_space(&chars, 3 + len);
                if chars.get(at) == Some(&'(') {
                    if let Some(close) = chars[at..].iter().position(|c| *c == ')') {
                        at = skip_space(&chars, at + close + 1);
                    }
                }
                if chars.get(at) == Some(&':') {
                    return vec![n];
                }
            }
        }
        ac_plain(text)
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// "AC 1–4, 7".
    pub fn ranges(ns: &[u32]) -> String {
        let sorted: Vec<u32> = ns
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < sorted.len() {
            let mut j = i;
            while j + 1 < sorted.len() && sorted[j + 1] == sorted[j] + 1 {
                j += 1;
            }
            out.push(if i == j {
                sorted[i].to_string()
            } else {
                format!("{}–{}", sorted[i], sorted[j])
            });
            i = j + 1;
        }
        format!("AC {}", out.join(", "))
    }

    fn blocker(secs: &[Section]) -> Option<Blocker> {
        let mut why = BTreeMap::new();
        let mut said = BTreeMap::new();
        if let Some(block) = Self::section(secs, "blocker").filter(|b| !has_none(&b.name)) {
            let name = block.name.as_str();
            let heading_rest = plain(strip_blockers(name));
            let items = Self::bullets(&block.lines);
            let first = items.first().map(|b| plain(&b.full)).unwrap_or_default();
            for key in keys_in(name) {
                said.insert(
                    key.clone(),
                    if first.is_empty() {
                        heading_rest.clone()
                    } else {
                        first.clone()
                    },
                );
                why.insert(key, heading_rest.clone());
            }
            for item in &items {
                if let Some((at, key)) =
                    first_key(&item.text).filter(|(at, _)| utf16_before(&item.text, *at) < 4)
                {
                    said.entry(key.clone()).or_insert_with(|| plain(&item.full));
                    let after: String = item.text.chars().skip(at + key.chars().count()).collect();
                    why.entry(key)
                        .or_insert_with(|| trim_chars(&first_clause(&after), " *:—-"));
                }
            }
        }
        for sub in Self::subsections(Self::body(secs, "todo")) {
            if let (Some(key), Some(on)) = (keys_in(&sub.name).first(), blocked_on(&sub.name)) {
                why.insert(key.clone(), plain(&on));
            }
        }
        let keys: Vec<String> = why.keys().cloned().collect();
        (!keys.is_empty()).then_some(Blocker { keys, why, said })
    }

    fn acceptance(secs: &[Section]) -> Vec<AcRow> {
        let mut rows = Vec::new();
        for row in Self::table(Self::body(secs, "acceptance"), "ac") {
            let get = |name: &str| row.get(name).cloned().unwrap_or_default();
            let cell = plain(&get("ac"));
            let digits: String = cell
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(char::is_ascii_digit)
                .collect();
            let nfr = nfr_of(&cell);
            if digits.is_empty() && nfr.is_none() {
                continue;
            }
            let proven = get("proven by");
            let said = plain(&proven);
            let ignored = proven
                .trim_start_matches(|c: char| !is_word(c))
                .to_ascii_lowercase()
                .starts_with("ignored");
            rows.push(AcRow {
                n: if nfr.is_some() {
                    0
                } else {
                    digits.parse().unwrap_or(0)
                },
                nfr: nfr.unwrap_or_default(),
                what: plain(&get("what")),
                story: keys_in(&get("in")).into_iter().next().unwrap_or_default(),
                tests: tests_of(&proven),
                ignored: if ignored { said.clone() } else { String::new() },
                other: if said.is_empty() || said == "—" || said == "-" {
                    String::new()
                } else {
                    said
                },
            });
        }
        rows
    }

    /// The work file read: its heading, tables, sections and ACs.
    pub fn parse(text: &str) -> Work {
        let secs = Self::sections(text);
        let head = &secs[0].lines;
        let h1 = head
            .iter()
            .find(|l| l.starts_with("# "))
            .cloned()
            .unwrap_or_else(|| "# ".into());
        let meta = head
            .iter()
            .position(|l| *l == h1)
            .and_then(|at| head[at + 1..].iter().find(|l| !l.trim().is_empty()))
            .cloned()
            .unwrap_or_default();
        let mut order = Vec::new();
        let mut covers = BTreeMap::new();
        for line in Self::body(&secs, "build order") {
            if let Some(key) = numbered_key(line) {
                covers.insert(key.clone(), Self::ac_mentions(line));
                order.push(key);
            }
        }
        let mut progress = BTreeMap::new();
        for item in Self::bullets(Self::body(&secs, "in progress")) {
            if let Some(key) = starred_key(&item.text) {
                progress.insert(
                    key,
                    std::iter::once(&item.text)
                        .chain(&item.more)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
        }
        let mut todo = BTreeMap::new();
        let mut todo_blocks: BTreeMap<String, Vec<TodoBlock>> = BTreeMap::new();
        for sub in Self::subsections(Self::body(&secs, "todo")) {
            let Some(key) = keys_in(&sub.name).into_iter().next() else {
                continue;
            };
            let (items, rest): (Vec<Bullet>, Vec<Bullet>) = Self::bullets(&sub.lines)
                .into_iter()
                .partition(|b| b.boxed.is_some());
            let notes = rest.into_iter().map(|b| b.full).collect();
            let block = TodoBlock {
                heading: sub.name.clone(),
                items,
                notes,
                base: base_of(&sub.name),
                text: sub.lines.join("\n"),
            };
            todo.entry(key.clone()).or_insert_with(|| block.clone());
            todo_blocks.entry(key).or_default().push(block);
        }
        let acs: BTreeSet<u32> = ac_plain(text)
            .into_iter()
            .chain(Self::ac_mentions(text))
            .collect();
        let [key, code, title] = heading(&h1).unwrap_or_default();
        Work {
            key,
            code,
            title: plain(&title),
            kind: if meta.contains('·') {
                plain(meta.split('·').next().unwrap_or("")).to_lowercase()
            } else {
                String::new()
            },
            table: Self::table(head, "subtask"),
            sections: secs[1..].iter().map(|s| s.name.clone()).collect(),
            blocker: Self::blocker(&secs),
            order,
            covers,
            stack: Self::body(&secs, "stack").join("\n"),
            done: Self::bullets(Self::body(&secs, "done"))
                .into_iter()
                .filter(|b| b.boxed.is_some())
                .collect(),
            progress,
            todo,
            todo_blocks,
            acceptance: Self::acceptance(&secs),
            ac_total: acs.last().copied().unwrap_or(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: &str = include_str!("../../../../plugins/ticketboard/ticketboard/tests/fixture/tickets/acme-invoices/ABC-100/WORK.md");

    #[test]
    fn the_fixtures_work_md_parses() {
        let work = Work::parse(WORK);
        assert_eq!(
            (work.code.as_str(), work.key.as_str()),
            ("INV-7", "ABC-100")
        );
        assert_eq!(work.title, "InvoiceIssued Reports the Revision It Reflects");
        assert_eq!(work.kind, "story");
        let table: Vec<&str> = work
            .table
            .iter()
            .map(|row| row["subtask"].as_str())
            .collect();
        assert_eq!(table, ["ABC-101", "ABC-102", "ABC-103"]);
        assert_eq!(work.order, ["ABC-101", "ABC-102", "ABC-103"]);
        assert!(work.blocker.is_none()); // "Blocker: none for the code"
    }

    #[test]
    fn a_heading_gives_its_key_code_and_title() {
        let [key, code, title] = heading("# ABC-1 — INV-7: The `title`").expect("a heading");
        assert_eq!(
            (key.as_str(), code.as_str(), title.as_str()),
            ("ABC-1", "INV-7", "The `title`")
        );
        let [_, code, title] = heading("# ABC-1 - no code").expect("a heading");
        assert_eq!((code.as_str(), title.as_str()), ("", "no code"));
        assert!(heading("# nothing").is_none());
    }

    #[test]
    fn sections_bullets_and_tables() {
        let secs = Work::sections("top\n## Done\n- [x] one\n  more\n- [ ] two\n- plain\n## Todo\n### ABC-1 (blocked on ABC-9) from `main`\n");
        assert_eq!(
            secs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["", "Done", "Todo"]
        );
        let items = Work::bullets(&secs[1].lines);
        assert_eq!(
            items.iter().map(|b| b.boxed).collect::<Vec<_>>(),
            [Some(true), Some(false), None]
        );
        assert_eq!(items[0].full, "one more");
        let rows = Work::table(
            &lines("| Subtask | Title |\n|---|---|\n| ABC-1 | A |\n| ABC-2 | B |\n\n| x |"),
            "subtask",
        );
        assert_eq!(
            rows.iter().map(|r| r["title"].as_str()).collect::<Vec<_>>(),
            ["A", "B"]
        );
        let work = Work::parse("# ABC-1 — T\n\n## Blocker / overlap\n\n- ABC-2 waits on a release. More.\n\n## Todo\n\n### ABC-1 (blocked on ABC-9) from `main`\n- [ ] x\n");
        let blocker = work.blocker.expect("a blocker");
        assert_eq!(blocker.keys, ["ABC-1", "ABC-2"]);
        assert_eq!(blocker.why["ABC-1"], "on ABC-9");
        assert_eq!(blocker.why["ABC-2"], "waits on a release");
        assert_eq!(work.todo["ABC-1"].base, "main");
    }

    #[test]
    fn acs_are_mentioned_in_ranges_and_lists() {
        assert_eq!(
            Work::ac_mentions("AC 1–3, 7 and ACs 9 + 10, see AC 2"),
            [1, 2, 3, 7, 9, 10]
        );
        assert_eq!(Work::ac_numbers("AC 2 (note): first"), [2]);
        assert_eq!(Work::ac_numbers("covers AC 5 and AC 3 and AC 5"), [3, 5]);
        assert_eq!(Work::ranges(&[7, 1, 2, 3, 3]), "AC 1–3, 7");
    }

    #[test]
    fn the_acceptance_table_reads_its_rows() {
        let work = Work::parse("# ABC-1 — T\n\n## Acceptance\n\n| AC | What | In | Proven by |\n|---|---|---|---|\n| AC 1 | the **thing** | ABC-2 | `FooTest#works`, `a.BarTest#fails` |\n| NFR | speed | | ignored: slow |\n");
        assert_eq!(work.acceptance.len(), 2);
        let first = &work.acceptance[0];
        assert_eq!(
            (
                first.n,
                first.what.as_str(),
                first.story.as_str(),
                first.tests.len()
            ),
            (1, "the thing", "ABC-2", 2)
        );
        assert_eq!(
            (
                first.tests[1].class.as_str(),
                first.tests[1].method.as_str()
            ),
            ("a.BarTest", "fails")
        );
        let nfr = &work.acceptance[1];
        assert_eq!(
            (
                nfr.n,
                nfr.nfr.as_str(),
                nfr.what.as_str(),
                nfr.ignored.as_str()
            ),
            (0, "NFR", "speed", "ignored: slow")
        );
        assert_eq!(work.ac_total, 1);
    }
    #[test]
    fn a_blocker_says_why_in_short_and_in_its_own_words() {
        let text = "# ABC-1 — T\n\n## Blocker / overlap\n\n- **ABC-103 overlaps PR #68.** It adds the same rule.\n  Plan: when #68 merges, check the rule; if #68 drops it, add it here.\n";
        let blocker = Work::parse(text).blocker.expect("a blocker");
        assert_eq!(blocker.keys, ["ABC-103"]);
        assert_eq!(blocker.why["ABC-103"], "overlaps PR #68");
        assert_eq!(
            blocker.said["ABC-103"],
            "ABC-103 overlaps PR #68. It adds the same rule. Plan: when #68 merges, check the rule; if #68 drops it, add it here."
        );
        // a key in the heading holds the whole heading as its reason
        let head =
            Work::parse("# ABC-1 — T\n\n## Blocker: ABC-103 waits on the platform release\n")
                .blocker
                .expect("a blocker");
        assert_eq!(head.why["ABC-103"], "ABC-103 waits on the platform release");
        assert_eq!(
            head.said["ABC-103"],
            "ABC-103 waits on the platform release"
        );
        // none: no blocker
        assert!(
            Work::parse("# ABC-1 — T\n\n## Blocker: none for the code\n\n- ABC-2 waits\n")
                .blocker
                .is_none()
        );
        // the key must stand within the first 4 characters: an emoji counts two units, as in the TypeScript
        assert!(
            Work::parse("# ABC-1 — T\n\n## Blocker / x\n\n- 🚧🚧 ABC-2 waits\n")
                .blocker
                .is_none()
        );
    }
}
