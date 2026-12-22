use crate::error::Error;
use crate::github::Github;
use crate::githubrun::{Step, COPY};
use reqwest::Method;
use serde_json::{json, Value};
use std::time::Duration;

pub const HOST: &str = "github.com";
const API_WAIT: Duration = Duration::from_secs(60);
const LOG_WAIT: Duration = Duration::from_secs(120);

pub struct Job {
    pub id: String,
    pub name: String,
    pub done: bool,
    pub conclusion: String,
    pub steps: Vec<Step>,
}

pub struct EndedRun {
    pub conclusion: String,
    pub jobs: Vec<Job>,
}

impl Job {
    fn of(job: &Value) -> Job {
        Job {
            id: id_of(job).unwrap_or_default(),
            name: word(job, "name"),
            done: job["status"] == "completed",
            conclusion: word(job, "conclusion"),
            steps: Step::all_of(job),
        }
    }
}

pub struct ActionsApi {
    github: Github,
}

impl Default for ActionsApi {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionsApi {
    pub fn new() -> Self {
        Self {
            github: Github::new(),
        }
    }

    pub fn runs(&self, workflow: &str, commit: &str, branch: &str) -> Result<Vec<String>, Error> {
        let query = format!("head_sha={commit}&branch={branch}&per_page=20");
        Ok(self
            .runs_of(workflow, &query)?
            .iter()
            .filter(|run| {
                run["head_branch"]
                    .as_str()
                    .is_none_or(|head| head == branch)
            })
            .filter_map(id_of)
            .collect())
    }

    pub fn runs_of(&self, workflow: &str, query: &str) -> Result<Vec<Value>, Error> {
        let json = self.read(&format!("workflows/{workflow}/runs?{query}"))?;
        list(&json, "workflow_runs").cloned()
    }

    pub fn jobs(&self, run: &str) -> Result<Vec<Job>, Error> {
        let json = self.read(&format!("runs/{run}/jobs?per_page=100"))?;
        Ok(list(&json, "jobs")?.iter().map(Job::of).collect())
    }

    pub fn ended(&self, run: &str) -> Result<Option<EndedRun>, Error> {
        let state = self.read(&format!("runs/{run}"))?;
        if state["status"] != "completed" {
            return Ok(None);
        }
        Ok(Some(EndedRun {
            conclusion: word(&state, "conclusion"),
            jobs: self.jobs(run)?,
        }))
    }

    pub fn log(&self, job: &str) -> Result<Option<String>, Error> {
        self.github
            .get_optional(HOST, &path(&format!("jobs/{job}/logs")), LOG_WAIT)
    }

    pub fn variable(&self, name: &str) -> Result<Option<String>, Error> {
        let path = path(&format!("variables/{name}"));
        let Some(printed) = self.github.get_optional(HOST, &path, API_WAIT)? else {
            return Ok(None);
        };
        let variable: Value = serde_json::from_str(&printed)?;
        variable["value"]
            .as_str()
            .map(|value| Some(value.to_string()))
            .ok_or_else(|| Error::Unread(format!("GitHub {path}: no value")))
    }

    pub fn dispatch(&self, workflow: &str, branch: &str, inputs: &Value) -> Result<(), Error> {
        self.post(
            &format!("workflows/{workflow}/dispatches"),
            Some(&json!({ "ref": branch, "inputs": inputs })),
        )
    }

    pub fn cancel(&self, run: &str) -> Result<(), Error> {
        self.post(&format!("runs/{run}/cancel"), None)
    }

    pub fn rerun_failed(&self, run: &str) -> Result<(), Error> {
        self.post(&format!("runs/{run}/rerun-failed-jobs"), None)
    }

    fn read(&self, what: &str) -> Result<Value, Error> {
        let printed = self.github.get(HOST, &path(what), API_WAIT)?;
        serde_json::from_str(&printed)
            .map_err(|why| Error::Unread(format!("bad github json: {why}")))
    }

    fn post(&self, what: &str, body: Option<&Value>) -> Result<(), Error> {
        self.github
            .write(HOST, Method::POST, &path(what), body, API_WAIT)
            .map(|_| ())
    }
}

fn path(what: &str) -> String {
    format!("repos/{COPY}/actions/{what}")
}

fn list<'a>(json: &'a Value, key: &str) -> Result<&'a Vec<Value>, Error> {
    json[key]
        .as_array()
        .ok_or_else(|| Error::Unread(format!("GitHub's answer has no {key}")))
}

fn word(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").to_string()
}

pub fn id_of(value: &Value) -> Option<String> {
    value["id"]
        .as_u64()
        .map(|id| id.to_string())
        .or_else(|| value["id"].as_str().map(String::from))
}
