//! A pass's session as it shows now.
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;

/// A pass's session screen.
pub(crate) struct Screen;

impl Screen {
    /// The lines of the session's screen; none when the session cannot say.
    pub(crate) fn lines(state_dir: &StateDir, id: &str) -> Vec<String> {
        let screen = Client::new(state_dir).screen(id).unwrap_or_default();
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
}
