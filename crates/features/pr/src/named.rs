use crate::picture::Thread;

const QUOTE: usize = 120;

fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn quoted(line: &str) -> bool {
    line.trim_start().starts_with('>')
}

fn own(text: &str) -> String {
    text.lines()
        .filter(|line| !quoted(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn holds(say: &Thread, part: &str) -> bool {
    let text = plain(&own(&say.body));
    text.match_indices(part).any(|(at, found)| {
        let before = text[..at].chars().next_back();
        let after = text[at + found.len()..].chars().next();
        !before.is_some_and(word_char) && !after.is_some_and(word_char)
    })
}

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

pub struct Comment<'a> {
    at: &'a str,
    text: &'a str,
}

impl<'a> Comment<'a> {
    pub fn of(at: &'a str, text: &'a str) -> Comment<'a> {
        Comment { at, text }
    }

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
