//! The rest of a field's help: the blocks under its `### ` heading in the docs page of its section (docs/configuration),
//! compiled in, as HTML for the "More" under the field's help line. The line is the table's; the docs say the rest.
use crate::templates::Templates;

/// One docs page's markdown.
pub struct DocsPage(pub &'static str);

/// Whether a `### ` heading names `field`: its words, with a trailing ` (…)` dropped, are the field's, or one of its
/// parts is when it names several (`A · B`, `A, and B`).
fn names(heading: &str, field: &str) -> bool {
    let without = match heading.rsplit_once(" (") {
        Some((before, tail)) if tail.ends_with(')') => before,
        _ => heading,
    };
    [heading, without]
        .iter()
        .flat_map(|words| words.split(" · "))
        .flat_map(|part| part.split(", and "))
        .any(|part| part == field)
}

/// Where the rest of a heading's section ends: the next heading, a table, a picture or a code block.
fn ends(line: &str) -> bool {
    ["#", "|", "![", "```"]
        .iter()
        .any(|start| line.starts_with(start))
}

/// A line's markdown as HTML: `**bold**`, `*italic*`, `` `code` `` and `[text](link)` (its text only); the rest is
/// escaped.
fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['*', '`', '[']) {
        out.push_str(&Templates::escape(&rest[..at]));
        rest = &rest[at..];
        let (open, close, tag) = if rest.starts_with("**") {
            ("**", "**", "b")
        } else if rest.starts_with('*') && !rest[1..].starts_with(' ') {
            ("*", "*", "i")
        } else if rest.starts_with('`') {
            ("`", "`", "code")
        } else {
            ("[", "](", "")
        };
        let inner = rest
            .strip_prefix(open)
            .and_then(|after| after.split_once(close));
        match (inner, tag) {
            (Some((inside, after)), "code") => {
                out.push_str(&format!("<code>{}</code>", Templates::escape(inside)));
                rest = after;
            }
            (Some((inside, after)), "b" | "i") => {
                out.push_str(&format!("<{tag}>{}</{tag}>", inline(inside)));
                rest = after;
            }
            (Some((inside, after)), _) if after.contains(')') => {
                out.push_str(&inline(inside));
                rest = after.split_once(')').map_or("", |(_, tail)| tail);
            }
            _ => {
                out.push_str(&Templates::escape(&rest[..1]));
                rest = &rest[1..];
            }
        }
    }
    out.push_str(&Templates::escape(rest));
    out
}

/// A block of lines as a paragraph, or as a list when its lines start with `- `.
fn block(lines: &[&str]) -> String {
    if !lines[0].starts_with("- ") {
        return format!("<p>{}</p>", inline(&lines.join(" ")));
    }
    let mut items: Vec<String> = Vec::new();
    for line in lines {
        match line.trim_start().strip_prefix("- ") {
            Some(item) => items.push(item.to_string()),
            None => {
                if let Some(last) = items.last_mut() {
                    last.push(' ');
                    last.push_str(line.trim());
                }
            }
        }
    }
    let items: String = items
        .iter()
        .map(|item| format!("<li>{}</li>", inline(item)))
        .collect();
    format!("<ul>{items}</ul>")
}

impl DocsPage {
    /// The HTML of the blocks under the heading that names `field`; empty when no heading does.
    pub fn rest(&self, field: &str) -> String {
        let mut lines = self.0.lines();
        let found = lines.any(|line| {
            line.strip_prefix("### ")
                .is_some_and(|heading| names(heading.trim(), field))
        });
        if !found {
            return String::new();
        }
        let mut blocks: Vec<Vec<&str>> = vec![vec![]];
        for line in lines.take_while(|line| !ends(line)) {
            if line.trim().is_empty() {
                blocks.push(vec![]);
            } else if let Some(last) = blocks.last_mut() {
                last.push(line);
            }
        }
        blocks
            .iter()
            .filter(|lines| !lines.is_empty())
            .map(|lines| block(lines))
            .collect()
    }
}
