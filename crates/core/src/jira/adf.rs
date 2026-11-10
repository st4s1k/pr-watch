//! A small markdown as Atlassian document format: headings, paragraphs (lines inside one keep their breaks), bullets,
//! numbered items, tables, fenced code, **bold**, `inline code`, links and bare URLs.
//! An "@Name" stays text here; a comment's names become mentions after, in `mention.rs`.
use serde_json::{json, Value};

/// The byte length of the inline token that starts `s`: bold, code, a link or a bare URL.
fn token(s: &str) -> Option<usize> {
    let inner = |rest: &str, close: char| rest.find(close).filter(|at| *at >= 1);
    if let Some(rest) = s.strip_prefix("**") {
        let at = inner(rest, '*')?;
        return rest[at..].starts_with("**").then_some(2 + at + 2);
    }
    if let Some(rest) = s.strip_prefix('`') {
        return inner(rest, '`').map(|at| 1 + at + 1);
    }
    if let Some(rest) = s.strip_prefix('[') {
        let label = inner(rest, ']')?;
        let url = rest[label + 1..].strip_prefix('(')?;
        let end = inner(url, ')')?;
        return Some(1 + label + 2 + end + 1);
    }
    let after = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))?;
    let end = after
        .find(|c: char| c.is_whitespace() || c == ')')
        .unwrap_or(after.len());
    (end >= 1).then_some(s.len() - after.len() + end)
}

fn text_node(text: &str, marks: &[Value]) -> Value {
    if marks.is_empty() {
        json!({"type": "text", "text": text})
    } else {
        json!({"type": "text", "text": text, "marks": marks})
    }
}

fn with(marks: &[Value], mark: Value) -> Vec<Value> {
    let mut all = marks.to_vec();
    all.push(mark);
    all
}

fn link(href: &str) -> Value {
    json!({"type": "link", "attrs": {"href": href}})
}

fn piece(part: &str, marks: &[Value], out: &mut Vec<Value>) {
    if let Some(bold) = part.strip_prefix("**") {
        out.extend(inline(
            &bold[..bold.len() - 2],
            &with(marks, json!({"type": "strong"})),
        ));
    } else if let Some(code) = part.strip_prefix('`') {
        // Jira rejects code combined with any mark but link, so code inside bold drops the bold
        let mut kept: Vec<Value> = marks
            .iter()
            .filter(|mark| mark["type"] == "link")
            .cloned()
            .collect();
        kept.push(json!({"type": "code"}));
        out.push(text_node(&code[..code.len() - 1], &kept));
    } else if let Some(label) = part.strip_prefix('[') {
        let (text, rest) = label.split_once("](").unwrap_or((label, ""));
        let href = rest.strip_suffix(')').unwrap_or(rest);
        out.push(text_node(text, &with(marks, link(href))));
    } else if part.starts_with("http") {
        let url = part.trim_end_matches(['.', ',', ';']);
        out.push(text_node(url, &with(marks, link(url))));
        if part.len() > url.len() {
            out.push(text_node(&part[url.len()..], marks));
        }
    } else {
        out.push(text_node(part, marks));
    }
}

