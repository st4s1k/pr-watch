#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Shell(String),
    Read(String),
    Write(String),
    Server(String),
    Asks,
    Helper,
    Schedule,
    Other(String),
}
