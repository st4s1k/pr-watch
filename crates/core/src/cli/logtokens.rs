#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogTokens {
    pub model: String,
    pub input: u64,
    pub cache_read: u64,
    pub cache_creation: u64,
    pub cache_creation_1h: u64,
    pub output: u64,
    pub message_key: String,
}
