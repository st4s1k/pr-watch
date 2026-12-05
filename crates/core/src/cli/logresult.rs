#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogResult {
    pub call_id: String,
    pub text: String,
    pub error: bool,
}
