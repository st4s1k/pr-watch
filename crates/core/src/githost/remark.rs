#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remark {
    pub id: u64,
    pub by: String,
    pub body: String,
}
