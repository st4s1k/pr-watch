crate::textid::text_id!(AccountId, BadAccountId, "is not an account id");

impl AccountId {
    pub(crate) fn valid(text: &str) -> bool {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ':' | '-' | '_'))
    }
}

#[cfg(test)]
#[path = "tests/accountid.rs"]
mod tests;
