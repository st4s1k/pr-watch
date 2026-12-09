use prw_core::session::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Build,
    Review,
    Others,
    Fix,
    Conflict,
    Check,
}

impl Step {
    pub const ALL: [Step; 6] = [
        Step::Build,
        Step::Review,
        Step::Fix,
        Step::Others,
        Step::Conflict,
        Step::Check,
    ];

    pub const GUARDED: [&'static str; 4] = ["push", "pr", "merge", "jira"];

    pub fn key(self) -> &'static str {
        match self {
            Step::Build => "build",
            Step::Review => "review",
            Step::Others => "others",
            Step::Fix => "fix",
            Step::Conflict => "conflict",
            Step::Check => "check",
        }
    }

    pub fn parse(key: &str) -> Option<Step> {
        Self::ALL.into_iter().find(|step| step.key() == key)
    }

    pub fn of(kind: Kind, private: bool) -> Option<Step> {
        match kind {
            Kind::Plan | Kind::Build | Kind::Local => Some(Step::Build),
            Kind::Review if private => Some(Step::Review),
            Kind::Review => Some(Step::Others),
            Kind::Fix => Some(Step::Fix),
            Kind::Conflict => Some(Step::Conflict),
            Kind::Check => Some(Step::Check),
            Kind::Chat | Kind::Watch | Kind::Mine => None,
        }
    }

    pub fn keys() -> String {
        Self::ALL.map(Step::key).join(", ")
    }
}

#[cfg(test)]
#[path = "tests/step.rs"]
mod tests;
