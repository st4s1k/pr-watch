use crate::chattext::{Block, Span};
pub use prw_answers::chat::ChatLinks;

pub trait ChatLinksUi {
    fn blocks(&self, blocks: &mut [Block]);
    fn spans(&self, spans: Vec<Span>) -> Vec<Span>;
}

impl ChatLinksUi for ChatLinks {
    fn blocks(&self, blocks: &mut [Block]) {
        Linker(self).blocks(blocks);
    }

    fn spans(&self, spans: Vec<Span>) -> Vec<Span> {
        Linker(self).spans(spans)
    }
}

struct Linker<'a>(&'a ChatLinks);

impl Linker<'_> {
    fn blocks(&self, blocks: &mut [Block]) {
        for block in blocks {
            match block {
                Block::Heading(_, line) => self.line(line),
                Block::Bullets(lines)
                | Block::Numbered(_, lines)
                | Block::Quote(lines)
                | Block::Paragraph(lines) => self.lines(lines),
                Block::Table(head, rows) => {
                    self.lines(head);
                    for row in rows {
                        self.lines(row);
                    }
                }
                Block::Code(_) => {}
            }
        }
    }

    fn lines(&self, lines: &mut [Vec<Span>]) {
        for line in lines {
            self.line(line);
        }
    }

    fn line(&self, line: &mut Vec<Span>) {
        *line = self.spans(std::mem::take(line));
    }

    fn spans(&self, spans: Vec<Span>) -> Vec<Span> {
        let mut out = Vec::with_capacity(spans.len());
        for span in spans {
            if span.code || span.link.is_some() {
                out.push(span);
            } else {
                self.split(&span, &mut out);
            }
        }
        out
    }

    fn split(&self, span: &Span, out: &mut Vec<Span>) {
        let piece = |text: &str, link: Option<String>| Span {
            text: text.to_string(),
            link,
            ..span.clone()
        };
        let text = span.text.as_str();
        let (mut from, mut at) = (0, 0);
        let mut before = None;
        while let Some(next) = text[at..].chars().next() {
            let starts = !before.is_some_and(Self::joins);
            if let Some((length, address)) = starts.then(|| self.found(&text[at..])).flatten() {
                if from < at {
                    out.push(piece(&text[from..at], None));
                }
                out.push(piece(&text[at..at + length], Some(address)));
                before = text[at..at + length].chars().last();
                at += length;
                from = at;
            } else {
                before = Some(next);
                at += next.len_utf8();
            }
        }
        if from < text.len() {
            out.push(piece(&text[from..], None));
        }
    }

    fn joins(c: char) -> bool {
        c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | '.' | '#')
    }

    fn ends_word(rest: &str) -> bool {
        !rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '-'))
    }

    fn found(&self, rest: &str) -> Option<(usize, String)> {
        Self::address(rest)
            .or_else(|| Self::path(rest))
            .or_else(|| self.key(rest))
            .or_else(|| self.pull(rest))
    }

    fn address(rest: &str) -> Option<(usize, String)> {
        let scheme = ["https://", "http://"]
            .into_iter()
            .find(|scheme| rest.starts_with(scheme))?;
        Self::trimmed(rest, scheme.len())
    }

    fn path(rest: &str) -> Option<(usize, String)> {
        let start = ["~/", "/"]
            .into_iter()
            .find(|start| rest.starts_with(start))?;
        Self::trimmed(rest, start.len())
    }

    fn trimmed(rest: &str, least: usize) -> Option<(usize, String)> {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let mut address = &rest[..end];
        while let Some(last) = address.chars().last() {
            let trails = ".,;:!?".contains(last) || (last == ')' && !address.contains('('));
            if !trails {
                break;
            }
            address = &address[..address.len() - 1];
        }
        (address.len() > least).then(|| (address.len(), address.to_string()))
    }

    fn digits(rest: &str) -> Option<&str> {
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        (end > 0 && Self::ends_word(&rest[end..])).then(|| &rest[..end])
    }

    fn key(&self, rest: &str) -> Option<(usize, String)> {
        if self.0.jira.is_empty() || !rest.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        let (project, after) = rest.split_once('-')?;
        let named = project.len() > 1
            && project
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        let known = named && self.0.projects.iter().any(|one| one == project);
        let number = Self::digits(after).filter(|_| known)?;
        let length = project.len() + 1 + number.len();
        Some((
            length,
            format!("{}/browse/{}", self.0.jira, &rest[..length]),
        ))
    }

    fn pull(&self, rest: &str) -> Option<(usize, String)> {
        let (name, after) = rest.split_once('#')?;
        let url = self.0.repos.get(name)?;
        let number = Self::digits(after)?;
        Some((
            name.len() + 1 + number.len(),
            format!("{url}/pull/{number}"),
        ))
    }
}
