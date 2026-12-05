use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::ci::check_of;
use crate::jira::adf_first_line;
use crate::says::Says;
use crate::words::Words;
use crate::Error;

pub struct Entry {
    pub name: String,
    pub dir: bool,
}

pub fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

pub fn text(v: &Value, key: &str) -> String {
    str_of(v, key).to_string()
}

pub fn nodes(v: &Value) -> Vec<&Value> {
    v["nodes"]
        .as_array()
        .map(|n| n.iter().collect())
        .unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GhPr {
    pub number: u64,
    pub state: String,
    pub head: String,
    pub base: String,
    pub url: String,
    pub title: String,
    pub head_oid: String,
    pub merged_at: String,
}

impl GhPr {
    pub fn from_json(v: &Value) -> GhPr {
        GhPr {
            number: v["number"].as_u64().unwrap_or(0),
            state: text(v, "state"),
            head: text(v, "headRefName"),
            base: text(v, "baseRefName"),
            url: text(v, "url"),
            title: text(v, "title"),
            head_oid: text(v, "headRefOid"),
            merged_at: text(v, "mergedAt"),
        }
    }

    pub fn naming(found: &Value, key: &str) -> Option<Vec<GhPr>> {
        let data = found.get("data").filter(|data| !data.is_null())?;
        Some(
            data["search"]["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(GhPr::from_json)
                .filter(|p| {
                    !p.url.is_empty() && Words::names_key(&format!("{} {}", p.title, p.head), key)
                })
                .collect(),
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    pub name: String,
    pub bucket: String,
    pub required: bool,
    pub url: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrSay {
    pub key: String,
    pub id: String,
    pub kind: String,
    pub by: String,
    pub place: String,
    pub text: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Review {
    pub head: String,
    pub checks: Vec<Check>,
    pub decision: String,
    pub approvals: u32,
    pub changes: u32,
    pub threads: u32,
    pub comments: u32,
    pub said: Vec<PrSay>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub id: Option<u64>,
    pub status: String,
    pub conclusion: String,
    pub workflow: String,
    pub head_sha: String,
    pub event: String,
    pub created_at: String,
    pub url: String,
}

impl Run {
    pub fn from_json(v: &Value) -> Run {
        Run {
            id: v["databaseId"].as_u64(),
            status: text(v, "status"),
            conclusion: text(v, "conclusion"),
            workflow: text(v, "workflowName"),
            head_sha: text(v, "headSha"),
            event: text(v, "event"),
            created_at: text(v, "createdAt"),
            url: text(v, "url"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct JiraIssue {
    pub key: String,
    pub summary: String,
    pub kind: String,
    pub status: String,
    pub assignee: String,
    pub updated: String,
    pub links: Vec<String>,
    pub how: BTreeMap<String, String>,
}

impl JiraIssue {
    pub fn from_json(v: &Value) -> JiraIssue {
        JiraIssue {
            key: text(v, "key"),
            summary: text(v, "summary"),
            kind: text(v, "type"),
            status: text(v, "status"),
            assignee: text(v, "assignee"),
            updated: text(v, "updated"),
            links: strings(&v["links"]),
            how: v["how"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, w)| (k.clone(), w.as_str().unwrap_or_default().to_string()))
                .collect(),
        }
    }

    pub fn of_jira(v: &Value, me: &str) -> JiraIssue {
        let f = &v["fields"];
        let (mut links, mut how) = (Vec::new(), BTreeMap::new());
        for link in f["issuelinks"].as_array().into_iter().flatten() {
            let outward = link["outwardIssue"].is_object();
            let other = str_of(
                &link[if outward {
                    "outwardIssue"
                } else {
                    "inwardIssue"
                }],
                "key",
            );
            if other.is_empty() {
                continue;
            }
            let words = link["type"][if outward { "outward" } else { "inward" }].as_str();
            links.push(other.to_string());
            how.entry(other.to_string()).or_insert_with(|| {
                link_words(words.filter(|w| !w.is_empty()).unwrap_or("linked")).to_string()
            });
        }
        let assignee = &f["assignee"];
        let mine = !me.is_empty() && str_of(assignee, "accountId") == me;
        JiraIssue {
            key: text(v, "key"),
            summary: text(f, "summary"),
            kind: text(&f["issuetype"], "name"),
            status: text(&f["status"], "name"),
            assignee: if mine {
                "you".into()
            } else {
                text(assignee, "displayName")
            },
            updated: text(f, "updated"),
            links,
            how,
        }
    }
}

fn link_words(words: &str) -> &str {
    match words.strip_prefix("is") {
        Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
        _ => words,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct JiraEvent {
    pub at: String,
    pub who: String,
    pub kind: String,
    pub field: String,
    pub from: String,
    pub to: String,
    pub what: String,
    pub url: String,
    pub via: Vec<String>,
}

impl JiraEvent {
    pub fn from_json(v: &Value) -> JiraEvent {
        JiraEvent {
            at: text(v, "at"),
            who: text(v, "who"),
            kind: text(v, "kind"),
            field: text(v, "field"),
            from: text(v, "from"),
            to: text(v, "to"),
            what: text(v, "what"),
            url: text(v, "url"),
            via: Vec::new(),
        }
    }

    pub fn of_jira(
        pages: &[Value],
        comments: &Value,
        me: &str,
        site: &str,
        key: &str,
    ) -> Vec<JiraEvent> {
        let who = |a: &Value| {
            if !me.is_empty() && str_of(a, "accountId") == me {
                "you".to_string()
            } else {
                Some(text(a, "displayName"))
                    .filter(|n| !n.is_empty())
                    .unwrap_or("?".into())
            }
        };
        let page_url = format!("{site}/browse/{key}");
        let mut events = Vec::new();
        for entry in pages
            .iter()
            .flat_map(|p| p["values"].as_array().into_iter().flatten())
        {
            for item in entry["items"].as_array().into_iter().flatten() {
                let field = text(item, "field");
                let to = if field == "assignee" && !me.is_empty() && str_of(item, "to") == me {
                    "you".to_string()
                } else {
                    text(item, "toString")
                };
                events.push(JiraEvent {
                    at: text(entry, "created"),
                    who: who(&entry["author"]),
                    kind: "change".into(),
                    field,
                    from: text(item, "fromString"),
                    to,
                    url: page_url.clone(),
                    ..JiraEvent::default()
                });
            }
        }
        for c in comments["comments"].as_array().into_iter().flatten() {
            let at = Some(text(c, "updated")).filter(|u| !u.is_empty());
            events.push(JiraEvent {
                at: at.unwrap_or_else(|| text(c, "created")),
                who: who(&c["author"]),
                kind: "comment".into(),
                what: adf_first_line(&c["body"]),
                url: format!("{page_url}?focusedCommentId={}", str_of(c, "id")),
                ..JiraEvent::default()
            });
        }
        events.sort_by(|a, b| a.at.cmp(&b.at));
        events
    }

    pub fn whole(&self) -> bool {
        matches!(
            self.field.as_str(),
            "description" | "summary" | "Acceptance Criteria" | "environment"
        )
    }
}

pub fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub start: String,
    pub stat: String,
}

pub trait Facts: Sync {
    fn root(&self, cwd: &Path) -> Option<PathBuf>;
    fn git_info(&self, cwd: &Path) -> (String, String);
    fn sessions_dir(&self) -> PathBuf;
    fn own_pid(&self) -> i64;
    fn processes(&self, pids: &[i64]) -> BTreeMap<i64, Proc>;
    fn head(&self, repo: &Path) -> String;
    fn local(&self, repo: &Path) -> Vec<String>;
    fn branches(&self, repo: &Path) -> Vec<String>;
    fn default_branch(&self, repo: &Path) -> String;
    fn test_present(&self, repo: &Path, at: &str, class: &str, method: &str) -> Option<bool>;
    fn siblings(&self, root: &Path) -> Vec<PathBuf>;
    fn key_branches(&self, repo: &Path, keys: &[String]) -> Vec<String>;
    fn prs_for(&self, repo: &Path, branch: &str) -> Vec<GhPr>;
    fn pr_info(&self, repo: &Path, pr: &GhPr) -> Review;
    fn runs(&self, repo: &Path, branch: &str) -> Vec<Run>;
    fn push_runs(&self, host_repo: &str, branch: &str) -> Option<Vec<Run>>;
    fn key_prs(&self, repo: &Path, key: &str) -> Option<Vec<GhPr>>;
    fn jira_site(&self) -> Result<String, Error>;
    fn jira_issues(&self, keys: &[String]) -> Result<Vec<JiraIssue>, Error>;
    fn jira_events(&self, key: &str) -> Result<Vec<JiraEvent>, Error>;
    fn jira_probe(&self, keys: &[String], parent: &str) -> Result<BTreeMap<String, String>, Error>;
    fn jira_sync(&self, story: &str, cwd: &Path) -> bool;
    fn read(&self, path: &Path) -> Option<String>;
    fn list(&self, dir: &Path) -> Option<Vec<Entry>>;
    fn files(&self, root: &Path) -> Vec<PathBuf>;
    fn exists(&self, path: &Path) -> bool;
    fn mtime(&self, path: &Path) -> Option<i64>;
    fn now_ms(&self) -> i64;
}

impl Review {
    pub fn of(raw: &Value) -> Review {
        let p = &raw["data"]["repository"]["pullRequest"];
        if p.as_object().is_none_or(serde_json::Map::is_empty) {
            return Review::default();
        }
        let me = p["author"]["login"].as_str().unwrap_or_default();
        let commit = nodes(&p["commits"])
            .last()
            .map_or(Value::Null, |c| c["commit"].clone());
        let contexts = &commit["statusCheckRollup"]["contexts"];
        let reviews = nodes(&p["latestOpinionatedReviews"]);
        let threads: Vec<&Value> = nodes(&p["reviewThreads"])
            .into_iter()
            .filter(|t| t["isResolved"].as_bool() != Some(true))
            .collect();
        let last = |t: &Value| -> String {
            nodes(&t["comments"])
                .last()
                .map_or(String::new(), |c| text(&c["author"], "login"))
        };
        let state = |wanted: &str| reviews.iter().filter(|r| r["state"] == wanted).count();
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Review {
            head: text(&commit, "oid"),
            checks: nodes(contexts).into_iter().map(check_of).collect(),
            decision: text(p, "reviewDecision"),
            approvals: count(state("APPROVED")),
            changes: count(state("CHANGES_REQUESTED")),
            threads: count(threads.len()),
            comments: count(threads.iter().filter(|t| last(t) != me).count()),
            said: Says::of(p).all(),
        }
    }
}

#[cfg(test)]
#[path = "tests/facts.rs"]
mod tests;
