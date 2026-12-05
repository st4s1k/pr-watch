#[derive(Clone, Copy)]
pub struct IssueXml<'a> {
    src: &'a str,
}

impl<'a> IssueXml<'a> {
    pub fn of(src: &'a str) -> Self {
        Self { src }
    }

    pub fn item(&self) -> IssueXml<'a> {
        let xml = self.src;
        IssueXml::of(
            xml.find("<item>")
                .map(|start| &xml[start + 6..])
                .map_or(xml, |rest| {
                    rest.find("</item>").map_or(rest, |end| &rest[..end])
                }),
        )
    }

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

    pub fn subtasks(&self) -> Vec<String> {
        self.all("subtask")
            .iter()
            .map(|key| key.trim().to_string())
            .collect()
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
}
