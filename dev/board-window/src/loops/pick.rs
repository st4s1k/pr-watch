#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pick {
    pub name: String,
    pub title: String,
    pub text: String,
    pub size: String,
}

impl Pick {
    pub fn spec(&self) -> String {
        if self.text.is_empty() {
            self.title.clone()
        } else {
            format!("{}\n\n{}", self.title, self.text)
        }
    }
}
