crate::textid::text_id!(
    ConversationId,
    BadConversationId,
    "is not a conversation id"
);

impl ConversationId {
    pub(crate) fn valid(text: &str) -> bool {
        !text.is_empty()
            && !text.contains("..")
            && !text.contains(['/', '\\'])
            && !text.chars().any(|ch| ch.is_whitespace() || ch.is_control())
    }
}

#[cfg(test)]
#[path = "tests/conversationid.rs"]
mod tests;
