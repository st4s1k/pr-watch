use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BundleError {
    Usage(String),
    Failed(String),
}

impl BundleError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Usage(_) => 2,
            Self::Failed(_) => 1,
        }
    }
}

impl fmt::Display for BundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(msg) | Self::Failed(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for BundleError {}
