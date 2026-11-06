//! A pass's session as it shows now.
use std::path::Path;

use prw_core::session::client;

/// The lines of the session's screen; none when the session cannot say.
pub(crate) fn lines(state_dir: &Path, id: &str) -> Vec<String> {
    let screen = client::screen(state_dir, id).unwrap_or_default();
    screen["lines"]
        .as_array()
        .map(|lines| {
            lines
                .iter()
                .filter_map(|line| line.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}
