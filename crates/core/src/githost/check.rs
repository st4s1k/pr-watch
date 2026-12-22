use super::remotepr::Context;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub status: String,
    pub conclusion: String,
    pub url: String,
    pub required: bool,
}

impl Check {
    pub fn is_red(conclusion: &str) -> bool {
        matches!(
            conclusion,
            "FAILURE" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE" | "ERROR"
        )
    }
}

impl From<&Context> for Check {
    fn from(context: &Context) -> Check {
        let conclusion = match context {
            Context::CheckRun { .. } => context.conclusion(),
            Context::StatusContext { .. } => context.state(),
        };
        Check {
            name: context.name().into(),
            status: context.status().into(),
            conclusion: conclusion.into(),
            url: context.url().into(),
            required: context.required(),
        }
    }
}

#[cfg(test)]
#[path = "../tests/check.rs"]
mod tests;
