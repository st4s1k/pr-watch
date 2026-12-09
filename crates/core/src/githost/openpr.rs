#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenPr {
    pub number: u64,
    pub title: String,
    pub by: String,
    pub head: String,
}
