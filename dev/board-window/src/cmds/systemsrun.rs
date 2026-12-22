use super::brokentests::Broken;
use super::systemsday::{system_of, SILENT, SYSTEMS, WAIT_MINUTES};
use super::systemtest::runs_of_commit;
use crate::github::Github;
use crate::queue::Queue;
use lazy_regex::regex;
use reqwest::Method;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const COPY: &str = "st4s1k/pr-watch";
const HOST: &str = "github.com";
const WAIT: u64 = WAIT_MINUTES * 60;
const FIND: u64 = 120;
const EVERY: u64 = 30;
const TESTS_FAILED: &str = "test run failed";

pub struct Step {
    pub name: String,
    pub conclusion: String,
}

pub fn first_error(steps: &[Step], log: &str) -> String {
    let step = steps
        .iter()
        .find(|s| s.conclusion == "failure")
        .map_or("", |s| s.name.as_str());
    let lines: Vec<String> = log
        .split('\n')
        .map(|l| regex!(r"^\S+Z\s+").replace(l, "").trim_end().to_string())
        .collect();
    let what = match lines.iter().position(|l| l.starts_with("error")) {
        Some(at) => {
            let place = lines
                .iter()
                .skip(at + 1)
                .take(5)
                .find(|l| l.trim_start().starts_with("-->"));
            let file = place.map(|l| {
                regex!(r"(:\d+):\d+$")
                    .replace(l.trim_start().trim_start_matches("-->").trim_start(), "$1")
                    .to_string()
            });
            let error = regex!(r"^error(\[\w+\])?:\s*")
                .replace(&lines[at], "")
                .to_string();
            file.filter(|f| !f.is_empty())
                .map_or(error.clone(), |f| format!("{error}, {f}"))
        }
        None => lines
            .iter()
            .find_map(|l| l.strip_prefix("##[error]"))
            .unwrap_or("")
            .to_string(),
    };
    [step, what.as_str()]
        .iter()
        .filter(|w| !w.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(": ")
}

pub fn error_beside_tests(steps: &[Step], log: &str, names_tests: bool) -> Option<String> {
    let first = first_error(steps, log);
    let only_the_tests = names_tests && first.ends_with(TESTS_FAILED);
    (!first.is_empty() && !only_the_tests).then_some(first)
}

pub trait RunWorld {
    fn get(&mut self, seconds: u64, path: &str) -> String;
    fn post(&mut self, seconds: u64, path: &str) -> String;
    fn pause(&mut self, seconds: u64);
    fn now(&mut self) -> u64;
    fn log(&mut self, text: &str);
    fn broke(&mut self, _system: &str, _broken: Broken) {}
}

fn jobs_of(w: &mut dyn RunWorld, id: &str) -> Vec<Value> {
    let printed = w.get(
        60,
        &format!("repos/{COPY}/actions/runs/{id}/jobs?per_page=100"),
    );
    let json: Value = serde_json::from_str(&printed).unwrap_or_default();
    json["jobs"].as_array().cloned().unwrap_or_default()
}

fn silent() -> BTreeMap<String, String> {
    SYSTEMS
        .iter()
        .map(|s| (s.to_string(), String::new()))
        .collect()
}

fn save_failed(
    w: &mut dyn RunWorld,
    job: &Value,
    cut: bool,
    say: &mut dyn FnMut(&str, &str),
) -> bool {
    let name = job["name"].as_str().unwrap_or("");
    w.log(&format!("== {name} ==\n"));
    let text = w.get(
        120,
        &format!("repos/{COPY}/actions/jobs/{}/logs", job["id"]),
    );
    if text.is_empty() {
        if !cut {
            say(system_of(name), &format!("no log for {name}"));
        }
        return false;
    }
    w.log(&format!("{text}\n"));
    let broken = Broken::of(&text);
    if !broken.names().is_empty() {
        w.broke(system_of(name), broken);
        return true;
    }
    if cut {
        return false;
    }
    let word = |step: &Value, key: &str| step[key].as_str().unwrap_or("").to_string();
    let steps: Vec<Step> = job["steps"]
        .as_array()
        .map(|all| {
            all.iter()
                .map(|s| Step {
                    name: word(s, "name"),
                    conclusion: word(s, "conclusion"),
                })
                .collect()
        })
        .unwrap_or_default();
    let error = first_error(&steps, &text);
    say(
        system_of(name),
        if error.is_empty() {
            "no error line in its log"
        } else {
            &error
        },
    );
    false
}

fn combined<'a>(kinds: &[&'a str]) -> &'a str {
    if kinds.contains(&"failure") {
        "failure"
    } else {
        kinds
            .iter()
            .find(|kind| **kind != "success")
            .copied()
            .unwrap_or("success")
    }
}

