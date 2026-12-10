#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignInRefused {
    Refused,
    Lacks(Vec<String>),
    Unreached(String),
    Unsaved(String),
}
