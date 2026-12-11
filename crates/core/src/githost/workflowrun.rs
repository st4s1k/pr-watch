#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkflowRun {
    pub id: String,
    pub name: String,
    pub status: String,
    pub conclusion: String,
    pub attempt: u32,
    pub head_sha: String,
    pub base_sha: String,
    pub event: String,
}
