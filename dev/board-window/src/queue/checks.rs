// What queue-add and inbox-take say about an item's text before they write it (the twins of queuefile.ts and of what queueadd.ts was):
// a bullet before the title dropped, why a text cannot be an item, whether it needs the maintainer's yes, its Queued line,
// the error record an error item names, and the line that says the place. Pure: no file is read. The words of each refusal
// are the ones node said.
use regex::Regex;
use std::sync::LazyLock;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

pub(crate) static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"\*\((S|M|L|XL) · ([a-z-]+)\)\*"));
static QUEUED: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^\s*Queued:\s*([0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2})"));
static BOLD_FIRST: LazyLock<Regex> = LazyLock::new(|| re(r"^\*\*(.*?\S)\*\*"));
static BOLD_BLOCK: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:[0-9]+\.|-) \*\*(.*?\S)\*\*"));
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| re(r"^[0-9]+\. "));
static UNPRINTABLE: LazyLock<Regex> = LazyLock::new(|| re(r"[\p{Cc}\p{Cf}\p{Co}\p{Cn}\p{Zl}\p{Zp}\p{Zs}]")); // str.isprintable() says no (but a space)

/// The text without the white space and byte-order marks at its ends (JavaScript's trim)
pub fn trimmed(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// The first `n` characters of `text`, as Python's [:n] counts them
pub fn cut(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

/// The text with the "- " before its bold title dropped (an inbox item that began "- **", as a queue line does)
pub fn unbulleted(text: &str) -> String {
    let rest = text.trim_start();
    match rest.strip_prefix("- ").filter(|r| r.starts_with("**")) {
        Some(r) => format!("{}{r}", &text[..text.len() - rest.len()]),
        None => text.to_string(),
    }
}

/// The item's tag as (size, kind), none without one
pub fn tag_of(text: &str) -> Option<(String, String)> {
    TAG.captures(text).map(|c| (c[1].to_string(), c[2].to_string()))
}

/// Whether the text has a Queued line with a real time
pub fn has_queued(text: &str) -> bool {
    QUEUED.captures(text).is_some_and(|c| format!("{}:00", c[1].replace(' ', "T")).parse::<jiff::civil::DateTime>().is_ok())
}

/// The item's bold title, its words on one line; "" when it does not begin with one that closes
pub fn title(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    BOLD_FIRST.captures(&one).map_or(String::new(), |c| c[1].to_string())
}

/// The bold title of an item the runner reads, one that runs onto its next lines too; "" when it never closes
pub(crate) fn readable(text: &str) -> String {
    let un = unbulleted(trimmed(text));
    let mut lines = un.trim_end_matches('\n').split('\n');
    let first = format!("0. {}", lines.next().unwrap_or(""));
    let block = std::iter::once(first.trim().to_string()).chain(lines.map(|l| l.trim().to_string())).collect::<Vec<_>>().join(" ");
    BOLD_BLOCK.captures(&block).map_or(String::new(), |c| c[1].to_string())
}

/// Why a text cannot be an item (its bold title is not first, no number), or none
pub fn unreadable(text: &str) -> Option<String> {
    let un = unbulleted(text);
    let first = un.trim_start().split('\n').next().unwrap_or("");
    if NUMBERED.is_match(first) {
        return Some(format!("its first line starts with a number; begin it with its bold title (**...**): {}", cut(first, 60)));
    }
    if !first.starts_with("**") {
        return Some(format!("its first line does not begin with its bold title (**...**): {}", cut(first, 60)));
    }
    readable(text).is_empty().then(|| format!("its bold title has no closing **: {}", cut(first, 60)))
}

/// True for an item that changes what the maintainer sees or what runs by itself (not a bug, a refactor or a move-out) and has no
/// Confirmed line
pub fn unconfirmed(text: &str) -> bool {
    let Some((_, kind)) = tag_of(text) else { return false };
    if kind == "bug" || kind == "refactor" || unbulleted(text).trim_start().starts_with("**Move-out:") {
        return false;
    }
    !text.contains("Confirmed:")
}

/// An item the errors triage queues (error-<id>) names its error record, so a commit or a removal that names it ends the record's
/// Errors line whatever the title becomes
pub fn with_record(name: &str, text: &str) -> String {
    let Some(id) = name.strip_prefix("error-").filter(|id| !id.is_empty() && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))) else {
        return text.to_string();
    };
    if re(&format!("(?:^|[^0-9a-f]){id}(?:[^0-9a-f]|$)")).is_match(text) {
        return text.to_string();
    }
    format!("{text}\nError record: {id}.")
}

/// Whether a refactor item names its gain as a number
pub fn has_gain(text: &str) -> bool {
    static GAIN: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^\s*Gain:[^\n]*[0-9]"));
    GAIN.is_match(text)
}

/// A text as Python's repr prints it: single quotes (double ones when it holds a ' and no "), a backslash, its quote, the line
/// ends and what does not print escaped
pub fn py_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    for ch in text.chars() {
        let c = ch as u32;
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ if ch == quote => {
                out.push('\\');
                out.push(ch);
            }
            _ if ch != ' ' && UNPRINTABLE.is_match(ch.encode_utf8(&mut [0; 4])) => {
                out.push_str(&if c < 0x100 { format!("\\x{c:02x}") } else if c < 0x10000 { format!("\\u{c:04x}") } else { format!("\\U{c:08x}") });
            }
            _ => out.push(ch),
        }
    }
    format!("{quote}{out}{quote}")
}

/// "<noun>place N of M: after '<title>', before '<title>'" for the place `place` (1 for the top) among the list's `titles`
/// (without the new item)
pub fn place_line(noun: &str, place: usize, titles: &[String]) -> String {
    let before = if place > 1 { titles[place - 2].as_str() } else { "(top)" };
    let after = if place <= titles.len() { titles[place - 1].as_str() } else { "(end)" };
    format!("{noun}place {place} of {}: after {}, before {}", titles.len() + 1, py_repr(before), py_repr(after))
}
