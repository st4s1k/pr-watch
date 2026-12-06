#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginStatus {
    SignedIn(String),
    SignedOut(String),
}

impl LoginStatus {
    pub fn problem(self) -> Option<String> {
        match self {
            LoginStatus::SignedIn(_) => None,
            LoginStatus::SignedOut(why) => Some(why),
        }
    }
}
