crate::textid::text_id!(SessionId, BadSessionId, "is not a session id");

impl SessionId {
    #[must_use]
    pub fn suffixed(&self, round: u32) -> SessionId {
        SessionId(format!("{}-{round}", self.0))
    }

    pub fn part(text: &str) -> String {
        text.replace([' ', '.', ':', '#'], "-")
    }

    pub fn repo_part(repo: &str) -> String {
        Self::part(&repo.to_lowercase())
    }

    pub(crate) fn valid(text: &str) -> bool {
        !text.is_empty()
            && !text.contains("..")
            && !text.contains(['/', '\\'])
            && !text.chars().any(|ch| ch.is_whitespace() || ch.is_control())
    }
}

#[cfg(test)]
#[path = "tests/sessionid.rs"]
mod tests;
