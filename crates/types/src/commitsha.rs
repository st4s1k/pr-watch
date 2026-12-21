crate::textid::text_id!(CommitSha, BadCommitSha, "is not a commit SHA");

impl CommitSha {
    pub fn is_full(&self) -> bool {
        self.0.len() == 40
    }

    #[must_use]
    pub fn short(&self) -> CommitSha {
        CommitSha(self.0[..7].to_string())
    }

    fn valid(text: &str) -> bool {
        (7..=40).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
    }
}

#[cfg(test)]
#[path = "tests/commitsha.rs"]
mod tests;
