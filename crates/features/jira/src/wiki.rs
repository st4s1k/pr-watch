use std::fs;

use prw_types::failure::{usage, Failure};

pub(crate) struct Wiki<'a> {
    text: &'a str,
}

impl<'a> Wiki<'a> {
    pub(crate) fn of(text: &'a str) -> Self {
        Self { text }
    }

    pub(crate) fn read(file: &str) -> Result<String, Failure> {
        let text = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
        match Wiki::of(&text).found() {
            Some(line) => Err(usage(line)),
            None => Ok(text),
        }
    }

    pub(crate) fn found(&self) -> Option<String> {
        let lines: Vec<&str> = self.text.lines().collect();
        let mut fenced = false;
        for (at, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                fenced = !fenced;
                continue;
            }
            if fenced {
                continue;
            }
            let next = lines.get(at + 1).copied().unwrap_or_default();
            if let Some(instead) = Self::instead(line, next) {
                return Some(format!("line {}: \"{}\" {instead}", at + 1, line.trim()));
            }
        }
        None
    }

    fn instead(line: &str, next: &str) -> Option<String> {
        let trimmed = line.trim();
        if let Some(item) = trimmed.strip_prefix("# ") {
            return next.starts_with("# ").then(|| {
                format!(
                    "is a Jira wiki list. Markdown writes it as \"1. {}\".",
                    item.trim()
                )
            });
        }
        if let Some(title) = Self::heading(trimmed) {
            return Some(format!(
                "is a Jira wiki heading. Markdown writes it as \"## {title}\"."
            ));
        }
        if trimmed.starts_with("||") {
            return Some(
                "is a Jira wiki table row. Markdown writes it as \"| a | b |\" under a \"| --- | --- |\" line."
                    .into(),
            );
        }
        if ["{code}", "{code:", "{noformat}", "{quote}"]
            .iter()
            .any(|mark| trimmed.starts_with(mark))
        {
            return Some(
                "is a Jira wiki block. Markdown writes it as a fence of three backticks, or a \"> \" quote."
                    .into(),
            );
        }
        let bare = Self::outside_code(trimmed);
        if let Some(span) = Self::between(&bare, "{{", "}}") {
            return Some(format!(
                "is Jira wiki code. Markdown writes it as \"`{span}`\"."
            ));
        }
        Self::link(&bare)
    }

    fn heading(line: &str) -> Option<&str> {
        let rest = line.strip_prefix('h')?;
        let (level, title) = rest.split_once(". ")?;
        matches!(level, "1" | "2" | "3" | "4" | "5" | "6").then(|| title.trim())
    }

    fn outside_code(line: &str) -> String {
        line.split('`')
            .enumerate()
            .filter(|(at, _)| at % 2 == 0)
            .map(|(_, part)| part)
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn between<'b>(line: &'b str, open: &str, close: &str) -> Option<&'b str> {
        let start = line.find(open)? + open.len();
        let end = start + line[start..].find(close)?;
        Some(&line[start..end])
    }

    fn link(line: &str) -> Option<String> {
        let mut rest = line;
        while let Some(open) = rest.find('[') {
            let inner = &rest[open + 1..];
            let close = inner.find(']')?;
            let (text, url) = inner[..close].split_once('|')?;
            if !text.contains('[') {
                return Some(format!(
                    "is a Jira wiki link. Markdown writes it as \"[{text}]({url})\"."
                ));
            }
            rest = inner;
        }
        None
    }
}

#[cfg(test)]
#[path = "tests/wiki.rs"]
mod tests;
