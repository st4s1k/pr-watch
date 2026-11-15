//! Which teammate's say a comment of yours in the PR's conversation answers: only the one it names, by its link, its
//! quote (GitHub's "> " of that say's text, whole or a part of it) or an @login of its author (then that author's latest
//! say before yours), in that order. A comment that names nothing answers only the latest say before it; one that names
//! only what is no say before it answers none. A quote or a link inside someone else's quote, and an @ in code, name
//! nothing. A say is a `Thread` of kind "conversation" or "review": its body is the say.
use crate::picture::Thread;

/// The characters of a say's line that a reply quotes, cut at a word.
const QUOTE: usize = 120;

/// Text as compared: each run of white space one space.
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn quoted(line: &str) -> bool {
    line.trim_start().starts_with('>')
}

/// A comment's own words: its lines outside its quotes.
fn own(text: &str) -> String {
    text.lines()
        .filter(|line| !quoted(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The say's own words have `part` as whole words: a say that only quoted it does not.
fn holds(say: &Thread, part: &str) -> bool {
    let text = plain(&own(&say.body));
    text.match_indices(part).any(|(at, found)| {
        let before = text[..at].chars().next_back();
        let after = text[at + found.len()..].chars().next();
        !before.is_some_and(word_char) && !after.is_some_and(word_char)
    })
}

/// The first line of a reply this program posted: `> [lena](<link>):`.
fn posted_line(line: &str) -> bool {
    line.strip_prefix("> [")
        .and_then(|rest| rest.split_once("]("))
        .is_some_and(|(who, rest)| {
            !who.is_empty()
                && rest.split_once("):").is_some_and(|(link, _)| {
                    !link.is_empty() && !link.contains(char::is_whitespace)
                })
        })
}

/// The text without its code: fenced blocks and `inline` spans.
fn without_code(text: &str) -> String {
    let mut out = String::new();
    let mut fence: Option<&str> = None;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        match fence {
            Some(mark) if trimmed.starts_with(mark) => fence = None,
            Some(_) => {}
            None => match ["```", "~~~"]
                .iter()
                .find(|mark| trimmed.starts_with(**mark))
            {
                Some(mark) => fence = Some(mark),
                None => out.push_str(&inline_free(line)),
            },
        }
    }
    out
}

fn inline_free(line: &str) -> String {
    line.split('`')
        .enumerate()
        .filter(|(n, _)| n % 2 == 0)
        .map(|(_, part)| part)
        .collect::<Vec<_>>()
        .join(" ")
}

fn latest<'a>(says: impl Iterator<Item = &'a Thread>) -> Option<&'a Thread> {
    says.max_by(|a, b| a.at.cmp(&b.at))
}

/// The say's line a reply quotes: its first that is no quote of its own nor a code fence, cut after a word within
/// `QUOTE` characters with "…" (a line with no space there stays whole); "" for none.
fn quotable(text: &str) -> String {
    let first = text
        .lines()
        .map(str::trim)
        .find(|line| {
            !line.is_empty()
                && !["> ", ">", "```", "~~~"]
                    .iter()
                    .any(|m| line.starts_with(m))
        })
        .unwrap_or("");
    let cut: String = first.chars().take(QUOTE + 1).collect();
    if first.chars().count() <= QUOTE || !cut.contains(' ') {
        return first.to_string();
    }
    format!(
        "{}…",
        cut.rsplit_once(' ')
            .map_or(cut.as_str(), |(head, _)| head)
            .trim_end()
    )
}

/// A comment of yours in the PR's conversation: when it was posted and its text.
pub struct Comment<'a> {
    at: &'a str,
    text: &'a str,
}

