#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatId<'a>(&'a str);

impl<'a> ChatId<'a> {
    pub fn parse(text: &'a str) -> Option<ChatId<'a>> {
        let id = text.len() == 8
            && text
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
        id.then_some(ChatId(text))
    }

    pub fn as_str(self) -> &'a str {
        self.0
    }
}

#[cfg(test)]
#[path = "tests/chatid.rs"]
mod tests;
