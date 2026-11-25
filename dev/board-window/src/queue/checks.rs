// What queue-add says about an item's text before they write it (the twins of queuefile.ts and of what queueadd.ts was):
// a bullet before the title dropped, why a text cannot be an item, whether it needs the maintainer's yes, its Queued line,
// the error record an error item names, and the line that says the place. Pure: no file is read. The words of each refusal
// are the ones node said.
use regex::Regex;
use std::sync::LazyLock;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

pub(crate) static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"\*\((S|M|L|XL) · ([a-z-]+)\)\*"));
static QUEUED: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?m)^\s*Queued:\s*([0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2})"));
static BOLD_FIRST: LazyLock<Regex> = LazyLock::new(|| re(r"^\*\*(.*?\S)\*\*"));
static BOLD_BLOCK: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:[0-9]+\.|-) \*\*(.*?\S)\*\*"));
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| re(r"^[0-9]+\. "));
static UNPRINTABLE: LazyLock<Regex> =
    LazyLock::new(|| re(r"[\p{Cc}\p{Cf}\p{Co}\p{Cn}\p{Zl}\p{Zp}\p{Zs}]")); // str.isprintable() says no (but a space)

/// The checks of an item's text
pub struct Checks;

impl Checks {
    /// The text without the white space and byte-order marks at its ends (JavaScript's trim)
    pub fn trimmed(text: &str) -> &str {
        text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
    }

    /// The first `n` characters of `text`, as Python's [:n] counts them
    pub fn cut(text: &str, n: usize) -> String {
        text.chars().take(n).collect()
    }

    /// The text with the "- " before its bold title dropped (as a queue line does)
    pub fn unbulleted(text: &str) -> String {
        let rest = text.trim_start();
        match rest.strip_prefix("- ").filter(|r| r.starts_with("**")) {
            Some(r) => format!("{}{r}", &text[..text.len() - rest.len()]),
            None => text.to_string(),
        }
    }

    /// The item's tag as (size, kind), none without one
    pub fn tag_of(text: &str) -> Option<(String, String)> {
        TAG.captures(text)
            .map(|c| (c[1].to_string(), c[2].to_string()))
    }

    /// Whether the text has a Queued line with a real time
    pub fn has_queued(text: &str) -> bool {
        QUEUED.captures(text).is_some_and(|c| {
            format!("{}:00", c[1].replace(' ', "T"))
                .parse::<jiff::civil::DateTime>()
                .is_ok()
        })
    }

    /// The item's bold title, its words on one line; "" when it does not begin with one that closes
    pub fn title(text: &str) -> String {
        let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
        BOLD_FIRST
            .captures(&one)
            .map_or(String::new(), |c| c[1].to_string())
    }

    /// The bold title of an item the runner reads, one that runs onto its next lines too; "" when it never closes
    pub(crate) fn readable(text: &str) -> String {
        let un = Checks::unbulleted(Checks::trimmed(text));
        let mut lines = un.trim_end_matches('\n').split('\n');
        let first = format!("0. {}", lines.next().unwrap_or(""));
        let block = std::iter::once(first.trim().to_string())
            .chain(lines.map(|l| l.trim().to_string()))
            .collect::<Vec<_>>()
            .join(" ");
        BOLD_BLOCK
            .captures(&block)
            .map_or(String::new(), |c| c[1].to_string())
    }

    /// Why a text cannot be an item (its bold title is not first, no number), or none
    pub fn unreadable(text: &str) -> Option<String> {
        let un = Checks::unbulleted(text);
        let first = un.trim_start().split('\n').next().unwrap_or("");
        if NUMBERED.is_match(first) {
            return Some(format!(
                "its first line starts with a number; begin it with its bold title (**...**): {}",
                Checks::cut(first, 60)
            ));
        }
        if !first.starts_with("**") {
            return Some(format!(
                "its first line does not begin with its bold title (**...**): {}",
                Checks::cut(first, 60)
            ));
        }
        Checks::readable(text).is_empty().then(|| {
            format!(
                "its bold title has no closing **: {}",
                Checks::cut(first, 60)
            )
        })
    }

