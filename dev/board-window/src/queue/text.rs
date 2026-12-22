use super::checks::{Checks, TAG};
use super::pairs::Pairs;
use crate::reader::items::{check, is_sha, Item};
use crate::Error;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::LazyLock;

pub(crate) fn no_dots(text: &str) -> String {
    text.replace(['`'], "")
        .replace("**", "")
        .trim_end_matches('.')
        .to_string()
}

pub(crate) fn title_of_text(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let one = one
        .strip_prefix("- ")
        .map(str::to_string)
        .or_else(|| {
            let digits = one.chars().take_while(char::is_ascii_digit).count();
            (digits > 0)
                .then(|| one[digits..].strip_prefix(". ").map(str::to_string))
                .flatten()
        })
        .unwrap_or(one);
    let Some(rest) = one.strip_prefix("**") else {
        return String::new();
    };
    let close = (1..rest.len())
        .filter(|i| rest.is_char_boundary(*i))
        .find(|i| rest[*i..].starts_with("**") && !rest[..*i].ends_with(' '));
    close.map_or(String::new(), |i| rest[..i].to_string())
}

pub(crate) fn slug_of(title: &str) -> String {
    let lower = title.to_lowercase();
    let mut out = String::new();
    for c in lower.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out.trim_start_matches('-').chars().take(40).collect();
    out.trim_end_matches('-').to_string()
}

pub(crate) fn free_name(name: &str, taken: &mut dyn FnMut(&str) -> bool) -> String {
    let mut free = name.to_string();
    let mut n = 2;
    while taken(&free) {
        free = format!("{name}-{n}");
        n += 1;
    }
    free
}

pub(crate) fn slug(title: &str) -> String {
    Some(slug_of(title))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "item".to_string())
}

pub fn text_of(item: &Item, md: &str) -> String {
    let mut lines = vec![format!(
        "**{}** *({} · {})*",
        item.title,
        item.size.word(),
        item.kind.word()
    )];
    let mut add = |line: String| lines.push(line);
    if let Some(q) = &item.queued {
        add(format!("Queued: {q}"));
    }
    if let Some(r) = &item.retry {
        add(format!("Retry alone: {r}"));
    }
    item.needs
        .iter()
        .for_each(|id| add(format!("Needs: item {id} done")));
    item.waits.iter().for_each(|w| add(format!("Waits: {w}")));
    if let Some(v) = &item.valuable {
        add(format!("Valuable: {v}"));
    }
    item.confirmed
        .iter()
        .for_each(|c| add(format!("Confirmed: {c}")));
    if !md.trim().is_empty() {
        add(md.trim().to_string());
    }
    if let Some(d) = &item.done {
        let mark = [d.sha.as_deref(), d.version.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        add(format!(
            "{}: {mark}",
            if item.lane == "tools" {
                "Done"
            } else {
                "Shipped"
            }
        ));
    }
    if let Some(p) = &item.parked {
        add(format!("Parked: {} · {}", p.at, p.why));
    }
    if let Some(c) = &item.cut {
        add(format!("Parked: {} · cut: {}", c.at, c.why));
    }
    lines.join("\n") + "\n"
}

pub struct Converted {
    pub item: Item,
    pub md: String,
    pub later: bool,
    pub notes: Vec<String>,
}

static HEAD: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?s)^\s*(?:- |\d+\. )?\*\*.*?\S\*\*"));
static TAG_FIRST: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^\s*\*\((S|M|L|XL) · ([a-z-]+)\)\*"));
static NAME: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"^\s*(Queued|Pinned|Placed|Confirmed|Parked|Done|Shipped|Needs|Waits|Valuable|Retry alone):"
    )
});
static QUEUED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^Queued:\s*(\d{4}-\d{2}-\d{2} \d{2}:\d{2})"));
static RETRY: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^Retry alone:\s*(\S.*)$"));
static LAST: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^(?:Pinned|Placed):\s*last\b"));
static AFTER: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r#"^Pinned:\s*(?:right )?after\s+"(.*)$"#));
static CONFIRMED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^Confirmed:\s*(\S.*)$"));
static PARKED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^Parked:\s*(\d{4}-\d{2}-\d{2} \d{2}:\d{2}) · (\S.*)$"));
static DONE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^(?:Done|Shipped):(.*)$"));
static VERSION: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"\bv\d+\.\d+\.\d+\b"));
static NEEDS: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^(?:Needs|Waits):\s*item\s+(\S+)\s+done\b"));
static WAITS: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"^Waits:\s*(\S.*)$"));
static VALUABLE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^Valuable:\s*(\S.*)$"));

pub fn unread_needs(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| {
            line.strip_prefix("- ")
                .unwrap_or(line)
                .starts_with("Needs:")
                && !NEEDS.is_match(line)
        })
        .map(|line| Checks::cut(line, 60))
}

struct Fields {
    rec: Map<String, Value>,
    needs: Vec<String>,
    confirmed: Vec<String>,
    waits: Vec<String>,
    to_later: bool,
    queued_again: bool,
}

impl Fields {
    fn set(&mut self, key: &str, value: Value) -> bool {
        if self.rec.contains_key(key) {
            return false;
        }
        self.rec.insert(key.to_string(), value);
        true
    }

