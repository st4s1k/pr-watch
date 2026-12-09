#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    NoGap(String),
    #[error("{0}")]
    KeptOff(String),
    #[error("{0} can write a file or run a command; leave it out")]
    DeniedOption(String),
    #[error("{0}. Ask there with ticket-workflow chat")]
    ChatOnly(String),
    #[error("{0}")]
    WrongForm(String),
    #[error("a $ or backtick inside double quotes is expanded by the shell: use single quotes")]
    Expands,
    #[error("{0}")]
    Shell(String),
    #[error("it could not read this call ({0})")]
    Stdin(#[from] std::io::Error),
    #[error("it could not read this call ({0})")]
    Call(#[source] serde_json::Error),
    #[error("its limits cannot be read ({0})")]
    Limits(#[source] serde_json::Error),
    #[error("{kind} is no kind of session ({names})")]
    NoKind { kind: String, names: String },
}

impl From<String> for Error {
    fn from(line: String) -> Error {
        Error::Refused(line)
    }
}

impl From<&str> for Error {
    fn from(line: &str) -> Error {
        Error::Refused(line.into())
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