    /// The refusal line when a time of the Confirmed line is later than `clock` ("YYYY-MM-DD HH:MM"), None when none is. A time
    /// written by guess is the mistake (the dev chat, 2026-11-12); the clock decides
    pub fn confirmed_ahead(text: &str, clock: &str) -> Option<String> {
        static TIME: LazyLock<Regex> =
            LazyLock::new(|| re(r"[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}"));
        let line = text
            .lines()
            .find(|l| l.trim_start().starts_with("Confirmed:"))?;
        let said = TIME
            .find_iter(line)
            .map(|m| m.as_str())
            .filter(|t| *t > clock)
            .max()?;
        let short = |t: &str| {
            if t[..10] == clock[..10] {
                t[11..].to_string()
            } else {
                t.to_string()
            }
        };
        Some(format!(
            "Confirmed says {}, and it is {}. Run date first and write that time.",
            short(said),
            short(clock)
        ))
    }

    /// True for an item that changes what the maintainer sees or what runs by itself (not a bug, a refactor or a move-out) and has no
    /// Confirmed line
    pub fn unconfirmed(text: &str) -> bool {
        let Some((_, kind)) = Checks::tag_of(text) else {
            return false;
        };
        if kind == "bug"
            || kind == "refactor"
            || Checks::unbulleted(text)
                .trim_start()
                .starts_with("**Move-out:")
        {
            return false;
        }
        !text.contains("Confirmed:")
    }

    /// The "Follows: DECISIONS <commit or title>" of an item: what follows DECISIONS, None with no such line. A bug, a refactor or a
    /// move-out is a fix with no choice in it and needs none (the maintainer, 2026-11-09: "Yes, queue the check")
    pub fn follows_of(text: &str) -> Option<String> {
        static FOLLOWS: LazyLock<Regex> =
            LazyLock::new(|| re(r"(?m)^\s*Follows:\s*DECISIONS\s+(\S[^\n]*)"));
        let caps = FOLLOWS.captures(text)?;
        let got = caps[1]
            .trim()
            .trim_matches(|c| matches!(c, '"' | '\'' | '`' | '.'))
            .trim();
        (!got.is_empty()).then(|| got.to_string())
    }

    /// Whether the item needs a Follows line: not a bug, a refactor or a move-out
    pub fn needs_follows(text: &str) -> bool {
        let Some((_, kind)) = Checks::tag_of(text) else {
            return false;
        };
        kind != "bug"
            && kind != "refactor"
            && !Checks::unbulleted(text)
                .trim_start()
                .starts_with("**Move-out:")
    }

    /// A commit name: 7 to 40 hex digits
    pub fn is_sha(word: &str) -> bool {
        (7..=40).contains(&word.len()) && word.chars().all(|c| c.is_ascii_hexdigit())
    }

    /// Whether a line of DECISIONS.md starts with `title` in bold (its index line links the title: `- **[title](decisions/name.md)**`)
    pub fn decisions_has_title(decisions: &str, title: &str) -> bool {
        let bold = format!("**{title}");
        let linked = format!("**[{title}");
        decisions.lines().any(|l| {
            let l = l.trim_start().trim_start_matches("- ");
            l.starts_with(&bold) || l.starts_with(&linked)
        })
    }

    /// An item the errors triage queues (error-<id>) names its error record, so a commit or a removal that names it ends the record's
    /// Errors line whatever the title becomes
    pub fn with_record(name: &str, text: &str) -> String {
        let Some(id) = name
            .strip_prefix("error-")
            .filter(|id| !id.is_empty() && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
        else {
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
        let quote = if text.contains('\'') && !text.contains('"') {
            '"'
        } else {
            '\''
        };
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
                    out.push_str(&if c < 0x100 {
                        format!("\\x{c:02x}")
                    } else if c < 0x10000 {
                        format!("\\u{c:04x}")
                    } else {
                        format!("\\U{c:08x}")
                    });
                }
                _ => out.push(ch),
            }
        }
        format!("{quote}{out}{quote}")
    }

    /// "<noun>place N of M: after '<title>', before '<title>'" for the place `place` (1 for the top) among the list's `titles`
    /// (without the new item)
    pub fn place_line(noun: &str, place: usize, titles: &[String]) -> String {
        let before = if place > 1 {
            titles[place - 2].as_str()
        } else {
            "(top)"
        };
        let after = if place <= titles.len() {
            titles[place - 1].as_str()
        } else {
            "(end)"
        };
        format!(
            "{noun}place {place} of {}: after {}, before {}",
            titles.len() + 1,
            Checks::py_repr(before),
            Checks::py_repr(after)
        )
    }
}
