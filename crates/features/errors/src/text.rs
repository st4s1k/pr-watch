//! The words of an error: one line, its secrets blanked out before anything is kept, and the key two occurrences of the
//! same error share (the message without its numbers, ids and times).

const BLANK: &str = "<secret>";
/// A token's start and the least it runs on after it.
const TOKENS: [(&str, usize); 7] = [
    ("ghp_", 16),
    ("gho_", 16),
    ("ghu_", 16),
    ("ghs_", 16),
    ("ghr_", 16),
    ("github_pat_", 20),
    ("xox", 10),
];
/// A name whose value is a secret: the end of the key before `=` or `:`.
const SECRET_KEYS: [&str; 6] = [
    "password", "passwd", "secret", "token", "api_key", "api-key",
];
/// A query parameter whose value is a secret.
const SECRET_PARAMS: [&str; 7] = [
    "t",
    "token",
    "access_token",
    "key",
    "password",
    "secret",
    "sig",
];

/// An error's message as a part wrote it.
pub struct Message<'a>(pub &'a str);

fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

impl Message<'_> {
    pub fn one_line(&self) -> String {
        let text = self.0;
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// `text` with every token, password and secret value blanked out.
    pub fn redacted(&self) -> String {
        let text = self.0;
        let mut out = String::new();
        let (mut before, mut before_that) = (String::new(), String::new());
        let mut rest = text;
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
            let value_of_key = SECRET_KEYS.iter().any(|key| {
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

    /// A word that is a secret as a whole, its quotes and punctuation kept.
    fn blank_value(word: &str) -> String {
        let start = word.find(char::is_alphanumeric).unwrap_or(0);
        let end = word
            .rfind(char::is_alphanumeric)
            .map_or(word.len(), |at| at + 1);
        format!("{}{BLANK}{}", &word[..start], &word[end.max(start)..])
    }

    /// One word with the secrets inside it blanked.
    fn blank_inside(word: &str) -> String {
        let mut word = word.to_string();
        for (start, least) in TOKENS {
            while let Some(at) = word.find(start) {
                let run = word[at + start.len()..]
                    .find(|c: char| !token_char(c))
                    .unwrap_or(word.len() - at - start.len());
                if run < least {
                    break;
                }
                word.replace_range(at..at + start.len() + run, BLANK);
            }
        }
        if let Some(at) = word.find("://") {
            let (from, tail) = (at + 3, &word[at + 3..]);
            if let Some(arobase) = tail
                .find('@')
                .filter(|&a| !tail[..a].contains('/') && tail[..a].contains(':'))
            {
                word.replace_range(from..from + arobase, BLANK);
            }
        }
        for param in SECRET_PARAMS {
            for lead in ['?', '&'] {
                let wanted = format!("{lead}{param}=");
                if let Some(at) = word.find(&wanted) {
                    let from = at + wanted.len();
                    let run = word[from..].find(['&', '#']).unwrap_or(word.len() - from);
                    word.replace_range(from..from + run, BLANK);
                }
            }
        }
        if let Some((name, value)) = word.split_once(['=', ':']) {
            let name = name
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
                .to_lowercase();
            if !value.is_empty()
                && !value.starts_with("//")
                && SECRET_KEYS.iter().any(|key| name.ends_with(key))
            {
                let at = word.len() - value.len();
                let quote = if value.starts_with('"') { "\"" } else { "" };
                word.replace_range(at.., &format!("{quote}{BLANK}{quote}"));
            }
        }
        word
    }

    /// What makes two errors the same: the source, the repo it is about, and the message without its numbers, ids and
    /// times, so "push of orders #167 failed" and "push of orders #168 failed" are one error.
    pub fn key(&self, source: &str, repo: Option<&str>) -> String {
        let message = self.0;
        let mut before = "";
        let mut words = Vec::new();
        for word in message.split_whitespace() {
            words.push(
                if before.trim_matches(|c: char| !c.is_alphanumeric()) == "HTTP" {
                    word.to_string()
                } else {
                    Self::vary(word)
                },
            );
            before = word;
        }
        let repo = repo.map(|repo| format!("{repo}|")).unwrap_or_default();
        format!("{source}|{repo}{}", words.join(" ").to_lowercase())
    }

    /// A word without what changes from one time an error happens to the next.
    fn vary(word: &str) -> String {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
        let stamp = bare.len() >= 10 && digits(&bare[..4]) && bare[4..].starts_with('-');
        let clock = bare.split(':').count() >= 2
            && bare.split(':').all(|part| !part.is_empty() && digits(part));
        let id = bare.len() >= 7
            && bare.chars().any(|c| c.is_ascii_digit())
            && bare.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        if stamp || clock {
            return "<time>".into();
        }
        if id {
            return "<id>".into();
        }
        let mut out = String::new();
        for c in word.chars() {
            if c.is_ascii_digit() {
                if !out.ends_with('#') {
                    out.push('#');
                }
            } else {
                out.push(c);
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "tests/text.rs"]
mod tests;
