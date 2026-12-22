use crate::cmds::systemsrun::{Step, COPY};
use crate::error::Error;
use crate::github::Github;
use reqwest::Method;
use serde_json::{json, Value};
use std::time::Duration;

const HOST: &str = "github.com";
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
            steps: job["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|step| Step {
                    name: word(step, "name"),
                    conclusion: word(step, "conclusion"),
                })
                .collect(),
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
        let json = self.read(&format!(
            "workflows/{workflow}/runs?head_sha={commit}&branch={branch}&per_page=20"
        ))?;
        Ok(list(&json, "workflow_runs")?
            .iter()
            .filter(|run| {
                run["head_branch"]
                    .as_str()
                    .is_none_or(|head| head == branch)
            })
            .filter_map(id_of)
            .collect())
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

    pub fn log(&self, job: &str) -> Result<String, Error> {
        self.github
            .get(HOST, &path(&format!("jobs/{job}/logs")), LOG_WAIT)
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
        Ok(serde_json::from_str(&printed)?)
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

fn id_of(value: &Value) -> Option<String> {
    value["id"]
        .as_u64()
        .map(|id| id.to_string())
        .or_else(|| value["id"].as_str().map(String::from))
}
