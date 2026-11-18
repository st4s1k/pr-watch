//! Why the guard refused or could not read a call (the pattern: `crates/features/firstrun/src/error.rs`). The words
//! are what the session hears, so a test holds them.

/// What the guard says to a session, or why it could not decide.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// One line a session hears: what is refused and what to do instead.
    #[error("{0}")]
    Refused(String),
    /// A step kept off on purpose (`keptoff`), with its line.
    #[error("{0}")]
    KeptOff(&'static str),
    /// A prw word typed with a form it does not take: the line names the forms it takes.
    #[error("{0}")]
    WrongForm(String),
    /// A `$` or a backtick inside double quotes.
    #[error("a $ or backtick inside double quotes is expanded by the shell: use single quotes")]
    Expands,
    /// Refused for its shell form: a pipe, `&&`, `;`, a redirect, `(`, `)`, a quote not closed.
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
