#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("gh is not installed")]
    NoGh,
    #[error("gh cannot run: {0}")]
    GhRun(#[from] std::io::Error),
    #[error(transparent)]
    Github(#[from] prw_core::GithubError),
    #[error("{0}")]
    Settings(#[from] prw_settings::Error),
    #[error("{0}")]
    Skills(#[from] prw_install::SkillsError),
    #[error("{0}")]
    FirstCheck(String),
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
