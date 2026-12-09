#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineComment {
    pub path: String,
    pub line: i64,
    pub by: String,
    pub body: String,
}
