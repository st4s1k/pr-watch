pub enum GuardVerdict {
    Heavy(String),
    Lent,
    Plain,
    Deny(String),
}
