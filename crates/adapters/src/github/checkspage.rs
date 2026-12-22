use prw_core::githost::remotepr::{Checked, HeadCommit};
use prw_core::HostError;
use prw_types::prkey::PrNumber;
use serde::de::Error as _;
use serde::Deserialize;
use serde_json::Value;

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

impl Commits {
    fn head(self) -> Option<Checked> {
        self.nodes.into_iter().next().map(|head| head.commit)
    }
}

pub(super) struct ChecksPage;

impl ChecksPage {
    pub const MOST: usize = 20;

    pub fn first(number: PrNumber, view: &Value) -> Result<Option<Checked>, HostError> {
        Self::first_head(view).map_err(|why| Self::garbled(number, why))
    }

    pub fn add(number: PrNumber, head: &mut Checked, text: &str) -> Result<(), HostError> {
        Self::read(text)
            .and_then(|page| head.add_checks(page))
            .map_err(|why| Self::garbled(number, why))
    }

    pub fn too_many(of: &str) -> HostError {
        HostError::Said(format!("{of} has more checks than are read"))
    }

    fn garbled(number: PrNumber, why: serde_json::Error) -> HostError {
        HostError::Garbled {
            what: format!("GitHub's answer for PR {number}"),
            why,
        }
    }

    fn first_head(view: &Value) -> Result<Option<Checked>, serde_json::Error> {
        let head = Commits::deserialize(&view["commits"])?.head();
        if let Some(head) = &head {
            head.check()?;
        }
        Ok(head)
    }

    fn read(text: &str) -> Result<Checked, serde_json::Error> {
        let answer: Answer = serde_json::from_str(text)?;
        answer
            .data
            .repository
            .pull_request
            .commits
            .head()
            .ok_or_else(|| serde_json::Error::custom("no head commit"))
    }
}
