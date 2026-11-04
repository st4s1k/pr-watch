//! Can this computer reach GitHub? One look per host the repos live on, through gh. Only a failure that says the
//! network is gone pauses the loop; any other failure (a login, a repo) is the check's own to report.
use std::path::Path;
use std::time::Duration;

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

/// True when a host of the watched repos does not answer.
pub fn unreachable(state_dir: &Path) -> bool {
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
