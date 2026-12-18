pub struct Redact<'a>(pub &'a str);

impl Redact<'_> {
    pub const BLANK: &str = "<secret>";

    const TOKENS: &str =
        "ghp_:16 gho_:16 ghu_:16 ghs_:16 ghr_:16 github_pat_:20 xox:10 ATATT:16 sk-ant-:16 AIza:20";

    fn tokens() -> impl Iterator<Item = (&'static str, usize)> {
        Self::TOKENS.split(' ').filter_map(|entry| {
            let (prefix, least) = entry.split_once(':')?;
            Some((prefix, least.parse().ok()?))
        })
    }

    const SECRET_KEYS: [&str; 6] = [
        "password", "passwd", "secret", "token", "api_key", "api-key",
    ];

    const SECRET_PARAMS: [&str; 7] = [
        "t",
        "token",
        "access_token",
        "key",
        "password",
        "secret",
        "sig",
    ];

    pub fn text(&self) -> String {
        let mut out = String::new();
        let (mut before, mut before_that) = (String::new(), String::new());
        let mut rest = self.0;
        while !rest.is_empty() {
            let space = rest.starts_with(char::is_whitespace);
            let end = rest
                .find(|c: char| c.is_whitespace() != space)
                .unwrap_or(rest.len());
            let (piece, tail) = rest.split_at(end);
            rest = tail;
            if space {
                out.push_str(piece);
                continue;
            }
            let lower = piece.to_lowercase();
            let value_of_key = Self::SECRET_KEYS.iter().any(|key| {
                let bare = before.replace('"', "");
                let name = bare.trim_matches(|c: char| {
                    !c.is_alphanumeric() && c != '_' && c != '-' && c != ':' && c != '='
                });
                name.strip_suffix([':', '='])
                    .is_some_and(|name| name.ends_with(key))
            });
            let after_scheme = matches!(before.as_str(), "bearer" | "token" | "basic")
                && before_that == "authorization:"
                || before == "bearer" && piece.len() >= 12;
            if value_of_key || after_scheme {
                out.push_str(&Self::blank_value(piece));
            } else {
                out.push_str(&Self::blank_inside(piece));
            }
            before_that = std::mem::replace(&mut before, lower);
        }
        out
    }

    fn token_char(c: char) -> bool {
        c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '=')
    }

    fn wrap_with_blank(raw: &str, trailing: &[char]) -> Option<String> {
        let open_len = raw
            .find(|c: char| c != '"' && c != '\'')
            .unwrap_or(raw.len());
        let (open, rest) = raw.split_at(open_len);
        let close_start = rest
            .rfind(|c: char| !trailing.contains(&c))
            .map_or(0, |at| {
                at + rest[at..].chars().next().map_or(1, char::len_utf8)
            });
        let (inner, close) = rest.split_at(close_start);
        (!inner.is_empty()).then(|| format!("{open}{}{close}", Self::BLANK))
    }

    fn blank_value(word: &str) -> String {
        if word.contains(Self::BLANK) {
            return word.to_string();
        }
        Self::wrap_with_blank(word, &['"', '\'', '}', ']', ')', ',', ';'])
            .unwrap_or_else(|| word.to_string())
    }

    fn blank_inside(word: &str) -> String {
        let mut word = word.to_string();
        Self::blank_tokens(&mut word);
        Self::blank_userinfo(&mut word);
        Self::blank_params(&mut word);
        Self::blank_pairs(&word)
    }

    fn blank_tokens(word: &mut String) {
        for (start, least) in Self::tokens() {
            let mut from = 0;
            while let Some(rel) = word[from..].find(start) {
                let at = from + rel;
                let tail = &word[at + start.len()..];
                let run = tail
                    .find(|c: char| !Self::token_char(c))
                    .unwrap_or(tail.len());
                if run < least {
                    from = at + start.len();
                    continue;
                }
                word.replace_range(at..at + start.len() + run, Self::BLANK);
                from = at + Self::BLANK.len();
            }
        }
    }

    fn blank_userinfo(word: &mut String) {
        let mut from = 0;
        while let Some(rel) = word[from..].find("://") {
            let after = from + rel + 3;
            let auth_end = word[after..]
                .find(['/', '?', '#', '"', '\'', ',', ')', ']', '}'])
                .map_or(word.len(), |n| after + n);
            let authority = &word[after..auth_end];
            if let Some(a) = authority.rfind('@').filter(|&a| a > 0) {
                word.replace_range(after..after + a, Self::BLANK);
                from = after + Self::BLANK.len() + 1;
            } else {
                from = auth_end;
            }
        }
    }

    fn blank_params(word: &mut String) {
        for param in Self::SECRET_PARAMS {
            for lead in ['?', '&'] {
                let wanted = format!("{lead}{param}=");
                let mut from = 0;
                while let Some(rel) = word[from..].find(&wanted) {
                    let start = from + rel + wanted.len();
                    let run = word[start..]
                        .find(['&', '#', '"', '\'', ')', ']', '}'])
                        .unwrap_or(word.len() - start);
                    word.replace_range(start..start + run, Self::BLANK);
                    from = start + Self::BLANK.len();
                }
            }
        }
    }

    fn blank_pairs(word: &str) -> String {
        word.split(',')
            .map(Self::blank_pair)
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn is_secret_key(key: &str) -> bool {
        let name = key
            .trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
            .to_lowercase();
        Self::SECRET_KEYS
            .iter()
            .any(|secret| name.ends_with(secret))
    }

    fn blank_pair(seg: &str) -> String {
        let Some((raw_name, raw_val)) = seg.split_once(['=', ':']) else {
            return seg.to_string();
        };
        let sep = &seg[raw_name.len()..=raw_name.len()];
        if let Some(inner) = raw_val.strip_prefix('{') {
            return format!("{raw_name}{sep}{{{}", Self::blank_pair(inner));
        }
        if raw_val.is_empty()
            || raw_val.starts_with("//")
            || raw_val.contains(Self::BLANK)
            || !Self::is_secret_key(raw_name)
        {
            return seg.to_string();
        }
        Self::wrap_with_blank(raw_val, &['"', '\'', '}', ']', ')', ';']).map_or_else(
            || seg.to_string(),
            |masked| format!("{raw_name}{sep}{masked}"),
        )
    }
}

#[cfg(test)]
#[path = "tests/redact.rs"]
mod tests;
