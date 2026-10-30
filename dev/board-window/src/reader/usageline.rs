// The numbers in run-queue.sh usage's second line (the window, the week, the pace and the gate's times), read from the
// line the window keeps (state/.progress-usage). The twin of the line's regexes in devboard/hooks/reader/usage.ts.
use super::number;
use serde_json::{json, Map, Value};

/// The digits (and a dot) just before `at`
fn number_before(text: &str, at: usize) -> Option<f64> {
    let head = &text[..at];
    let start = head
        .rfind(|c: char| !c.is_ascii_digit() && c != '.')
        .map_or(0, |i| i + 1);
    head[start..].parse().ok()
}

/// The text of "(…)" right after `at`, when one follows
fn bracket_after(text: &str, at: usize) -> Option<&str> {
    let rest = text[at..].strip_prefix(" (")?;
    Some(&rest[..rest.find(')')?])
}

/// The "Tue 09:00" after `words` (the gate's times), empty when none
fn time_after(line: &str, words: &str) -> String {
    let Some(at) = line.find(&format!("{words} ")) else {
        return String::new();
    };
    let mut next = line[at + words.len() + 1..].split_whitespace();
    match (next.next(), next.next()) {
        (Some(day), Some(hm)) if hm.len() >= 5 && hm.as_bytes()[2] == b':' => {
            format!("{day} {}", &hm[..5])
        }
        _ => String::new(),
    }
}

/// "calendar 40 %, 3 points ahead": the calendar's % and how far ahead or behind
fn calendar(line: &str) -> Option<(f64, String)> {
    let rest = &line[line.find("calendar ")? + 9..];
    let (n, rest) = rest.split_once(" %, ")?;
    let pace = if rest.starts_with("on pace") {
        "on pace".to_string()
    } else {
        let mut w = rest.split_whitespace();
        let (n, unit, how) = (w.next()?, w.next()?, w.next()?);
        let how = if how == "to" {
            "to spare"
        } else {
            how.trim_end_matches(|c: char| !c.is_alphabetic())
        };
        format!("{n} {unit} {how}")
    };
    Some((n.parse().ok()?, pace))
}

/// The fields the line gives, none when it has no window and week
pub fn fields(line: &str) -> Option<Map<String, Value>> {
    let w = line.find(" % of this 5 h window")?;
    let after = w + " % of this 5 h window".len();
    let k = after + line[after..].find(" % of the week")?;
    let end = k + " % of the week".len();
    let mut m = Map::new();
    m.insert("window".into(), number(number_before(line, w)?));
    m.insert(
        "window_resets".into(),
        json!(bracket_after(line, after)
            .unwrap_or("")
            .replace("resets ", "")),
    );
    m.insert("week".into(), number(number_before(line, k)?));
    m.insert(
        "week_resets".into(),
        json!(bracket_after(line, end)
            .and_then(|t| t.strip_prefix("resets "))
            .unwrap_or("")),
    );
    let (cal, pace) = match calendar(line) {
        Some((n, pace)) => (number(n), pace),
        None => (Value::Null, String::new()),
    };
    m.insert("calendar".into(), cal);
    m.insert("pace".into(), json!(pace));
    m.insert(
        "gate_back".into(),
        json!(time_after(line, "on pace again about")),
    );
    m.insert(
        "gate_opens".into(),
        json!(time_after(line, "no pause from")),
    );
    m.insert("gate_free".into(), json!(line.contains("no pause now")));
    m.insert("estimated".into(), json!(line.contains('≈')));
    let tenths = line.find(" % with this Mac's use since it reached");
    if let Some(n) = tenths.and_then(|at| number_before(line, at)) {
        m.insert("week_used".into(), json!(n));
    }
    Some(m)
}
