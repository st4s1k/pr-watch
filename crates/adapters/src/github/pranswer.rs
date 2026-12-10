use prw_core::githost::remotepr::{Branch, RemotePr};
use prw_core::githost::{Keyed, PrBatch};
use prw_core::HostError;
use prw_types::prkey::PrNumber;
use serde::de::Error as _;
use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    repository: Batch,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Batch {
    #[serde(deserialize_with = "Option::deserialize")]
    default_branch_ref: Option<Branch>,
    #[serde(flatten)]
    pulls: Map<String, Value>,
}

pub(super) struct PrAnswer {
    batch: Batch,
}

impl PrAnswer {
    pub fn read(text: &str) -> Result<PrAnswer, serde_json::Error> {
        serde_json::from_str::<Answer>(text).map(|answer| PrAnswer {
            batch: answer.data.repository,
        })
    }

    pub fn batch(self, numbers: &[PrNumber]) -> PrBatch {
        let prs = numbers
            .iter()
            .map(|number| Keyed {
                key: *number,
                result: self.pr(*number),
            })
            .collect();
        let (main, main_sha) = match self.batch.default_branch_ref {
            Some(branch) => (
                branch.name,
                branch.target.and_then(|commit| commit.oid.parse().ok()),
            ),
            None => (String::new(), None),
        };
        PrBatch {
            main,
            main_sha,
            prs,
        }
    }

    fn pr(&self, number: PrNumber) -> Result<Option<RemotePr>, HostError> {
        let cut = |why| HostError::Garbled {
            what: format!("GitHub's answer for PR {number}"),
            why,
        };
        match self.batch.pulls.get(&format!("pr{number}")) {
            Some(Value::Null) => Ok(None),
            Some(node) => RemotePr::read(node).map(Some).map_err(cut),
            None => Err(cut(serde_json::Error::custom(format!("no pr{number} key")))),
        }
    }
}

#[cfg(test)]
#[path = "tests/pranswer.rs"]
mod tests;
