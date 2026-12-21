use prw_core::githost::remotepr::{HeadCommit, RemotePr};
use prw_core::HostError;
use prw_types::prkey::PrNumber;
use serde::de::Error as _;
use serde::Deserialize;

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    repository: Repository,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    pull_request: Pull,
}

#[derive(Deserialize)]
struct Pull {
    commits: Commits,
}

#[derive(Deserialize)]
struct Commits {
    nodes: Vec<HeadCommit>,
}

pub(super) struct ChecksPage;

impl ChecksPage {
    pub const MOST: usize = 20;

    pub fn add(number: PrNumber, pull: &mut RemotePr, text: &str) -> Result<(), HostError> {
        Self::read(text)
            .and_then(|head| pull.add_checks(head.commit))
            .map_err(|why| HostError::Garbled {
                what: format!("GitHub's answer for PR {number}"),
                why,
            })
    }

    pub fn too_many(number: PrNumber) -> HostError {
        HostError::Said(format!("PR {number} has more checks than are read"))
    }

    fn read(text: &str) -> Result<HeadCommit, serde_json::Error> {
        let answer: Answer = serde_json::from_str(text)?;
        answer
            .data
            .repository
            .pull_request
            .commits
            .nodes
            .into_iter()
            .next()
            .ok_or_else(|| serde_json::Error::custom("no head commit"))
    }
}
