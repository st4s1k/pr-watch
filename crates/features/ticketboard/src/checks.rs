//! The checks a story declares in WORK.md (ABC-4766-pricing, 2026-10-13: "the last step of a story often happens
//! outside Jira and GitHub. A DevOps hand edit, a schema registry delete, a topic purge. Today every session writes
//! its own poller for that, and the poller dies with the session"). A line, a bullet or not, anywhere in WORK.md:
//!   Check: AC 5 waits on 404 from https://registry.example/a, https://registry.example/b
//! and the URLs may go on in the lines right under it that hold nothing else (a bullet, backticks, commas). Pure.

#[derive(Clone, Debug, PartialEq)]
pub struct UrlCheck {
    pub what: String,
    pub want: String,
    pub urls: Vec<String>,
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The text of each `https://...` in `line`, and the line without them.
fn urls_in(line: &str) -> (Vec<String>, String) {
    let (mut urls, mut rest) = (Vec::new(), String::new());
    let mut at = 0;
    while at < line.len() {
        let tail = &line[at..];
        let scheme = ["https://", "http://"]
            .iter()
            .find(|s| tail.starts_with(**s));
        let body = scheme.map_or(0, |s| {
            tail[s.len()..]
                .find(|c: char| c.is_whitespace() || ",;<>`'\"()".contains(c))
                .unwrap_or(tail.len() - s.len())
        });
        match scheme.filter(|_| body > 0) {
            Some(s) => {
                urls.push(tail[..s.len() + body].to_string());
                at += s.len() + body;
            }
            None => {
                let c = tail.chars().next().unwrap_or(' ');
                rest.push(c);
                at += c.len_utf8();
            }
        }
    }
    (urls, rest)
}

/// A line that holds URLs and nothing else but bullets, spaces, commas and backticks.
fn only_urls(line: &str) -> bool {
    let (urls, rest) = urls_in(line);
    !urls.is_empty()
        && rest
            .chars()
            .all(|c| "-*,;`".contains(c) || c.is_whitespace())
}

const BLANK: [char; 2] = [' ', '\t'];

/// `text` without its blanks at the start; none when it had none.
fn blanks(text: &str) -> Option<&str> {
    let rest = text.trim_start_matches(BLANK);
    (rest.len() < text.len()).then_some(rest)
}

/// The text after `word` when `text` starts with it, in any case.
fn after_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    text.get(..word.len())
        .filter(|head| head.eq_ignore_ascii_case(word))
        .map(|_| &text[word.len()..])
}

/// The text after "Check:" on a line, bullet or not.
fn after_check(line: &str) -> Option<&str> {
    let mut rest = line.trim_start_matches(BLANK);
    if let Some(item) = rest.strip_prefix(['-', '*']).and_then(blanks) {
        let boxed = ["[ ]", "[x]", "[X]"]
            .iter()
            .find_map(|b| item.strip_prefix(b))
            .and_then(blanks);
        rest = boxed.unwrap_or(item);
    }
    after_word(rest, "check:")
}

/// From `from` on: whether " waits on NNN from" (blanks before each, a word end after) starts here; the code and the
/// text after.
fn waits_at(rest: &str, from: usize) -> Option<(String, &str)> {
    let after = blanks(after_word(blanks(&rest[from..])?, "waits on")?)?;
    let code = after
        .get(..3)
        .filter(|c| c.chars().all(|d| d.is_ascii_digit()))?;
    let tail = after_word(blanks(&after[3..])?, "from")?;
    (!tail.starts_with(is_word)).then(|| (code.to_string(), tail))
}

/// What the check is about, its status code and the text after "from": the first split a regex with a lazy
/// `(.*?)` would find.
fn split_wait(rest: &str) -> Option<(String, String, &str)> {
    let lead = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    let later = (lead..=rest.len())
        .filter(|i| rest.is_char_boundary(*i))
        .find_map(|i| {
            waits_at(rest, i).map(|(code, tail)| (rest[lead..i].to_string(), code, tail))
        });
    later.or_else(|| {
        (0..lead)
            .rev()
            .find_map(|i| waits_at(rest, i).map(|(code, tail)| (String::new(), code, tail)))
    })
}

/// The checks of a WORK.md text: one per "Check:" line that names a status code and a URL.
pub fn checks_of(text: &str) -> Vec<UrlCheck> {
    let lines: Vec<&str> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some((what, want, tail)) = after_check(line).and_then(split_wait) else {
            continue;
        };
        let mut urls = urls_in(tail).0;
        for next in lines[i + 1..].iter().take_while(|l| only_urls(l)) {
            urls.extend(urls_in(next).0);
        }
        let mut unique: Vec<String> = Vec::new();
        for url in urls {
            if !unique.contains(&url) {
                unique.push(url);
            }
        }
        if !unique.is_empty() {
            let what = what.replace(['*', '_', '`'], "");
            let what = if what.trim().is_empty() {
                "WORK.md".to_string()
            } else {
                what.trim().to_string()
            };
            found.push(UrlCheck {
                what,
                want,
                urls: unique,
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_line_gives_its_status_and_its_urls_and_the_lines_under_it() {
        let text = "Check: AC 5 waits on 404 from https://r.example/a, https://r.example/b\n  - https://r.example/b\n  - `https://r.example/c`\nnot a url\n";
        let found = checks_of(text);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].what.as_str(), found[0].want.as_str()),
            ("AC 5", "404")
        );
        assert_eq!(
            found[0].urls,
            [
                "https://r.example/a",
                "https://r.example/b",
                "https://r.example/c"
            ]
        );
    }

    #[test]
    fn a_bullet_and_a_missing_title_and_a_line_with_no_url() {
        let found = checks_of("- [ ] check: waits on 200 from https://x.example/y\nCheck: AC 1 waits on 200 from nowhere\n");
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].what.as_str(), found[0].want.as_str()),
            ("WORK.md", "200")
        );
    }
    const A: &str = "https://registry.example/schemas/invoice/issued/0.1.60";
    const B: &str = "https://registry.example/schemas/invoice/issued/0.1.60/revision";

    fn one(text: &str) -> Vec<(String, String, Vec<String>)> {
        checks_of(text)
            .into_iter()
            .map(|c| (c.what, c.want, c.urls))
            .collect()
    }

    #[test]
    fn a_check_is_a_line_with_its_urls_on_it_or_right_under_it() {
        let plain = (
            String::from("AC 5"),
            String::from("404"),
            vec![A.to_string(), B.to_string()],
        );
        assert_eq!(
            one(&format!("Check: AC 5 waits on 404 from {A}, {B}")),
            std::slice::from_ref(&plain)
        );
        let bullet = format!("- [ ] Check: **AC 5** waits on 404 from `{A}`\n  `{B}`,\n- [ ] then update the status comment");
        assert_eq!(one(&bullet), [plain]);
        // a line with words ends the URLs
        let under =
            format!("Check: AC 2–3 waits on 200 from\n  - {A}\n  - {B}\n- [ ] see {A} for why");
        assert_eq!(
            one(&under),
            [(
                "AC 2–3".into(),
                "200".into(),
                vec![A.to_string(), B.to_string()]
            )]
        );
        assert!(one(&format!(
            "Check: AC 5 waits on 404 from nothing yet\nCheck AC 5 waits for 404 from {A}"
        ))
        .is_empty());
        assert!(one("").is_empty());
    }
}