impl<'a> Comment<'a> {
    pub fn of(at: &'a str, text: &'a str) -> Comment<'a> {
        Comment { at, text }
    }

    /// The ids of the says a comment of yours (its time and text) answers, of those said before it.
    pub fn answers(&self, says: &[Thread]) -> Vec<String> {
        let before: Vec<&Thread> = says
            .iter()
            .filter(|say| say.at.as_str() < self.at)
            .collect();
        let (quotes, mentions) = (self.quotes(), self.mentioned());
        let by_link: Vec<&Thread> = before
            .iter()
            .copied()
            .filter(|say| self.links(say))
            .collect();
        let by_quote: Vec<&Thread> = quotes
            .iter()
            .filter_map(|part| latest(before.iter().copied().filter(|say| holds(say, part))))
            .collect();
        let by_login: Vec<&Thread> = mentions
            .iter()
            .filter_map(|login| {
                latest(
                    before
                        .iter()
                        .copied()
                        .filter(|say| say.by.to_lowercase() == *login),
                )
            })
            .collect();
        let found = [by_link, by_quote, by_login]
            .into_iter()
            .find(|way| !way.is_empty());
        let found = match found {
            Some(found) => found,
            None if quotes.is_empty() && mentions.is_empty() => {
                latest(before.iter().copied()).into_iter().collect()
            }
            None => Vec::new(),
        };
        found.into_iter().map(|say| say.id.clone()).collect()
    }

    /// The lines a comment quotes once (a quote in a quote is someone else's), each plain, a cut's "…" dropped.
    fn quotes(&self) -> Vec<String> {
        self.text
            .lines()
            .filter_map(|line| {
                let rest = line.trim_start().strip_prefix('>')?;
                if rest.trim_start().starts_with('>') {
                    return None;
                }
                let rest = rest.strip_prefix(' ').unwrap_or(rest);
                Some(plain(rest).trim_end_matches('…').trim().to_string())
                    .filter(|part| !part.is_empty())
            })
            .collect()
    }

    /// The text links the say: its URL's anchor, in its own words or in the first line of a reply posted here.
    fn links(&self, say: &Thread) -> bool {
        let Some((_, anchor)) = say.url.split_once('#') else {
            return false;
        };
        let mark = format!("#{anchor}");
        self.text
            .lines()
            .filter(|line| !quoted(line) || posted_line(line))
            .any(|line| {
                line.match_indices(&mark).any(|(at, found)| {
                    !line[at + found.len()..].starts_with(|c: char| c.is_ascii_digit())
                })
            })
    }

    /// The logins a comment @mentions in its own words, out of its code, in lower case.
    fn mentioned(&self) -> Vec<String> {
        let text = without_code(&own(self.text));
        let mut found = Vec::new();
        let chars: Vec<char> = text.chars().collect();
        for (at, c) in chars.iter().enumerate() {
            let before = at.checked_sub(1).map(|n| chars[n]);
            if *c != '@' || before.is_some_and(|b| word_char(b) || "@/.-".contains(b)) {
                continue;
            }
            let login: String = chars[at + 1..]
                .iter()
                .take_while(|c| word_char(**c) || **c == '-')
                .collect();
            if login.chars().next().is_some_and(char::is_alphanumeric) {
                found.push(login.to_lowercase());
            }
        }
        found
    }

    /// What is posted as the reply to the say: in the conversation (a thread with a kind), the draft after a quote of the
    /// say that links it, `> [lena](<link>): Rename the flag…`, unless the draft links it already; a line comment's as it is.
    pub fn quoting(say: &Thread, reply: &str) -> String {
        if say.kind.is_empty() || Comment::of("", reply).links(say) {
            return reply.to_string();
        }
        let line = quotable(&say.body);
        let who = if say.url.is_empty() {
            String::new()
        } else {
            format!("[{}]({})", say.by, say.url)
        };
        let named = match (who.is_empty(), line.is_empty()) {
            (false, false) => format!("> {who}: {line}"),
            (true, false) => format!("> {line}"),
            (false, true) => who,
            (true, true) => String::new(),
        };
        if named.is_empty() {
            reply.to_string()
        } else {
            format!("{named}\n\n{reply}")
        }
    }
}

#[cfg(test)]
#[path = "tests/named.rs"]
mod tests;
