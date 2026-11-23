//! Everything the reader learns from outside, as one trait: git, GitHub, the files. Real answers from the machine
//! (real.rs); the tests answer from the plugin's fixture (fake.rs). Each part of the move adds what it calls.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::ci::check_of;
use crate::jira::adf_first_line;
use crate::says::Says;
use crate::words::Words;
use crate::Error;

/// A name in a folder, and whether it is a folder.
pub struct Entry {
    pub name: String,
    pub dir: bool,
}

/// A field's text, "" when it is not there or no text.
pub fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

pub fn text(v: &Value, key: &str) -> String {
    str_of(v, key).to_string()
}

/// The entries of GraphQL's `{nodes: [...]}`.
pub fn nodes(v: &Value) -> Vec<&Value> {
    v["nodes"]
        .as_array()
        .map(|n| n.iter().collect())
        .unwrap_or_default()
}

/// A PR as `gh pr list --json` gives it.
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
    /// From gh's own field names: number, state, headRefName, baseRefName, url, title, headRefOid, mergedAt.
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

    /// The PRs of GitHub's search that name `key`. The search finds a key anywhere in a PR, its body too: only a PR
    /// whose title or branch names it is the ticket's. None when the answer has no `data`.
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

/// A check of a PR's last commit. `bucket` as `gh pr checks` names it: pass, skipping, pending, fail, cancel. `url` is
/// the job's or the status's own page, `note` a status's description.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    pub name: String,
    pub bucket: String,
    pub required: bool,
    pub url: String,
    pub note: String,
}

/// A comment of someone else on an open PR that waits for an answer. `key` is the comment's own id, told once; `id`
/// what to answer by (a thread's id for a reply); `kind` thread, comment, review or changes; `place` the file and
/// line, "" on a comment or a review.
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

/// A PR's checks, review decision, approvals, change requests, unresolved threads and the comments to answer. `said`
/// is each comment of someone else that waits for an answer, `head` the commit the checks ran on. Its default is "no
/// answer from GitHub".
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

/// A workflow run as `gh run list --json` gives it.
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
    /// From gh's own field names: databaseId, status, conclusion, workflowName, headSha, event, createdAt, url.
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

/// A ticket as Jira gives it: where it links, with Jira's words for each link from this side ("blocked by").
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
    /// From the fixture's names (`type` is the kind): key, summary, type, status, assignee, updated, links, how.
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

    /// A ticket from Jira's search answer. `me` is the login's account: its tickets say "you".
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

/// Jira's words for a link, read from this side: "implements", "blocked by", "relates to".
fn link_words(words: &str) -> &str {
    match words.strip_prefix("is") {
        Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
        _ => words,
    }
}

