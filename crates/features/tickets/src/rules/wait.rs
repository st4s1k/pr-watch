use super::markdown::Markdown;

pub struct Wait {
    pub text: String,
    pub plain: String,
    pub pull: Option<usize>,
    pub part: Option<String>,
    pub coverable: bool,
}

impl Wait {
    pub fn new(text: String, pull: Option<usize>, part: Option<String>, coverable: bool) -> Wait {
        let plain = Markdown::plain(&text)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        Wait {
            text,
            plain,
            pull,
            part,
            coverable,
        }
    }
}
