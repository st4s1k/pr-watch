#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunJob {
    pub id: String,
    pub name: String,
    pub status: String,
    pub conclusion: String,
    pub attempt: u32,
}

impl RunJob {
    pub fn result(&self) -> &str {
        if self.conclusion.is_empty() {
            &self.status
        } else {
            &self.conclusion
        }
    }
}
