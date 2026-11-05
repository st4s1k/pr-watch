//! Can this computer reach GitHub and Claude? One look per host the repos live on, through gh; Claude's servers only
//! while its login check fails (`claudenet`). Only a failure that says the network is gone pauses the loop; any other
//! failure (a login, a repo) is the check's own to report.
use std::path::Path;
use std::time::Duration;

use prw_core::claudenet;
use prw_core::gh::{Failed, Gh};
use prw_core::settings;

const LIMIT: Duration = Duration::from_secs(15);

/// What gh says when the network is gone.
const NETWORK: [&str; 11] = [
    "error connecting",
    "dial tcp",
    "no such host",
    "could not resolve",
    "connection refused",
    "connection reset",
    "network is unreachable",
    "i/o timeout",
    "timed out",
    "tls handshake",
    "unable to connect",
];

/// A place this Mac cannot reach: the loop pauses until it answers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    GitHub,
    Claude,
}

impl Place {
    pub fn name(self) -> &'static str {
        match self {
            Place::GitHub => "GitHub",
            Place::Claude => "Claude",
        }
    }

    /// The pause's one line.
    pub fn text(self) -> String {
        format!("paused: can't reach {}", self.name())
    }
}

/// What the loop waits for: GitHub, else Claude (its login fails and its servers do not answer), else nothing.
pub fn waiting_for(state_dir: &Path) -> Option<Place> {
    if github_gone(state_dir) {
        Some(Place::GitHub)
    } else if claudenet::gone(state_dir) {
        Some(Place::Claude)
    } else {
        None
    }
}

/// True when a host of the watched repos does not answer.
fn github_gone(state_dir: &Path) -> bool {
    let repos = settings::watched(state_dir);
    let Ok(gh) = Gh::find() else {
        return false;
    };
    let mut hosts: Vec<&str> = repos.iter().map(|repo| repo.host.as_str()).collect();
    hosts.sort_unstable();
    hosts.dedup();
    hosts.into_iter().any(
        |host| match gh.call(host, &["api".into(), "rate_limit".into()], LIMIT) {
            Ok(_) => false,
            Err(failed) => is_network(&failed),
        },
    )
}

/// True when gh failed because the network is gone: a pause, not an error.
pub fn is_network(failed: &Failed) -> bool {
    match failed {
        Failed::TimedOut => true,
        Failed::Said(why) => {
            let why = why.to_lowercase();
            NETWORK.iter().any(|words| why.contains(words))
        }
    }
}
