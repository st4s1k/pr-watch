#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Shell(String),
    Read(String),
    Write(String),
    Server(String),
    Asks,
    Task,
    Helper,
    Schedule,
    Other(String),
}