pub fn watch_run(
    w: &mut dyn RunWorld,
    id: &str,
    say: &mut dyn FnMut(&str, &str),
    wait: u64,
    every: u64,
) -> BTreeMap<String, String> {
    let mut seen: Vec<String> = vec![];
    let mut broke_of: Vec<String> = vec![];
    let until = w.now() + wait;
    loop {
        let jobs = jobs_of(w, id);
        let mut ended: BTreeMap<String, String> = BTreeMap::new();
        for job in jobs.iter().filter(|j| j["status"] == "completed") {
            let (name, conclusion) = (
                job["name"].as_str().unwrap_or(""),
                job["conclusion"].as_str().unwrap_or(""),
            );
            let cut = SILENT.contains(&conclusion);
            if (conclusion == "failure" || cut) && !seen.iter().any(|s| s == name) {
                seen.push(name.to_string());
                if save_failed(w, job, cut, say) {
                    broke_of.push(name.to_string());
                }
            }
            let said = if cut && broke_of.iter().any(|b| b == name) {
                "failure"
            } else {
                conclusion
            };
            ended.insert(name.to_string(), said.to_string());
        }
        let mut answer = silent();
        for (system, said) in &mut answer {
            let ours: Vec<&Value> = jobs
                .iter()
                .filter(|j| system_of(j["name"].as_str().unwrap_or("")) == system)
                .collect();
            let all_ended = !ours.is_empty() && ours.iter().all(|j| j["status"] == "completed");
            if all_ended {
                let kinds: Vec<&str> = ours
                    .iter()
                    .map(|j| {
                        ended
                            .get(j["name"].as_str().unwrap_or(""))
                            .map_or("", String::as_str)
                    })
                    .collect();
                *said = combined(&kinds).to_string();
            }
        }
        if answer.values().all(|a| !a.is_empty()) || w.now() + every > until {
            return answer;
        }
        w.pause(every);
    }
}

pub fn after_run(
    w: &mut dyn RunWorld,
    id: &str,
    answer: BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    if answer.values().any(String::is_empty) {
        w.post(60, &format!("repos/{COPY}/actions/runs/{id}/cancel"));
    }
    answer
}

pub fn runs_of(w: &mut dyn RunWorld, sha: &str) -> Vec<String> {
    let printed = w.get(
        60,
        &format!("repos/{COPY}/actions/workflows/rust.yml/runs?head_sha={sha}&per_page=20"),
    );
    let json: Value = serde_json::from_str(&printed).unwrap_or_default();
    json["workflow_runs"]
        .as_array()
        .map(|runs| {
            runs.iter()
                .filter(|r| runs_of_commit(r))
                .filter_map(|r| {
                    r["id"]
                        .as_u64()
                        .map(|id| id.to_string())
                        .or_else(|| r["id"].as_str().map(String::from))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn find_run(w: &mut dyn RunWorld, sha: &str, old: &[String]) -> Option<String> {
    for _ in 0..=FIND / 10 {
        if let Some(id) = runs_of(w, sha).into_iter().find(|r| !old.contains(r)) {
            return Some(id);
        }
        w.pause(10);
    }
    None
}

struct Real {
    github: Github,
    log: PathBuf,
    broken: Vec<(String, Broken)>,
}

impl RunWorld for Real {
    fn get(&mut self, seconds: u64, path: &str) -> String {
        let ran = self.github.get(HOST, path, Duration::from_secs(seconds));
        let back = match &ran {
            Ok(printed) => printed.clone(),
            Err(why) => format!("{why}\n"),
        };
        self.log(&format!("$ GET {path}\n{back}"));
        ran.unwrap_or_default()
    }

    fn post(&mut self, seconds: u64, path: &str) -> String {
        let ran = self
            .github
            .write(HOST, Method::POST, path, None, Duration::from_secs(seconds));
        let back = match &ran {
            Ok(printed) => printed.clone(),
            Err(why) => format!("{why}\n"),
        };
        self.log(&format!("$ POST {path}\n{back}"));
        ran.unwrap_or_default()
    }

    fn pause(&mut self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn now(&mut self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }

    fn broke(&mut self, system: &str, broken: Broken) {
        self.broken.push((system.to_string(), broken));
    }

    fn log(&mut self, text: &str) {
        if let Ok(mut file) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)
        {
            let _ = file.write_all(text.as_bytes());
        }
    }
}

pub fn run_systems(
    q: &Queue,
    sha: &str,
    log: &Path,
    say: &mut dyn FnMut(&str, &str),
    broke: &mut dyn FnMut(&str, Broken),
) -> BTreeMap<String, String> {
    let _ = log.parent().map(fs::create_dir_all);
    let _ = fs::write(log, "");
    let mut w = Real {
        github: Github::new(),
        log: log.to_path_buf(),
        broken: vec![],
    };
    let url = format!("https://github.com/{COPY}.git");
    let branch = format!("ci/{}", crate::ship::short(sha));
    let cred = Github::git_credential_args(&q.tools);
    let git = |w: &mut Real, args: &[&str], shown: &str| {
        let mut full: Vec<&str> = cred.iter().map(String::as_str).collect();
        full.extend_from_slice(args);
        let ran = q
            .branch
            .run_env(&q.branch.repo, &full, "", &[("GIT_TERMINAL_PROMPT", "0")]);
        w.log(&format!(
            "$ git push {url} {shown}\n{}{}",
            ran.stdout, ran.stderr
        ));
        ran.ok()
    };
    let old = runs_of(&mut w, sha);
    let target = format!("{sha}:refs/heads/{branch}");
    let mut answer = silent();
    if git(&mut w, &["push", &url, &target, "--force"], &target) {
        let pushed = w.now();
        if let Some(id) = find_run(&mut w, sha, &old) {
            let left = WAIT.saturating_sub(w.now().saturating_sub(pushed)).max(1);
            let watched = watch_run(&mut w, &id, say, left, EVERY);
            answer = after_run(&mut w, &id, watched);
        }
    }
    git(
        &mut w,
        &["push", &url, "--delete", &branch],
        &format!("--delete {branch}"),
    );
    for (system, broken) in w.broken.drain(..) {
        broke(&system, broken);
    }
    answer
}
