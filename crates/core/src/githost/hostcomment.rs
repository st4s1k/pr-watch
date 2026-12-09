#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostComment {
    pub id: u64,
    pub by: Option<String>,
    pub body: String,
}
