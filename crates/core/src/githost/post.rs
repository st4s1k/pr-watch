#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Post {
    pub node: String,
    pub id: Option<u64>,
    pub by: Option<String>,
    pub state: String,
    pub hidden: bool,
    pub body: String,
}
