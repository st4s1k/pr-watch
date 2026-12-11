#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunFilter {
    pub branch: Option<String>,
    pub workflow: Option<String>,
    pub head: Option<String>,
}
