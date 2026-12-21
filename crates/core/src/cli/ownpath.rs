use std::path::{Path, PathBuf};

use prw_types::hostpath::HostPath;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnPath {
    ToolOutput,
    Scratchpad,
}

impl OwnPath {
    pub(crate) fn in_roots(resolved: &Path, roots: &[PathBuf]) -> bool {
        roots.iter().any(|root| HostPath::is_under(resolved, root))
    }
}