/// One change or comment of a ticket. `kind` is "change" or "comment"; `via` the values a run of changes passed
/// through (set by `chains`).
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
    /// From the fixture's names: at, who, kind, field, from, to, what, url.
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

    /// A ticket's changes and comments from Jira, oldest first. `pages` are the changelog's pages, `comments` the
    /// comments' answer.
    pub fn of_jira(
        pages: &[Value],
        comments: &Value,
        me: &str,
        site: &str,
        key: &str,
    ) -> Vec<JiraEvent> {
        let who = |a: &Value| match !me.is_empty() && str_of(a, "accountId") == me {
            true => "you".to_string(),
            false => Some(text(a, "displayName"))
                .filter(|n| !n.is_empty())
                .unwrap_or("?".into()),
        };
        let page_url = format!("{site}/browse/{key}");
        let mut events = Vec::new();
        for entry in pages
            .iter()
            .flat_map(|p| p["values"].as_array().into_iter().flatten())
        {
            for item in entry["items"].as_array().into_iter().flatten() {
                let field = text(item, "field");
                let to = match field == "assignee" && !me.is_empty() && str_of(item, "to") == me {
                    true => "you".to_string(),
                    false => text(item, "toString"),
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

    /// Whether the change replaces a whole text, so it says only "<field> changed".
    pub fn whole(&self) -> bool {
        matches!(
            self.field.as_str(),
            "description" | "summary" | "Acceptance Criteria" | "environment"
        )
    }
}

/// The texts of a JSON list, none for anything else.
pub fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}

/// A process as `ps` writes it: when it started ("Fri Oct 9 02:17:24 2026") and its state ("S+", "?Es", "Z"). Both are ""
/// when only `kill -0` could say it is there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub start: String,
    pub stat: String,
}

pub trait Facts: Sync {
    /// The git repo's top folder that holds `cwd`; none outside git.
    fn root(&self, cwd: &Path) -> Option<PathBuf>;
    /// The repo's name and the checked-out branch of a folder; both "" outside git or when it is no folder.
    fn git_info(&self, cwd: &Path) -> (String, String);
    /// Claude Code's folder of session files.
    fn sessions_dir(&self) -> PathBuf;
    /// The pid of the Claude Code session that started this program, -1 when none is known. A hook starts the program
    /// itself, so its parent is that session.
    fn own_pid(&self) -> i64;
    /// The processes among `pids` that are there, by pid.
    fn processes(&self, pids: &[i64]) -> BTreeMap<i64, Proc>;
    /// The checked-out branch of the repo, "" when it cannot say.
    fn head(&self, repo: &Path) -> String;
    /// The local branches, newest commit first.
    fn local(&self, repo: &Path) -> Vec<String>;
    /// The repo's branches, local and origin, newest commit first.
    fn branches(&self, repo: &Path) -> Vec<String>;
    /// The name of the repo's default branch ("main" when it cannot say).
    fn default_branch(&self, repo: &Path) -> String;
    /// Whether class `class` has a `method` at the commit `at`; none when it cannot say.
    fn test_present(&self, repo: &Path, at: &str, class: &str, method: &str) -> Option<bool>;
    /// The folders beside this repo, by name.
    fn siblings(&self, root: &Path) -> Vec<PathBuf>;
    /// The repo's branches (local and origin) that carry one of `keys`, by name.
    fn key_branches(&self, repo: &Path, keys: &[String]) -> Vec<String>;
    /// The PRs of a branch (and of a branch that starts with its name and a "-"), open, merged or closed.
    fn prs_for(&self, repo: &Path, branch: &str) -> Vec<GhPr>;
    /// A PR's checks, reviews and comments; the default review when GitHub does not answer.
    fn pr_info(&self, repo: &Path, pr: &GhPr) -> Review;
    /// The last workflow runs on a branch.
    fn runs(&self, repo: &Path, branch: &str) -> Vec<Run>;
    /// The runs of pushes to `branch` in `host/owner/name`, newest first; none when GitHub does not answer.
    fn push_runs(&self, host_repo: &str, branch: &str) -> Option<Vec<Run>>;
    /// The PRs in any repo whose title or branch names `key`, found through the host of `repo`'s origin; none when
    /// GitHub does not answer.
    fn key_prs(&self, repo: &Path, key: &str) -> Option<Vec<GhPr>>;
    /// Jira's site, as the card's links write it. An `Err` is the card's why, in its words, in the four below too.
    fn jira_site(&self) -> Result<String, Error>;
    /// The tickets of `keys`, with their links.
    fn jira_issues(&self, keys: &[String]) -> Result<Vec<JiraIssue>, Error>;
    /// A ticket's changes and comments, oldest first.
    fn jira_events(&self, key: &str) -> Result<Vec<JiraEvent>, Error>;
    /// The `updated` of `keys` and of the subtasks of `parent`, asked every time, never kept.
    fn jira_probe(&self, keys: &[String], parent: &str) -> Result<BTreeMap<String, String>, Error>;
    /// The story's exports saved again, in the story's folder found from `cwd`; whether they all saved.
    fn jira_sync(&self, story: &str, cwd: &Path) -> bool;
    /// A file's text; none when it cannot be read.
    fn read(&self, path: &Path) -> Option<String>;
    /// A folder's entries; none when it is no folder.
    fn list(&self, dir: &Path) -> Option<Vec<Entry>>;
    /// Every file under `root`, by path; dot files and dot folders left out.
    fn files(&self, root: &Path) -> Vec<PathBuf>;
    fn exists(&self, path: &Path) -> bool;
    /// When a file last changed, in milliseconds; none when it is not there.
    fn mtime(&self, path: &Path) -> Option<i64>;
    /// Milliseconds since 1970 now.
    fn now_ms(&self) -> i64;
}

impl Review {
    /// GraphQL's pullRequest as plain facts: the head the checks ran on, the checks, the review decision, approvals,
    /// change requests, unresolved threads, and of those the comments to answer (unresolved, last word not the
    /// author's). No pull request in the answer: the default review.
    pub fn of(raw: &Value) -> Review {
        let p = &raw["data"]["repository"]["pullRequest"];
        if p.as_object().is_none_or(|o| o.is_empty()) {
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
