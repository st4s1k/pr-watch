#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginStatus {
    SignedIn(String, Option<i64>),
    SignedOut(String),
    NoAnswer(String),
}

impl LoginStatus {
    pub fn problem(self) -> Option<String> {
        match self {
            LoginStatus::SignedIn(_, _) | LoginStatus::NoAnswer(_) => None,
            LoginStatus::SignedOut(why) => Some(why),
        }
    }

    pub fn is_answer(&self) -> bool {
        !matches!(self, LoginStatus::NoAnswer(_))
    }
}
