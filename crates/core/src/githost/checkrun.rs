#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckRun {
    pub name: Option<String>,
    pub url: Option<String>,
    pub status: String,
    pub conclusion: String,
    pub sha: String,
    pub started: String,
    pub completed: String,
}
