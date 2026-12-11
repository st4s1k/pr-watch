#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verdict {
    pub id: u64,
    pub by: String,
    pub state: String,
    pub body: String,
}
