use std::borrow::Cow;

use serde_json::Value;

pub struct Redact<'a>(pub &'a str);

impl Redact<'_> {
    pub const BLANK: &str = "<secret>";

    pub fn redact(text: &str) -> String {
        Redact(text).text()
    }

    pub fn redact_value(value: &mut Value) {
        Self::redact_json_node(value, None);
    }

    pub fn redact_output(text: &str) -> String {
        if let Some(clean) = Self::redact_json_document(text) {
            return clean;
        }
        if let Some(clean) = Self::redact_json_lines(text) {
            return clean;
        }
        Self::redact(text)
    }

    fn redact_json_document(text: &str) -> Option<String> {
        let trimmed = text.trim();
        if !trimmed.starts_with(['{', '[']) {
            return None;
        }
        let mut value = serde_json::from_str::<Value>(trimmed).ok()?;
        Self::redact_value(&mut value);
        let serialized = if trimmed.contains('\n') {
            serde_json::to_string_pretty(&value).ok()?
        } else {
            serde_json::to_string(&value).ok()?
        };
        let leading = &text[..text.len() - text.trim_start().len()];
        let trailing = &text[text.trim_end().len()..];
        Some(format!("{leading}{serialized}{trailing}"))
    }

    fn redact_json_lines(text: &str) -> Option<String> {
        if !text.contains('\n') {
            return None;
        }
        let mut out = String::with_capacity(text.len());
        let mut count = 0usize;
        for line in text.split_inclusive('\n') {
            let (body, ending) = if let Some(stripped) = line.strip_suffix("\r\n") {
                (stripped, "\r\n")
            } else if let Some(stripped) = line.strip_suffix('\n') {
                (stripped, "\n")
            } else {
                (line, "")
            };
            let trimmed = body.trim();
            if trimmed.is_empty() {
                out.push_str(line);
                continue;
            }
            if !trimmed.starts_with(['{', '[']) {
                return None;
            }
            let mut value = serde_json::from_str::<Value>(trimmed).ok()?;
            Self::redact_value(&mut value);
            out.push_str(&serde_json::to_string(&value).ok()?);
            out.push_str(ending);
            count += 1;
        }
        (count >= 2).then_some(out)
    }

    fn redact_json_node(value: &mut Value, field: Option<&str>) {
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    Self::redact_json_node(child, Some(key.as_str()));
                }
            }
            Value::Array(items) => {
                for item in items {
                    Self::redact_json_node(item, field);
                }
            }
            Value::String(text) => {
                if field.is_some_and(Self::is_secret_key) {
                    *text = Self::blank_secret_string(text);
                } else {
                    *text = Self::redact_output(text);
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }

    fn blank_secret_string(text: &str) -> String {
        if text.is_empty() {
            return String::new();
        }
        if let Some((scheme, rest)) = text.split_once(char::is_whitespace) {
            if Self::is_open_scheme(scheme) && !rest.trim().is_empty() {
                return format!("{scheme} {}", Self::BLANK);
            }
        }
        Self::BLANK.to_string()
    }

    const TOKENS: &str =
        "ghp_:16 gho_:16 ghu_:16 ghs_:16 ghr_:16 github_pat_:20 xox:10 ATATT:16 ATCTT:16 sk-ant-:16 AIza:20";

    fn tokens() -> impl Iterator<Item = (&'static str, usize)> {
        Self::TOKENS.split(' ').filter_map(|entry| {
            let (prefix, least) = entry.split_once(':')?;
            Some((prefix, least.parse().ok()?))
        })
    }

    const SECRET_KEYS: [&str; 18] = [
        "password",
        "passwd",
        "secret",
        "token",
        "api_key",
        "api-key",
        "apikey",
        "x-api-key",
        "private_key",
        "private-key",
        "client_secret",
        "client-secret",
        "access_key",
        "access-key",
        "authorization",
        "cookie",
        "credential",
        "code_verifier",
    ];

    const SECRET_PARAMS: [&str; 9] = [
        "t",
        "token",
        "access_token",
        "refresh_token",
        "code_verifier",
        "key",
        "password",
        "secret",
        "sig",
    ];

    fn blank_pem(raw: &str) -> Cow<'_, str> {
        if !raw.contains("-----BEGIN ") {
            return Cow::Borrowed(raw);
        }
        let mut out = String::with_capacity(raw.len());
        let mut cursor = 0;
        let mut changed = false;
        while let Some(rel) = raw[cursor..].find("-----BEGIN ") {
            let start = cursor + rel;
            let label_start = start + "-----BEGIN ".len();
            let Some(rel_end) = raw[label_start..].find("-----") else {
                break;
            };
            let label = &raw[label_start..label_start + rel_end];
            let valid = label.len() <= 64
                && label.contains("PRIVATE KEY")
                && label
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == ' ' || c == '-');
            if !valid {
                out.push_str(&raw[cursor..label_start]);
                cursor = label_start;
                continue;
            }
            out.push_str(&raw[cursor..start]);
            out.push_str(Self::BLANK);
            changed = true;
            let after_header = label_start + rel_end + 5;
            let end_marker = format!("-----END {label}-----");
            cursor = match raw[after_header..].find(&end_marker) {
                Some(rel_close) => after_header + rel_close + end_marker.len(),
                None => raw[after_header..]
                    .find(['"', '\'', '}'])
                    .map_or(raw.len(), |n| after_header + n),
            };
        }
        if !changed {
            return Cow::Borrowed(raw);
        }
        out.push_str(&raw[cursor..]);
        Cow::Owned(out)
    }

    fn key_before(prev: &str, key: &str) -> bool {
        let bare = prev.replace(['"', '\''], "");
        let name = bare.trim_matches(|c: char| {
            !c.is_alphanumeric() && c != '_' && c != '-' && c != ':' && c != '='
        });
        name.strip_suffix([':', '='])
            .is_some_and(|n| n.ends_with(key))
    }

    fn is_open_scheme(raw: &str) -> bool {
        let s = raw.trim_start_matches(['"', '\'']);
        !s.contains(['"', '\'', '}', ']', ')', ',', ';'])
            && matches!(
                s.to_ascii_lowercase().as_str(),
                "bearer" | "basic" | "token"
            )
    }

    fn inner_value(raw: &str) -> &str {
        let head = raw.split_once(',').map_or(raw, |(head, _)| head);
        head.trim_start_matches(['"', '\''])
            .trim_end_matches(['"', '\'', '}', ']', ')', ',', ';'])
    }

    fn is_basic_b64(s: &str) -> bool {
        s.len() >= 8
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
            && !s.chars().all(|c| c.is_ascii_uppercase())
            && s.chars().any(|c| c.is_ascii_alphabetic())
            && s.chars().skip(1).any(|c| {
                c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '+' | '/' | '=')
            })
    }

    fn any_secret_key_before(prev: &str) -> bool {
        Self::SECRET_KEYS
            .iter()
            .any(|key| Self::key_before(prev, key))
    }

    fn compact_secret_scheme(prev: &str) -> bool {
        let Some((left, raw_val)) = prev.rsplit_once([':', '=']) else {
            return false;
        };
        if !Self::is_open_scheme(raw_val) {
            return false;
        }
        let name = left.rsplit(['{', '[', ',']).next().unwrap_or(left);
        Self::is_secret_key(name)
    }

    pub fn text(&self) -> String {
        let text = Self::blank_pem(self.0);
        let mut out = String::new();
        let (mut before, mut before_that) = (String::new(), String::new());
        let mut rest = text.as_ref();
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
            let value_of_key = Self::any_secret_key_before(&before);
            let open_before = before.trim_start_matches(['"', '\'']);
            let after_scheme = (Self::is_open_scheme(&before)
                && Self::any_secret_key_before(&before_that))
                || Self::compact_secret_scheme(&before)
                || (open_before == "bearer" && Self::inner_value(piece).len() >= 12)
                || (open_before == "basic" && Self::is_basic_b64(Self::inner_value(piece)));
            if value_of_key && Self::is_open_scheme(piece) {
                out.push_str(piece);
            } else if value_of_key || after_scheme {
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

    fn jwt_seg_char(c: char) -> bool {
        c.is_ascii_alphanumeric() || matches!(c, '_' | '-')
    }

    fn jwt_sig_char(c: char) -> bool {
        c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '/' | '=' | '-')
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
        let (head, tail) = match word.split_once(',') {
            Some((head, tail)) => (head, Some(tail)),
            None => (word, None),
        };
        let clean_head = if head.contains(Self::BLANK) {
            head.to_string()
        } else {
            Self::wrap_with_blank(head, &['"', '\'', '}', ']', ')', ',', ';'])
                .unwrap_or_else(|| head.to_string())
        };
        match tail {
            Some(rest) => format!("{clean_head},{}", Self::blank_inside(rest)),
            None => clean_head,
        }
    }

    fn blank_inside(word: &str) -> String {
        let mut word = word.to_string();
        Self::blank_tokens(&mut word);
        Self::blank_jwts(&mut word);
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
                let run = if start == "xox" {
                    Self::xox_run(tail)
                } else {
                    tail.find(|c: char| !Self::token_char(c))
                        .unwrap_or(tail.len())
                };
                if run < least {
                    from = at + start.len();
                    continue;
                }
                word.replace_range(at..at + start.len() + run, Self::BLANK);
                from = at + Self::BLANK.len();
            }
        }
    }

    fn xox_run(tail: &str) -> usize {
        let mut iter = tail.char_indices().peekable();
        while let Some((idx, ch)) = iter.next() {
            if Self::token_char(ch) {
                continue;
            }
            if ch == '.' && iter.peek().is_some_and(|(_, next)| Self::token_char(*next)) {
                continue;
            }
            return idx;
        }
        tail.len()
    }

    fn blank_jwts(word: &mut String) {
        let mut from = 0;
        while let Some(rel) = word[from..].find("eyJ") {
            let at = from + rel;
            let after_h_prefix = at + 3;
            let h_tail = &word[after_h_prefix..];
            let h_run = h_tail
                .find(|c: char| !Self::jwt_seg_char(c))
                .unwrap_or(h_tail.len());
            let dot1 = after_h_prefix + h_run;
            if h_run < 5 || !word[dot1..].starts_with(".eyJ") {
                from = after_h_prefix;
                continue;
            }
            let after_p_prefix = dot1 + 4;
            let p_tail = &word[after_p_prefix..];
            let p_run = p_tail
                .find(|c: char| !Self::jwt_seg_char(c))
                .unwrap_or(p_tail.len());
            let dot2 = after_p_prefix + p_run;
            if p_run < 5 || !word[dot2..].starts_with('.') {
                from = after_h_prefix;
                continue;
            }
            let sig_start = dot2 + 1;
            let sig_tail = &word[sig_start..];
            let sig_run = sig_tail
                .find(|c: char| !Self::jwt_sig_char(c))
                .unwrap_or(sig_tail.len());
            if sig_run < 6 {
                from = after_h_prefix;
                continue;
            }
            word.replace_range(at..sig_start + sig_run, Self::BLANK);
            from = at + Self::BLANK.len();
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
        let mut from = 0;
        while let Some(rel) = word[from..].find(['?', '&']) {
            let name_start = from + rel + 1;
            let tail = &word[name_start..];
            let stop = tail
                .find(['=', '&', '#', '?', '"', '\'', ')', ']', '}'])
                .unwrap_or(tail.len());
            if tail.as_bytes().get(stop) != Some(&b'=') {
                from = name_start;
                continue;
            }
            let p = tail[..stop].to_lowercase();
            let val_start = name_start + stop + 1;
            let val_tail = &word[val_start..];
            let run = val_tail
                .find(['&', '#', '"', '\'', ')', ']', '}'])
                .unwrap_or(val_tail.len());
            if run > 0
                && (Self::SECRET_PARAMS.iter().any(|&param| param == p) || Self::is_secret_key(&p))
            {
                word.replace_range(val_start..val_start + run, Self::BLANK);
                from = val_start + Self::BLANK.len();
            } else {
                from = val_start;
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
        if Self::is_open_scheme(raw_val) && Self::is_secret_key(raw_name) {
            return seg.to_string();
        }
        let nested = raw_val.trim_start_matches(['{', '[']);
        let prefix = &raw_val[..raw_val.len() - nested.len()];
        if !prefix.is_empty() && nested.contains(['=', ':']) {
            return format!("{raw_name}{sep}{prefix}{}", Self::blank_pair(nested));
        }
        if nested.is_empty()
            || nested.starts_with("//")
            || nested.contains(Self::BLANK)
            || !Self::is_secret_key(raw_name)
        {
            return seg.to_string();
        }
        Self::wrap_with_blank(nested, &['"', '\'', '}', ']', ')', ';']).map_or_else(
            || seg.to_string(),
            |masked| format!("{raw_name}{sep}{prefix}{masked}"),
        )
    }
}

#[cfg(test)]
#[path = "tests/redact.rs"]
mod tests;
