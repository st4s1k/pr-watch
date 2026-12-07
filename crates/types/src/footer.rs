#[derive(Clone, Copy)]
pub enum Footer {
    Short,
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
