#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Shell(String),
    Read(String),
    ReadMany(Vec<String>),
    Write(String),
    Server(String),
    WebFetch(String),
    Asks,
    Task,
    Helper,
    KeptOff,
    Other(String),
    Refused(String),
}
