//! The last line of every comment PR Watch posts on GitHub: that an AI wrote it. This is the one place that adds it;
//! it takes off the one a text already ends with first, so a body edited again still has exactly one.

#[derive(Clone, Copy)]
pub enum Footer {
    /// The line under a comment, a reply, a lock, a closing comment and a note.
    Short,
    /// The line under a full review's inline comments: the author can overrule one by resolving its thread.
    Inline,
}

impl Footer {
    pub const ALL: [Footer; 2] = [Footer::Short, Footer::Inline];

    pub const fn text(self) -> &'static str {
        match self {
            Footer::Short => "<sub>🤖 Written by AI. It can be wrong.</sub>",
            Footer::Inline => {
                "<sub>🤖 Written by AI. If this comment is wrong or you disagree with it, resolve the thread.</sub>"
            }
        }
    }

    /// `body` ending with this footer once.
    pub fn add(&self, body: &str) -> String {
        let mut text = body.trim_end();
        while let Some(rest) = Self::ALL
            .iter()
            .find_map(|footer| text.strip_suffix(footer.text()))
        {
            text = rest.trim_end();
        }
        let footer = self.text();
        if text.is_empty() {
            footer.to_string()
        } else {
            format!("{text}\n\n{footer}")
        }
    }
}

#[cfg(test)]
#[path = "tests/footer.rs"]
mod tests;
