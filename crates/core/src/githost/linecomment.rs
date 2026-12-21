#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineComment {
    pub id: u64,
    pub review: u64,
    pub path: String,
    pub line: i64,
    pub by: String,
    pub body: String,
}