    fn take<S: BuildHasher>(&mut self, line: &str, titles: &HashMap<String, String, S>) -> bool {
        if let Some(m) = QUEUED.captures(line) {
            self.queued_again = self.rec.contains_key("queued");
            return self.set("queued", json!(&m[1]));
        }
        if let Some(m) = RETRY.captures(line) {
            return self.set("retry", json!(m[1].trim()));
        }
        if LAST.is_match(line) {
            self.to_later = true;
            return true;
        }
        if let Some(m) = AFTER.captures(line) {
            let rest = &m[1];
            let named = rest
                .match_indices('"')
                .find_map(|(i, _)| titles.get(&no_dots(&rest[..i])));
            if let Some(id) = named {
                self.needs.push(id.clone());
            }
            return named.is_some();
        }
        if let Some(m) = CONFIRMED.captures(line) {
            let closed = m[1].split('"').count() % 2 == 1;
            if closed {
                self.confirmed.push(m[1].trim().to_string());
            }
            return closed;
        }
        if let Some(m) = PARKED.captures(line) {
            let why = m[2].trim();
            return match why.strip_prefix("cut: ") {
                Some(cut) => self.set("cut", json!({"at": &m[1], "why": cut})),
                None => self.set("parked", json!({"at": &m[1], "why": why})),
            };
        }
        if let Some(m) = DONE.captures(line) {
            let sha = m[1]
                .split(|c: char| !c.is_ascii_alphanumeric())
                .find(|t| is_sha(t));
            let version = VERSION.find(&m[1]).map(|v| v.as_str());
            let mut done = Map::new();
            if let Some(s) = sha {
                done.insert("sha".into(), json!(s));
            }
            if let Some(v) = version {
                done.insert("version".into(), json!(v));
            }
            return !done.is_empty() && self.set("done", Value::Object(done));
        }
        if let Some(m) = NEEDS.captures(line) {
            self.needs.push(m[1].to_string());
            return true;
        }
        if let Some(m) = WAITS.captures(line) {
            self.waits.push(m[1].trim().to_string());
            return true;
        }
        if let Some(m) = VALUABLE.captures(line) {
            return self.set("valuable", json!(m[1].trim()));
        }
        false
    }
}

pub fn from_text<S: BuildHasher>(
    id: &str,
    lane: &str,
    text: &str,
    titles: &HashMap<String, String, S>,
) -> Result<Converted, Error> {
    let title = title_of_text(text);
    if title.is_empty() {
        return Err(Error::Refused(format!("{id}: no bold title")));
    }
    let after = HEAD.replace(text, "").to_string();
    let mut notes = vec![];
    let first = TAG_FIRST.captures(&after);
    let later = if first.is_some() {
        None
    } else {
        TAG.captures(&after)
    };
    let (rest, tag) = match (&first, &later) {
        (Some(c), _) => (
            after[c.get(0).map_or(0, |m| m.end())..].to_string(),
            Some(c),
        ),
        (None, Some(c)) => match c.get(0) {
            Some(whole) => (
                after[..whole.start()]
                    .strip_suffix(' ')
                    .unwrap_or(&after[..whole.start()])
                    .to_string()
                    + &after[whole.end()..],
                Some(c),
            ),
            None => (after.clone(), Some(c)),
        },
        (None, None) => (after.clone(), None),
    };
    let kind = tag.map_or(
        if matches!(lane, "bugs" | "tests") {
            "bug"
        } else {
            "behaviour"
        },
        |c| c.get(2).map_or("", |m| m.as_str()),
    );
    if tag.is_none() {
        notes.push(format!("{id}: no tag, made S · {kind}"));
    }
    let size = tag.map_or("S", |c| c.get(1).map_or("S", |m| m.as_str()));
    let mut f = Fields {
        rec: Map::new(),
        needs: vec![],
        confirmed: vec![],
        waits: vec![],
        to_later: false,
        queued_again: false,
    };
    f.rec.extend([
        ("id".to_string(), json!(id)),
        ("title".into(), json!(title)),
        ("size".into(), json!(size)),
        ("kind".into(), json!(kind)),
        ("lane".into(), json!(lane)),
    ]);
    let mut kept: Vec<&str> = vec![];
    for line in rest.split('\n') {
        let name = NAME.captures(line).map(|c| c[1].to_string());
        f.queued_again = false;
        let Some(name) = name else {
            kept.push(line);
            continue;
        };
        if f.take(line.trim(), titles) {
            continue;
        }
        if !(name == "Queued" && f.queued_again) {
            notes.push(format!("{id}: cannot map the line \"{}\"", line.trim()));
        }
        kept.push(line);
    }
    for (key, got) in [
        ("confirmed", &f.confirmed),
        ("waits", &f.waits),
        ("needs", &f.needs),
    ] {
        if !got.is_empty() {
            f.rec.insert(key.to_string(), json!(got));
        }
    }
    let rel = Pairs::rel_of("queued", lane, id);
    let item = check(&Value::Object(f.rec).to_string(), &rel, lane).map_err(|why| match why {
        Error::Item { why, .. } => Error::Item {
            rel: id.to_string(),
            why,
        },
        other => Error::Refused(format!("{id}: {other}")),
    })?;
    let to_later = f.to_later && item.done.is_none();
    Ok(Converted {
        item,
        md: kept.join("\n").trim().to_string() + "\n",
        later: to_later,
        notes,
    })
}
