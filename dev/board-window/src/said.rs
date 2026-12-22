#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub words: String,
    pub tip: String,
}

impl Said {
    const WHY_MOST: usize = 24;

    pub fn whole(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            tip: String::new(),
        }
    }

    pub fn with_why(lead: String, why: &str) -> Self {
        if why.is_empty() {
            return Self::whole(lead);
        }
        let whole = format!("{lead} · {why}");
        match Self::cut(why) {
            Some(short) => Self {
                words: format!("{lead} · {short}…"),
                tip: whole,
            },
            None => Self::whole(whole),
        }
    }

    fn cut(why: &str) -> Option<&str> {
        let (end, next) = why.char_indices().nth(Self::WHY_MOST)?;
        let head = &why[..end];
        let word_end = if next.is_whitespace() {
            None
        } else {
            head.rfind(char::is_whitespace)
        };
        Some(head[..word_end.unwrap_or(end)].trim_end())
    }
}
