#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub state: String,
    pub author: String,
    pub base: String,
    pub body: String,
    pub requested: Vec<String>,
}
