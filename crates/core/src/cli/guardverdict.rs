pub enum GuardVerdict {
    Allow,
    Heavy(String),
    Lent,
    Plain,
    Deny(String),
}
