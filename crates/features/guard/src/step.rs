use prw_core::session::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Build,
    Review,
    Others,
    Fix,
    Conflict,
    Check,
}

impl StepKind {
    pub const ALL: [StepKind; 6] = [
        StepKind::Build,
        StepKind::Review,
        StepKind::Fix,
        StepKind::Others,
        StepKind::Conflict,
        StepKind::Check,
    ];

    pub const GUARDED: [&'static str; 4] = ["push", "pr", "merge", "jira"];

    pub fn key(self) -> &'static str {
        match self {
            StepKind::Build => "build",
            StepKind::Review => "review",
            StepKind::Others => "others",
            StepKind::Fix => "fix",
            StepKind::Conflict => "conflict",
            StepKind::Check => "check",
        }
    }

    pub fn parse(key: &str) -> Option<StepKind> {
        Self::ALL.into_iter().find(|step| step.key() == key)
    }

    pub fn of(kind: Kind, private: bool) -> Option<StepKind> {
        match kind {
            Kind::Plan | Kind::Build | Kind::Local => Some(StepKind::Build),
            Kind::Review if private => Some(StepKind::Review),
            Kind::Review => Some(StepKind::Others),
            Kind::Fix => Some(StepKind::Fix),
            Kind::Conflict => Some(StepKind::Conflict),
            Kind::Check => Some(StepKind::Check),
            Kind::Chat | Kind::Watch | Kind::Mine => None,
        }
    }

    pub fn keys() -> String {
        Self::ALL.map(StepKind::key).join(", ")
    }
}

#[cfg(test)]
#[path = "tests/step.rs"]
mod tests;
