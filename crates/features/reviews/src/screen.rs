use prw_core::session::client::Client;
use prw_core::statedir::StateDir;

pub(crate) struct Screen;

impl Screen {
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
