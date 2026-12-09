#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadTalk {
    pub resolved: bool,
    pub said: Vec<(String, i64)>,
    pub bodies: Vec<String>,
}
