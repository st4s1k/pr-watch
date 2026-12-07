#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardReply {
    pub code: u8,
    pub stdout: Option<String>,
    pub stderr: Option<String>,
}
