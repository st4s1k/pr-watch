use std::collections::HashMap;

use prw_core::githost::CheckRun;
use prw_core::HostError;
use prw_types::commitsha::CommitSha;
use serde::Deserialize;
use serde_json::Value;

use super::fields::Fields;

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    repository: Repository,
}

#[derive(Deserialize)]
struct Repository {
    object: Option<Commit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Commit {
    status_check_rollup: Option<Rollup>,
}

#[derive(Deserialize)]
struct Rollup {
    contexts: Contexts,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contexts {
    page_info: PageInfo,
    nodes: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tip {
    oid: CommitSha,
    status_check_rollup: Option<Rollup>,
}

#[derive(PartialEq, Eq, Hash)]
struct Attempt {
    app: String,
    workflow: String,
    name: String,
}

#[derive(Deserialize)]
struct Main {
    target: Tip,
}

pub(super) struct RunsPage {
    nodes: Vec<Value>,
    next: Option<String>,
}

pub(super) struct MainRunsAnswer {
    oid: CommitSha,
    nodes: Vec<Value>,
    next: Option<String>,
}

impl MainRunsAnswer {
    pub fn first(value: Option<Value>) -> Result<MainRunsAnswer, HostError> {
        let value = value
            .filter(|value| !value.is_null())
            .ok_or_else(|| HostError::Said("no branch main".into()))?;
        let main: Main = serde_json::from_value(value).map_err(|why| HostError::Garbled {
            what: "GitHub's checks of main".into(),
            why,
        })?;
        let page = Self::split(main.target.status_check_rollup);
        Ok(MainRunsAnswer {
            oid: main.target.oid,
            nodes: page.nodes,
            next: page.next,
        })
    }

    pub fn page(text: &str) -> Result<RunsPage, serde_json::Error> {
        let answer: Answer = serde_json::from_str(text)?;
        Ok(Self::split(
            answer
                .data
                .repository
                .object
                .and_then(|commit| commit.status_check_rollup),
        ))
    }

    pub fn add(&mut self, page: RunsPage) {
        self.nodes.extend(page.nodes);
        self.next = page.next;
    }

    pub fn oid(&self) -> &CommitSha {
        &self.oid
    }

    pub fn next(&self) -> Option<&str> {
        self.next.as_deref()
    }

    pub fn runs(self) -> Vec<CheckRun> {
        let mut at: HashMap<Attempt, usize> = HashMap::new();
        let mut runs: Vec<CheckRun> = Vec::new();
        for node in self
            .nodes
            .iter()
            .filter(|node| node["__typename"] == "CheckRun")
        {
            let node = Fields(node);
            let run = self.run(&node);
            let suite = node.get("checkSuite");
            let key = Attempt {
                app: suite.get("app").text("slug"),
                workflow: suite.get("workflowRun").get("workflow").text("name"),
                name: node.text("name"),
            };
            match at.get(&key) {
                Some(&held) if !Self::newer(&run, &runs[held]) => {}
                Some(&held) => runs[held] = run,
                None => {
                    at.insert(key, runs.len());
                    runs.push(run);
                }
            }
        }
        runs
    }

    fn split(rollup: Option<Rollup>) -> RunsPage {
        match rollup {
            Some(Rollup { contexts }) => {
                let next = contexts
                    .page_info
                    .has_next_page
                    .then_some(contexts.page_info.end_cursor)
                    .flatten();
                RunsPage {
                    nodes: contexts.nodes,
                    next,
                }
            }
            None => RunsPage {
                nodes: Vec::new(),
                next: None,
            },
        }
    }

    fn newer(run: &CheckRun, held: &CheckRun) -> bool {
        run.started.is_empty() || (!held.started.is_empty() && run.started >= held.started)
    }

    fn run(&self, node: &Fields<'_>) -> CheckRun {
        CheckRun {
            name: node.some_text("name"),
            url: node.some_text("detailsUrl"),
            status: node.text("status"),
            conclusion: node.text("conclusion"),
            sha: self.oid.as_str().to_string(),
            started: node.text("startedAt"),
            completed: node.text("completedAt"),
        }
    }
}
