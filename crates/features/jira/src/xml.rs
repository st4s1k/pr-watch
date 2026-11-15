//! Reading a Jira issue export (the XML a `prw jira fetch` saves) as text, by `find` and not by a pattern over the
//! whole export: Jira's text makes a lazy pattern backtrack for long.

/// A Jira issue export, or a part of it, read by the tags' names.
#[derive(Clone, Copy)]
pub struct IssueXml<'a> {
    src: &'a str,
}

impl<'a> IssueXml<'a> {
    pub fn of(src: &'a str) -> Self {
        Self { src }
    }

    /// The issue's own part: between `<item>` and `</item>`, else the whole export.
    pub fn item(&self) -> IssueXml<'a> {
        let xml = self.src;
        IssueXml::of(
            xml.find("<item>")
                .map(|start| &xml[start + 6..])
                .map(|rest| rest.find("</item>").map_or(rest, |end| &rest[..end]))
                .unwrap_or(xml),
        )
    }

    /// The raw inside of the first `<tag ...>...</tag>`, "" when there is none.
    pub fn field(&self, tag: &str) -> &'a str {
        let src = self.src;
        let open = format!("<{tag}");
        let mut from = 0;
        while let Some(found) = src[from..].find(&open) {
            let at = from + found + open.len();
            let next = src[at..].chars().next();
            if next.is_some_and(|c| c == '>' || c.is_whitespace()) {
                let Some(close) = src[at..].find('>') else {
                    return "";
                };
                let inner = at + close + 1;
                return src[inner..]
                    .find(&format!("</{tag}>"))
                    .map_or("", |end| &src[inner..inner + end]);
            }
            from = at;
        }
        ""
    }

    /// What each `<tag ...>...</tag>` holds, in order.
    pub fn all(&self, tag: &str) -> Vec<&'a str> {
        let src = self.src;
        let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(start) = src[from..].find(&open) {
            let at = from + start + open.len();
            let next = src[at..].chars().next();
            from = at;
            if !next.is_some_and(|c| c == '>' || c.is_whitespace()) {
                continue;
            }
            let Some(gt) = src[at..].find('>') else { break };
            let inner = at + gt + 1;
            let Some(end) = src[inner..].find(&close) else {
                break;
            };
            found.push(&src[inner..inner + end]);
            from = inner + end + close.len();
        }
        found
    }

    /// The keys of the issue's `<subtask>` elements.
    pub fn subtasks(&self) -> Vec<String> {
        self.all("subtask")
            .iter()
            .map(|key| key.trim().to_string())
            .collect()
    }

    /// The key of each `<issuelink>`: the first `<issuekey>` after it.
    pub fn links(&self) -> Vec<String> {
        let it = self.src;
        let mut keys = Vec::new();
        let mut at = 0;
        while let Some(start) = it[at..].find("<issuelink>") {
            let from = at + start + "<issuelink>".len();
            match IssueXml::of(&it[from..]).all("issuekey").first() {
                Some(key) => {
                    keys.push(key.trim().to_string());
                    at = from + it[from..].find("</issuekey>").unwrap_or(0);
                }
                None => break,
            }
        }
        keys
    }

    fn attribute(tag: &str, name: &str) -> Option<String> {
        let start = tag.find(&format!("{name}=\""))? + name.len() + 2;
        let end = tag[start..].find('"')?;
        Some(tag[start..start + end].to_string())
    }

    /// (author, created, body) of each `<comment author=".." created="..">..</comment>`, in order.
    pub fn comments(&self) -> Vec<(String, String, String)> {
        let it = self.src;
        let mut found = Vec::new();
        let mut at = 0;
        while let Some(start) = it[at..].find("<comment") {
            let start = at + start;
            let Some(gt) = it[start..].find('>') else {
                break;
            };
            let tag = &it[start..start + gt];
            at = start + 1;
            let (Some(author), Some(created)) = (
                Self::attribute(tag, "author"),
                Self::attribute(tag, "created"),
            ) else {
                continue;
            };
            let body = start + gt + 1;
            let Some(end) = it[body..].find("</comment>") else {
                break;
            };
            found.push((author, created, it[body..body + end].to_string()));
            at = body + end + "</comment>".len();
        }
        found
    }

    /// The Jira "Team" custom field, "" when absent.
    pub fn team(&self) -> String {
        let xml = self.src;
        let name = "<customfieldname>Team</customfieldname>";
        let Some(at) = xml.find(name) else {
            return String::new();
        };
        let after = &xml[at + name.len()..];
        Self::text(IssueXml::of(after).field("customfieldvalues"))
    }

    pub fn decode(raw: &str) -> String {
        let mut out = String::new();
        let mut rest = raw;
        while let Some(at) = rest.find('&') {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            let Some(end) = rest.find(';').filter(|end| *end <= 8) else {
                out.push('&');
                rest = &rest[1..];
                continue;
            };
            let name = &rest[1..end];
            let decoded = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => name.strip_prefix('#').and_then(|number| {
                    let code = number
                        .strip_prefix(['x', 'X'])
                        .map_or(number.parse().ok(), |hex| u32::from_str_radix(hex, 16).ok());
                    code.and_then(char::from_u32)
                }),
            };
            match decoded {
                Some(c) => {
                    out.push(c);
                    rest = &rest[end + 1..];
                }
                None => {
                    out.push('&');
                    rest = &rest[1..];
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// Jira's HTML as plain text: breaks and block ends become lines, list items dashes, cells bars, the rest tags go.
    pub fn text(raw: &str) -> String {
        let raw = raw.replace("<![CDATA[", "").replace("]]>", "");
        let mut out = String::new();
        let mut rest = raw.as_str();
        while let Some(at) = rest.find('<') {
            out.push_str(&rest[..at]);
            let Some(end) = rest[at..].find('>') else {
                rest = &rest[at..];
                break;
            };
            let tag = rest[at + 1..at + end].to_ascii_lowercase();
            let name = tag
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");
            let closing = tag.starts_with('/');
            match (name, closing) {
                ("br", _) => out.push('\n'),
                (
                    "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "tr" | "blockquote"
                    | "li",
                    true,
                ) => out.push('\n'),
                ("li", false) => out.push_str("  - "),
                ("td" | "th", true) => out.push_str(" | "),
                _ => {}
            }
            rest = &rest[at + end + 1..];
        }
        out.push_str(rest);
        Self::tidy(&Self::decode(&out))
    }

    /// Runs of spaces become one, a line's leading spaces go, three blank lines become two.
    fn tidy(text: &str) -> String {
        let mut lines: Vec<String> = Vec::new();
        for line in text.split('\n') {
            let mut kept = String::new();
            for c in line.chars() {
                if (c == ' ' || c == '\t') && (kept.is_empty() || kept.ends_with(' ')) {
                    continue;
                }
                kept.push(if c == '\t' { ' ' } else { c });
            }
            lines.push(kept);
        }
        let mut out: Vec<&str> = Vec::new();
        let mut blank = 0;
        for line in &lines {
            blank = if line.is_empty() { blank + 1 } else { 0 };
            if blank <= 1 {
                out.push(line);
            }
        }
        out.join("\n").trim().to_string()
    }
}
