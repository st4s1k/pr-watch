#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verdict {
    pub by: String,
    pub state: String,
    pub body: String,
}
