use prw_core::githost::remotepr::{Branch, RemotePr};
use prw_core::githost::{Keyed, PrBatch, RepoDocument};
use prw_core::HostError;

use super::mainruns::MainRunsAnswer;
use super::prquery::THREADS_FIRST;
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenNodes {
    page_info: PageInfo,
    nodes: Vec<OpenNumberNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
struct OpenNumberNode {
    number: PrNumber,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenRepo {
    pull_requests: OpenNodes,
}

#[derive(Deserialize)]
struct OpenAnswer {
    data: OpenData,
}

#[derive(Deserialize)]
struct OpenData {
    repository: OpenRepo,
}

pub(super) struct DocumentRead {
    pub doc: RepoDocument,
    pub next: Option<String>,
    pub runs: Result<MainRunsAnswer, HostError>,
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

    pub fn read_open_page(
        text: &str,
    ) -> Result<(Vec<PrNumber>, Option<String>), serde_json::Error> {
        let parsed: OpenAnswer = serde_json::from_str(text)?;
        Ok(Self::extract_open(parsed.data.repository.pull_requests))
    }

    fn extract_open(page: OpenNodes) -> (Vec<PrNumber>, Option<String>) {
        let numbers = page
            .nodes
            .into_iter()
            .filter(|node| node.number.get() > 0)
            .map(|node| node.number)
            .collect();
        let next = page
            .page_info
            .has_next_page
            .then_some(page.page_info.end_cursor)
            .flatten();
        (numbers, next)
    }

    pub fn document(
        mut self,
        numbers: &[PrNumber],
        ticket_keys: usize,
        read_names: impl Fn(&Value) -> Vec<String>,
    ) -> Result<DocumentRead, serde_json::Error> {
        let page: OpenNodes = match self.batch.pulls.remove("pullRequests") {
            Some(value) => serde_json::from_value(value)?,
            None => return Err(serde_json::Error::custom("no pullRequests key")),
        };
        let (open, next) = Self::extract_open(page);
        let mut branches: Vec<String> = (0..ticket_keys)
            .filter_map(|at| self.batch.pulls.remove(&format!("k{at}")))
            .flat_map(|value| read_names(&value))
            .collect();
        branches.sort();
        branches.dedup();
        let runs = MainRunsAnswer::first(self.batch.pulls.remove("mainRuns"));
        let batch = self.batch(numbers);
        Ok(DocumentRead {
            doc: RepoDocument {
                open,
                batch,
                branches,
                ..RepoDocument::default()
            },
            next,
            runs,
        })
    }

    pub fn long_threads(&self, numbers: &[PrNumber]) -> Vec<PrNumber> {
        numbers
            .iter()
            .copied()
            .filter(|number| {
                self.batch
                    .pulls
                    .get(&format!("pr{number}"))
                    .and_then(|node| node["reviewThreads"]["totalCount"].as_u64())
                    .is_some_and(|total| total > THREADS_FIRST)
            })
            .collect()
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
