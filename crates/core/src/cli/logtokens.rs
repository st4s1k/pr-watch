#[derive(Clone, Debug, PartialEq)]
pub struct LogTokens {
    pub model: String,
    pub input: f64,
    pub cache_read: f64,
    pub cache_creation: f64,
    pub cache_creation_1h: f64,
    pub output: f64,
    pub message_key: String,
}
