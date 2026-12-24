use prw_core::githost::remotepr::{Branch, RemotePr};
use prw_core::githost::{
    CommentSign, ContextSign, Keyed, MainRunsSign, PrBatch, PrSign, RepoDocument, RepoProbe,
    ReviewSign, ThreadSign,
};
use prw_core::HostError;

use super::mainruns::MainRunsAnswer;
use super::prquery::THREADS_FIRST;
use prw_types::commitsha::CommitSha;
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

#[derive(Deserialize)]
struct ProbeChunkAnswer {
    data: ProbeChunkData,
}

#[derive(Deserialize)]
struct ProbeChunkData {
    repository: Map<String, Value>,
}

pub(super) struct DocumentRead {
    pub doc: RepoDocument,
    pub next: Option<String>,
    pub runs: Result<MainRunsAnswer, HostError>,
}

pub(super) struct ProbeRead {
    pub probe: RepoProbe,
    pub next: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeTotal {
    #[serde(default)]
    total_count: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeThreadNode {
    #[serde(default)]
    id: String,
    #[serde(default)]
    is_resolved: bool,
    #[serde(default)]
    is_outdated: bool,
    #[serde(default)]
    comments: ProbeTotal,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeThreads {
    #[serde(default)]
    total_count: u64,
    #[serde(default)]
    nodes: Vec<ProbeThreadNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeCommentNode {
    #[serde(default)]
    id: String,
    #[serde(default)]
    is_minimized: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeComments {
    #[serde(default)]
    total_count: u64,
    #[serde(default)]
    nodes: Vec<ProbeCommentNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeReviewNode {
    #[serde(default)]
    id: String,
    #[serde(default)]
    state: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeReviews {
    #[serde(default)]
    total_count: u64,
    #[serde(default)]
    nodes: Vec<ProbeReviewNode>,
}

#[derive(Deserialize)]
#[serde(tag = "__typename", rename_all_fields = "camelCase")]
enum ProbeContext {
    CheckRun {
        #[serde(default)]
        name: String,
        #[serde(default)]
        status: String,
        #[serde(default)]
        conclusion: Option<String>,
    },
    StatusContext {
        #[serde(default)]
        context: String,
        #[serde(default)]
        state: String,
    },
    #[serde(other)]
    Other,
}

impl ProbeContext {
    fn into_sign(self) -> Option<ContextSign> {
        match self {
            ProbeContext::CheckRun {
                name,
                status,
                conclusion,
            } => Some(ContextSign {
                kind: "CheckRun".into(),
                name,
                status,
                conclusion: conclusion.unwrap_or_default(),
                state: String::new(),
            }),
            ProbeContext::StatusContext { context, state } => Some(ContextSign {
                kind: "StatusContext".into(),
                name: context,
                status: String::new(),
                conclusion: String::new(),
                state,
            }),
            ProbeContext::Other => None,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeContexts {
    #[serde(default)]
    total_count: u64,
    #[serde(default)]
    nodes: Vec<ProbeContext>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeRollup {
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    contexts: ProbeContexts,
}

impl ProbeRollup {
    fn into_parts(rollup: Option<ProbeRollup>) -> (String, u64, Vec<ContextSign>) {
        match rollup {
            Some(r) => (
                r.state.unwrap_or_default(),
                r.contexts.total_count,
                r.contexts
                    .nodes
                    .into_iter()
                    .filter_map(ProbeContext::into_sign)
                    .collect(),
            ),
            None => (String::new(), 0, Vec::new()),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeCommit {
    #[serde(default)]
    oid: Option<String>,
    #[serde(default)]
    status_check_rollup: Option<ProbeRollup>,
}

#[derive(Default, Deserialize)]
struct ProbeCommitNode {
    #[serde(default)]
    commit: ProbeCommit,
}

#[derive(Default, Deserialize)]
struct ProbeCommits {
    #[serde(default)]
    nodes: Vec<ProbeCommitNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbePr {
    #[serde(default)]
    number: PrNumber,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    head_ref_oid: String,
    #[serde(default)]
    base_ref_name: String,
    #[serde(default)]
    base_ref_oid: Option<String>,
    #[serde(default)]
    is_draft: bool,
    #[serde(default)]
    closed: bool,
    #[serde(default)]
    merged: bool,
    #[serde(default)]
    mergeable: String,
    #[serde(default)]
    merge_state_status: String,
    #[serde(default)]
    review_decision: Option<String>,
    #[serde(default)]
    review_requests: ProbeTotal,
    #[serde(default)]
    timeline_items: ProbeTotal,
    #[serde(default)]
    review_threads: ProbeThreads,
    #[serde(default)]
    comments: ProbeComments,
    #[serde(default)]
    reviews: ProbeReviews,
    #[serde(default)]
    commits: ProbeCommits,
}

impl ProbePr {
    fn into_sign(self, fallback: PrNumber) -> PrSign {
        let number = if self.number.get() > 0 {
            self.number
        } else {
            fallback
        };
        let head = self
            .commits
            .nodes
            .into_iter()
            .next()
            .map(|n| n.commit)
            .unwrap_or_default();
        let (rollup_state, contexts_total, contexts) =
            ProbeRollup::into_parts(head.status_check_rollup);
        PrSign {
            number,
            updated_at: self.updated_at,
            head_ref_oid: self.head_ref_oid,
            base_ref_name: self.base_ref_name,
            base_ref_oid: self.base_ref_oid.unwrap_or_default(),
            is_draft: self.is_draft,
            closed: self.closed,
            merged: self.merged,
            mergeable: self.mergeable,
            merge_state_status: self.merge_state_status,
            review_decision: self.review_decision.unwrap_or_default(),
            review_requests_total: self.review_requests.total_count,
            timeline_total: self.timeline_items.total_count,
            threads_total: self.review_threads.total_count,
            threads: self
                .review_threads
                .nodes
                .into_iter()
                .map(|t| ThreadSign {
                    id: t.id,
                    is_resolved: t.is_resolved,
                    is_outdated: t.is_outdated,
                    comments_total: t.comments.total_count,
                })
                .collect(),
            comments_total: self.comments.total_count,
            comments: self
                .comments
                .nodes
                .into_iter()
                .map(|c| CommentSign {
                    id: c.id,
                    is_minimized: c.is_minimized,
                })
                .collect(),
            reviews_total: self.reviews.total_count,
            reviews: self
                .reviews
                .nodes
                .into_iter()
                .map(|r| ReviewSign {
                    id: r.id,
                    state: r.state,
                })
                .collect(),
            commit_oid: head.oid.unwrap_or_default(),
            rollup_state,
            contexts_total,
            contexts,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeMainTarget {
    #[serde(default)]
    oid: Option<String>,
    #[serde(default)]
    status_check_rollup: Option<ProbeRollup>,
}

#[derive(Default, Deserialize)]
struct ProbeMainRuns {
    #[serde(default)]
    target: Option<ProbeMainTarget>,
}

impl ProbeMainRuns {
    fn into_sign(self) -> MainRunsSign {
        let Some(target) = self.target else {
            return MainRunsSign::default();
        };
        let (rollup_state, contexts_total, contexts) =
            ProbeRollup::into_parts(target.status_check_rollup);
        MainRunsSign {
            oid: target.oid.unwrap_or_default(),
            rollup_state,
            contexts_total,
            contexts,
        }
    }
}

#[derive(Deserialize)]
struct ProbeTip {
    oid: CommitSha,
}

#[derive(Deserialize)]
struct ProbeBranch {
    target: ProbeTip,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeMerged {
    #[serde(deserialize_with = "Option::deserialize")]
    head_ref: Option<ProbeBranch>,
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

    pub fn read_probe_prs(
        text: &str,
        numbers: &[PrNumber],
    ) -> Result<std::collections::HashMap<PrNumber, PrSign>, serde_json::Error> {
        let mut parsed: ProbeChunkAnswer = serde_json::from_str(text)?;
        Self::parse_probe_prs(&mut parsed.data.repository, numbers)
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

    fn parse_probe_prs(
        pulls: &mut Map<String, Value>,
        numbers: &[PrNumber],
    ) -> Result<std::collections::HashMap<PrNumber, PrSign>, serde_json::Error> {
        let mut prs = std::collections::HashMap::new();
        for number in numbers {
            if let Some(node) = pulls.remove(&format!("pr{number}")) {
                if !node.is_null() {
                    let parsed: ProbePr = serde_json::from_value(node)?;
                    prs.insert(*number, parsed.into_sign(*number));
                }
            }
        }
        Ok(prs)
    }

    fn probe_prs(
        &mut self,
        numbers: &[PrNumber],
    ) -> Result<std::collections::HashMap<PrNumber, PrSign>, serde_json::Error> {
        Self::parse_probe_prs(&mut self.batch.pulls, numbers)
    }

    fn probe_merged(
        &mut self,
        merged: &[PrNumber],
    ) -> Result<std::collections::HashMap<PrNumber, Option<CommitSha>>, serde_json::Error> {
        let mut merged_tips = std::collections::HashMap::new();
        for number in merged {
            match self.batch.pulls.remove(&format!("m{number}")) {
                None => {}
                Some(Value::Null) => {
                    merged_tips.insert(*number, None);
                }
                Some(node) => {
                    let parsed: ProbeMerged = serde_json::from_value(node)?;
                    merged_tips.insert(*number, parsed.head_ref.map(|branch| branch.target.oid));
                }
            }
        }
        Ok(merged_tips)
    }

    pub fn probe(
        mut self,
        numbers: &[PrNumber],
        merged: &[PrNumber],
    ) -> Result<ProbeRead, serde_json::Error> {
        let page: OpenNodes = match self.batch.pulls.remove("pullRequests") {
            Some(value) => serde_json::from_value(value)?,
            None => return Err(serde_json::Error::custom("no pullRequests key")),
        };
        let (open, next) = Self::extract_open(page);
        let pushed_at = self
            .batch
            .pulls
            .remove("pushedAt")
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default();
        let main_runs = match self.batch.pulls.remove("mainRuns") {
            Some(value) if !value.is_null() => {
                serde_json::from_value::<ProbeMainRuns>(value)?.into_sign()
            }
            _ => MainRunsSign::default(),
        };
        let prs = self.probe_prs(numbers)?;
        let merged_tips = self.probe_merged(merged)?;
        let (main, main_sha) = match self.batch.default_branch_ref {
            Some(branch) => (
                branch.name,
                branch.target.and_then(|commit| commit.oid.parse().ok()),
            ),
            None => (String::new(), None),
        };
        Ok(ProbeRead {
            probe: RepoProbe {
                main,
                main_sha,
                pushed_at,
                open,
                main_runs,
                prs,
                merged_tips,
            },
            next,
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