fn inline(text: &str, marks: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    let (mut plain, mut at) = (0, 0);
    while at < text.len() {
        match token(&text[at..]) {
            Some(len) => {
                if plain < at {
                    piece(&text[plain..at], marks, &mut out);
                }
                piece(&text[at..at + len], marks, &mut out);
                at += len;
                plain = at;
            }
            None => at += text[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    if plain < text.len() {
        piece(&text[plain..], marks, &mut out);
    }
    out
}

fn paragraph(lines: &[String]) -> Value {
    let mut content = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if at > 0 {
            content.push(json!({"type": "hardBreak"}));
        }
        content.extend(inline(line, &[]));
    }
    json!({"type": "paragraph", "content": content})
}

/// `- ` or `12. ` at the start of a line: (ordered, the marker's length).
fn marker(line: &str) -> Option<(bool, usize)> {
    if line.starts_with("- ") {
        return Some((false, 2));
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    (digits > 0 && line[digits..].starts_with(". ")).then_some((true, digits + 2))
}

fn starts_block(line: &str) -> bool {
    line.starts_with(['#', '|']) || line.starts_with("```") || marker(line).is_some()
}

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect()
}

fn is_rule(line: &str) -> bool {
    let line = line.trim();
    line.len() >= 3
        && line.starts_with('|')
        && line.ends_with('|')
        && line[1..line.len() - 1]
            .chars()
            .all(|c| c.is_whitespace() || ":|-".contains(c))
}

fn table(lines: &[&str], at: &mut usize) -> Value {
    let mut rows = Vec::new();
    while *at < lines.len() && lines[*at].starts_with('|') {
        if !is_rule(lines[*at]) {
            rows.push(cells(lines[*at]));
        }
        *at += 1;
    }
    let rows: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(number, row)| {
            let kind = if number == 0 { "tableHeader" } else { "tableCell" };
            let cells: Vec<Value> = row
                .iter()
                .map(|cell| {
                    json!({"type": kind, "content": [{"type": "paragraph", "content": inline(cell, &[])}]})
                })
                .collect();
            json!({"type": "tableRow", "content": cells})
        })
        .collect();
    json!({"type": "table", "attrs": {"layout": "default"}, "content": rows})
}

fn list(lines: &[&str], at: &mut usize) -> Value {
    let (ordered, _) = marker(lines[*at]).unwrap_or((false, 2));
    let start: u64 = lines[*at]
        .split('.')
        .next()
        .and_then(|number| number.parse().ok())
        .unwrap_or(1);
    let mut items = Vec::new();
    while *at < lines.len() && marker(lines[*at]).is_some_and(|(kind, _)| kind == ordered) {
        let (_, size) = marker(lines[*at]).unwrap_or((ordered, 2));
        let mut parts = vec![lines[*at][size..].to_string()];
        *at += 1;
        // a continuation joins with a space; a line ending in two spaces keeps its break
        while *at < lines.len() && lines[*at].starts_with("   ") && !lines[*at].trim().is_empty() {
            let more = lines[*at].trim_start();
            match parts.last_mut() {
                Some(last) if !last.ends_with("  ") => {
                    *last = format!("{} {more}", last.trim_end())
                }
                _ => parts.push(more.to_string()),
            }
            *at += 1;
        }
        let parts: Vec<String> = parts
            .iter()
            .map(|part| part.trim_end().to_string())
            .collect();
        items.push(json!({"type": "listItem", "content": [paragraph(&parts)]}));
    }
    if ordered {
        json!({"type": "orderedList", "attrs": {"order": start}, "content": items})
    } else {
        json!({"type": "bulletList", "content": items})
    }
}

fn code(lines: &[&str], at: &mut usize) -> Value {
    let language = lines[*at][3..].trim();
    *at += 1;
    let mut body = Vec::new();
    while *at < lines.len() && !lines[*at].starts_with("```") {
        body.push(lines[*at]);
        *at += 1;
    }
    *at += 1;
    let mut block =
        json!({"type": "codeBlock", "content": [{"type": "text", "text": body.join("\n")}]});
    if !language.is_empty() {
        block["attrs"] = json!({"language": language});
    }
    block
}

/// The document of a small markdown text.
pub fn to_adf(text: &str) -> Value {
    let lines: Vec<&str> = text.trim_matches('\n').split('\n').collect();
    let mut blocks = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if line.trim().is_empty() {
            at += 1;
        } else if line.starts_with("```") {
            blocks.push(code(&lines, &mut at));
        } else if line.starts_with('#') {
            let level = line.chars().take_while(|c| *c == '#').count();
            blocks.push(json!({"type": "heading", "attrs": {"level": level},
                "content": inline(line[level..].trim(), &[])}));
            at += 1;
        } else if line.starts_with('|') {
            blocks.push(table(&lines, &mut at));
        } else if marker(line).is_some() {
            blocks.push(list(&lines, &mut at));
        } else {
            let mut para = Vec::new();
            while at < lines.len() && !lines[at].trim().is_empty() && !starts_block(lines[at]) {
                para.push(lines[at].to_string());
                at += 1;
            }
            blocks.push(paragraph(&para));
        }
    }
    json!({"type": "doc", "version": 1, "content": blocks})
}

/// The plain text of an ADF node (Jira's description or a comment).
pub fn plain(node: &Value) -> String {
    match node {
        Value::Array(list) => list.iter().map(plain).collect(),
        Value::Object(_) if node["type"] == "text" => {
            node["text"].as_str().unwrap_or("").to_string()
        }
        Value::Object(_) if node["type"] == "mention" => {
            node["attrs"]["text"].as_str().unwrap_or("").to_string()
        }
        Value::Object(_) => {
            let inside: String = plain(&node["content"]);
            let ends =
                ["paragraph", "heading", "listItem"].contains(&node["type"].as_str().unwrap_or(""));
            if ends {
                format!("{inside}\n")
            } else {
                inside
            }
        }
        _ => String::new(),
    }
}
