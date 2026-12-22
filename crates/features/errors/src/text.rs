use prw_core::redact::Redact;

pub struct Message<'a>(pub &'a str);

impl Message<'_> {
    pub fn one_line(&self) -> String {
        let text = self.0;
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub fn kept(&self) -> String {
        Message(&Redact(self.0).text()).one_line()
    }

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

    fn vary(word: &str) -> String {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
        let stamp =
            bare.len() >= 10 && bare.get(..4).is_some_and(digits) && bare[4..].starts_with('-');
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
