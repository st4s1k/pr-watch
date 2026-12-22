use prw_types::statedir::StateDir;

pub const DETAIL_MAX: usize = 4000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

impl ErrorSeverity {
    pub const fn word(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Critical => "critical",
        }
    }
}

pub struct ErrorNote {
    pub source: String,
    pub severity: ErrorSeverity,
    pub message: String,
    pub detail: Option<String>,
    pub use_caller: bool,
    pub quiet: bool,
    pub key: Option<String>,
    pub occurrence: Option<String>,
}

pub trait ErrorReporter {
    fn report(&self, state_dir: &StateDir, note: ErrorNote);
    fn recovered(&self, state_dir: &StateDir, source: &str);
    fn infos_superseded(
        &self,
        state_dir: &StateDir,
        source: &str,
        kept_key: &str,
        message_globs: &[&str],
    );
}
