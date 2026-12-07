use super::Message;

#[derive(Debug, thiserror::Error)]
pub enum MessageError {
    #[error(transparent)]
    Unread(#[from] serde_json::Error),
    #[error("version {0} is not A2UI {version}", version = Message::VERSION)]
    OtherVersion(String),
}
