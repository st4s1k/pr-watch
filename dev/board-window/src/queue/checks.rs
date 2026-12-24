use regex::Regex;
use std::fmt::Write as _;
use std::sync::LazyLock;

pub(crate) static TAG: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"\*\((S|M|L|XL) · ([a-z-]+)\)\*"));
static QUEUED: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(r"(?m)^\s*Queued:\s*([0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2})")
});
static BOLD_FIRST: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^\*\*(.*?\S)\*\*"));
static BOLD_BLOCK: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^(?:[0-9]+\.|-) \*\*(.*?\S)\*\*"));
static NUMBERED: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"^[0-9]+\. "));
static UNPRINTABLE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"[\p{Cc}\p{Cf}\p{Co}\p{Cn}\p{Zl}\p{Zp}\p{Zs}]"));

pub struct Checks;

impl Checks {
    pub fn trimmed(text: &str) -> &str {
        text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
    }

    pub fn cut(text: &str, n: usize) -> String {
        text.chars().take(n).collect()
    }

    pub fn unbulleted(text: &str) -> String {
        let rest = text.trim_start();
        match rest.strip_prefix("- ").filter(|r| r.starts_with("**")) {
            Some(r) => format!("{}{r}", &text[..text.len() - rest.len()]),
            None => text.to_string(),
        }
    }

    pub fn tag_of(text: &str) -> Option<(String, String)> {
        TAG.captures(text)
            .map(|c| (c[1].to_string(), c[2].to_string()))
    }

    pub fn has_queued(text: &str) -> bool {
        QUEUED.captures(text).is_some_and(|c| {
            format!("{}:00", c[1].replace(' ', "T"))
                .parse::<jiff::civil::DateTime>()
                .is_ok()
        })
    }

    pub fn title(text: &str) -> String {
        let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
        BOLD_FIRST
            .captures(&one)
            .map_or(String::new(), |c| c[1].to_string())
    }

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

    pub fn confirmed_ahead(text: &str, clock: &str) -> Option<String> {
        static TIME: LazyLock<&'static Regex> =
            LazyLock::new(|| lazy_regex::regex!(r"[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}"));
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

    pub fn follows_of(text: &str) -> Option<String> {
        static FOLLOWS: LazyLock<&'static Regex> =
            LazyLock::new(|| lazy_regex::regex!(r"(?m)^\s*Follows:\s*DECISIONS\s+(\S[^\n]*)"));
        let caps = FOLLOWS.captures(text)?;
        let got = caps[1].trim();
        (!got
            .trim_matches(|c| matches!(c, '"' | '\'' | '`' | '.'))
            .is_empty())
        .then(|| got.to_string())
    }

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

    pub fn is_sha(word: &str) -> bool {
        (7..=40).contains(&word.len()) && word.chars().all(|c| c.is_ascii_hexdigit())
    }

    pub fn decisions_has_title(decisions: &str, title: &str) -> bool {
        let quotes = |c: char| matches!(c, '"' | '\'' | '`');
        let lead = title.trim_start_matches(quotes);
        let whole = title.trim_matches(|c| quotes(c) || c == '.').trim();
        let bold = format!("**{whole}");
        let linked = format!("**[{whole}");
        decisions.lines().any(|l| {
            let l = l.trim_start().trim_start_matches("- ");
            if l.starts_with(&bold) || l.starts_with(&linked) {
                return true;
            }
            let entry = l.strip_prefix("**[").or_else(|| l.strip_prefix("**"));
            let entry = entry
                .and_then(|e| e.split_once("](").or_else(|| e.split_once("**")))
                .map(|(t, _)| t.trim_end_matches('.'));
            entry.is_some_and(|t| !t.is_empty() && lead.starts_with(t))
        })
    }

    pub fn with_record(name: &str, text: &str) -> String {
        let Some(id) = name
            .strip_prefix("error-")
            .filter(|id| !id.is_empty() && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
        else {
            return text.to_string();
        };
        if Regex::new(&format!("(?:^|[^0-9a-f]){id}(?:[^0-9a-f]|$)"))
            .is_ok_and(|re| re.is_match(text))
        {
            return text.to_string();
        }
        format!("{text}\nError record: {id}.")
    }

    pub fn has_gain(text: &str) -> bool {
        lazy_regex::regex!(r"(?m)^\s*Gain:[^\n]*[0-9]").is_match(text)
    }

    pub fn has_file_line(text: &str) -> bool {
        lazy_regex::regex!(
            r"(?:^|[\s(`\[])(?:[A-Za-z0-9_.-]+/)*[A-Za-z0-9_.-]+\.[A-Za-z0-9]+:[0-9]+"
        )
        .is_match(text)
    }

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
                    let _ = if c < 0x100 {
                        write!(out, "\\x{c:02x}")
                    } else if c < 0x10000 {
                        write!(out, "\\u{c:04x}")
                    } else {
                        write!(out, "\\U{c:08x}")
                    };
                }
                _ => out.push(ch),
            }
        }
        format!("{quote}{out}{quote}")
    }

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
