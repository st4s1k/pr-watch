// A program on PATH, by name. Used by setup (cmds/devsetup/) and by `Node::find`.
use std::path::PathBuf;

/// Where a program is looked up
pub struct Which;

impl Which {
    /// The first program of that name on PATH
    pub fn on_path(name: &str) -> Option<PathBuf> {
        std::env::split_paths(&std::env::var_os("PATH")?)
            .map(|d| d.join(name))
            .find(|p| p.is_file())
    }
}
