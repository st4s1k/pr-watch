use serde_json::{json, Value};

fn token(s: &str) -> Option<usize> {
    let inner = |rest: &str, close: char| rest.find(close).filter(|at| *at >= 1);
    if let Some(rest) = s.strip_prefix("**") {
        let at = inner(rest, '*')?;
        return rest[at..].starts_with("**").then_some(2 + at + 2);
    }
    if let Some(rest) = s.strip_prefix('*') {
        let at = inner(rest, '*')?;
        let edge = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
        let body = &rest[..at];
        return (edge(body.chars().next()) && edge(body.chars().last())).then_some(1 + at + 1);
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

fn linked(marks: &[Value], href: &str) -> Vec<Value> {
    let mut all: Vec<Value> = marks
        .iter()
        .filter(|mark| mark["type"] != "link")
        .cloned()
        .collect();
    all.push(link(href));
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
    } else if let Some(stressed) = part.strip_prefix('*') {
        out.extend(inline(
            &stressed[..stressed.len() - 1],
            &with(marks, json!({"type": "strong"})),
        ));
    } else if let Some(code) = part.strip_prefix('`') {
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
        out.extend(inline(text, &linked(marks, href)));
    } else if part.starts_with("http") && marks.iter().any(|mark| mark["type"] == "link") {
        out.push(text_node(part, marks));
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
                    out.push(text_node(&text[plain..at], marks));
                }
                piece(&text[at..at + len], marks, &mut out);
                at += len;
                plain = at;
            }
            None => at += text[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    if plain < text.len() {
        out.push(text_node(&text[plain..], marks));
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

fn table_of(lines: &[&str]) -> Value {
    let rows: Vec<Value> = lines
        .iter()
        .filter(|line| !is_rule(line))
        .enumerate()
        .map(|(number, line)| {
            let kind = if number == 0 {
                "tableHeader"
            } else {
                "tableCell"
            };
            let cells: Vec<Value> = cells(line)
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

fn trimmed(parts: &mut Vec<String>) -> Vec<String> {
    std::mem::take(parts)
        .iter()
        .map(|part| part.trim_end().to_string())
        .collect()
}

struct Markdown<'a> {
    lines: Vec<&'a str>,
    at: usize,
}

impl Markdown<'_> {
    fn table(&mut self) -> Value {
        let from = self.at;
        while self.at < self.lines.len() && self.lines[self.at].starts_with('|') {
            self.at += 1;
        }
        table_of(&self.lines[from..self.at])
    }

    fn list(&mut self) -> Value {
        let (ordered, _) = marker(self.lines[self.at]).unwrap_or((false, 2));
        let start: u64 = self.lines[self.at]
            .split('.')
            .next()
            .and_then(|number| number.parse().ok())
            .unwrap_or(1);
        let mut items = Vec::new();
        while self.at < self.lines.len()
            && marker(self.lines[self.at]).is_some_and(|(kind, _)| kind == ordered)
        {
            let (_, size) = marker(self.lines[self.at]).unwrap_or((ordered, 2));
            let mut parts = vec![self.lines[self.at][size..].to_string()];
            let mut content = Vec::new();
            self.at += 1;
            while self.at < self.lines.len()
                && self.lines[self.at].starts_with("   ")
                && !self.lines[self.at].trim().is_empty()
            {
                let more = self.lines[self.at].trim_start();
                if more.starts_with("```") {
                    if !parts.is_empty() {
                        content.push(paragraph(&trimmed(&mut parts)));
                    }
                    content.push(self.code());
                    continue;
                }
                if more.starts_with('|') {
                    if !parts.is_empty() {
                        content.push(paragraph(&trimmed(&mut parts)));
                    }
                    let from = self.at;
                    while self.at < self.lines.len()
                        && self.lines[self.at].starts_with("   ")
                        && self.lines[self.at].trim_start().starts_with('|')
                    {
                        self.at += 1;
                    }
                    let rows: Vec<&str> = self.lines[from..self.at]
                        .iter()
                        .map(|line| line.trim_start())
                        .collect();
                    content.push(table_of(&rows));
                    continue;
                }
                match parts.last_mut() {
                    Some(last) if !last.ends_with("  ") => {
                        *last = format!("{} {more}", last.trim_end());
                    }
                    _ => parts.push(more.to_string()),
                }
                self.at += 1;
            }
            if !parts.is_empty() {
                content.push(paragraph(&trimmed(&mut parts)));
            }
            items.push(json!({"type": "listItem", "content": content}));
        }
        if ordered {
            json!({"type": "orderedList", "attrs": {"order": start}, "content": items})
        } else {
            json!({"type": "bulletList", "content": items})
        }
    }

    fn code(&mut self) -> Value {
        let line = self.lines[self.at];
        let more = line.trim_start();
        let indent = line.len() - more.len();
        let language = more[3..].trim();
        self.at += 1;
        let mut body = Vec::new();
        while self.at < self.lines.len() && !self.lines[self.at].trim_start().starts_with("```") {
            let text = self.lines[self.at];
            let stripped = text
                .get(..indent)
                .filter(|prefix| prefix.trim().is_empty())
                .map_or(text, |_| &text[indent..]);
            body.push(stripped);
            self.at += 1;
        }
        if self.at < self.lines.len() {
            self.at += 1;
        }
        let mut block =
            json!({"type": "codeBlock", "content": [{"type": "text", "text": body.join("\n")}]});
        if !language.is_empty() {
            block["attrs"] = json!({"language": language});
        }
        block
    }

    fn doc(&mut self) -> Value {
        let mut blocks = Vec::new();
        while self.at < self.lines.len() {
            let line = self.lines[self.at];
            if line.trim().is_empty() {
                self.at += 1;
            } else if line.starts_with("```") {
                blocks.push(self.code());
            } else if line.starts_with('#') {
                let level = line.chars().take_while(|c| *c == '#').count();
                blocks.push(json!({"type": "heading", "attrs": {"level": level},
                    "content": inline(line[level..].trim(), &[])}));
                self.at += 1;
            } else if line.starts_with('|') {
                blocks.push(self.table());
            } else if marker(line).is_some() {
                blocks.push(self.list());
            } else {
                let mut para = Vec::new();
                while self.at < self.lines.len()
                    && !self.lines[self.at].trim().is_empty()
                    && !starts_block(self.lines[self.at])
                {
                    para.push(self.lines[self.at].to_string());
                    self.at += 1;
                }
                blocks.push(paragraph(&para));
            }
        }
        json!({"type": "doc", "version": 1, "content": blocks})
    }
}

pub fn inline_nodes(text: &str) -> Vec<Value> {
    inline(text, &[])
}

pub fn to_adf(text: &str) -> Value {
    Markdown {
        lines: text.trim_matches('\n').split('\n').collect(),
        at: 0,
    }
    .doc()
}

pub fn links(node: &Value) -> Vec<&str> {
    let card = (node["type"] == "inlineCard").then(|| node["attrs"]["url"].as_str());
    let marked = node["marks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|mark| mark["type"] == "link")
        .filter_map(|mark| mark["attrs"]["href"].as_str());
    let inside = node["content"].as_array().into_iter().flatten();
    card.flatten()
        .into_iter()
        .chain(marked)
        .chain(inside.flat_map(links))
        .collect()
}

pub fn plain(node: &Value) -> String {
    match node {
        Value::Array(list) => list.iter().map(plain).collect(),
        Value::Object(_) if node["type"] == "text" => {
            node["text"].as_str().unwrap_or("").to_string()
        }
        Value::Object(_) if node["type"] == "mention" => {
            node["attrs"]["text"].as_str().unwrap_or("").to_string()
        }
        Value::Object(_) if node["type"] == "inlineCard" => {
            node["attrs"]["url"].as_str().unwrap_or("").to_string()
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

#[cfg(test)]
#[path = "../tests/adf.rs"]
mod tests;
