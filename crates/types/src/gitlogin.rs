crate::textid::text_id!(GitLogin, BadGitLogin, "is not a git login");

impl GitLogin {
    pub fn is(&self, login: &str) -> bool {
        self.0.eq_ignore_ascii_case(login)
    }

    pub fn eq_ignore_ascii_case(&self, other: &GitLogin) -> bool {
        self.is(&other.0)
    }

    pub fn someone() -> GitLogin {
        GitLogin("someone".into())
    }

    pub(crate) fn valid(text: &str) -> bool {
        !text.is_empty()
            && !text.starts_with('.')
            && !text.ends_with('.')
            && !text.contains("..")
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '[' | ']'))
    }
}

#[cfg(test)]
#[path = "tests/gitlogin.rs"]
mod tests;
