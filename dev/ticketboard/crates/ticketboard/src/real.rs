//! The reader's facts from the machine: git by its program (`Git`), GitHub by its (`Github`), the files by `std::fs`,
//! Jira by the board's own `Jira` (the login in `~/.config/jira/credentials`, the site there or in the config).
//! GitHub's answers are kept 30 seconds in the temp folder and Jira's 2 minutes, but the change probe's never; shared by
//! every session.
use crate::Error;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::ci::PR_QUERY;
use crate::clock;
use crate::config::Config;
use crate::export::Export;
use crate::facts::{text, Entry, Facts, GhPr, JiraEvent, JiraIssue, Proc, Review, Run};
use crate::gh::{place, Github};
use crate::git::Git;
use crate::jiraapi::{Fail, Jira};
use crate::linked::host_repo;
use crate::locate::Story;
use crate::pace;
use crate::process;
use crate::words::Words;

/// How long a GitHub answer is kept.
const GH_KEEP_S: i64 = 30;
/// Whether a test is in a commit never changes: a day, to stay small.
const TEST_KEEP_S: i64 = 24 * 3600;
/// The limit of one `gh` call.
const GH_LIMIT: Duration = Duration::from_secs(60);
/// The limit of one `ps` or `kill`.
const PS_LIMIT: Duration = Duration::from_secs(10);
/// How long a Jira answer is kept.
const JIRA_KEEP_S: i64 = 120;
const FIELDS: [&str; 6] = [
    "summary",
    "issuetype",
    "status",
    "assignee",
    "updated",
    "issuelinks",
];
const KEY_PRS: &str = "query($q: String!) { search(query: $q, type: ISSUE, first: 20) { nodes { ... on PullRequest { number url title state headRefName baseRefName mergedAt } } } }";

pub struct Real {
    git: Git,
    /// None when `gh` is not installed: every GitHub answer is then the empty one.
    github: Option<Github>,
    /// Ask again whatever the cache holds.
    fresh: bool,
    /// How long a GitHub answer is kept, in seconds.
    keep_s: i64,
    /// Where the cached answers are kept: `ticketboard-cache` in the temp folder.
    pub(crate) cache: PathBuf,
    /// The board's own settings: the tickets folder, where the exports are saved, and Jira's site.
    pub(crate) config: Config,
    /// Jira, opened at the first ask.
    pub(crate) jira: OnceLock<Result<Jira, Fail>>,
}

/// A cached answer: the file of `name` in `dir`, read when it is younger than `max_s` seconds and `fresh` is not set,
/// else asked again and written whole (a temp file, then renamed). An answer of none is not kept.
fn cached_in(
    dir: &Path,
    fresh: bool,
    name: &str,
    max_s: i64,
    ask: impl FnOnce() -> Option<Value>,
) -> Option<Value> {
    let hex = Words::hash(name);
    let file = dir.join(format!("{hex}.json"));
    if !fresh {
        let young = fs::metadata(&file)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
            .is_some_and(|at| {
                let at = i64::try_from(at.as_millis()).unwrap_or(i64::MAX);
                clock::wall_ms() - at < max_s * 1000
            });
        let kept = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        if let (true, Some(value)) = (young, kept) {
            return Some(value);
        }
    }
    let value = ask()?;
    let temp = dir.join(format!("{hex}.{}.tmp", std::process::id()));
    let _ = fs::create_dir_all(dir)
        .and_then(|()| fs::write(&temp, value.to_string()))
        .and_then(|()| fs::rename(&temp, &file));
    Some(value)
}

impl Real {
    pub fn open(config: &Config) -> Result<Real, Error> {
        Ok(Real {
            git: Git::find().ok_or(Error::NoGit)?,
            github: Github::find(),
            fresh: false,
            keep_s: GH_KEEP_S,
            cache: std::env::temp_dir().join("ticketboard-cache"),
            config: config.clone(),
            jira: OnceLock::new(),
        })
    }

    /// The same, asking again whatever the cache holds.
    pub fn fresh(self) -> Real {
        Real {
            fresh: true,
            ..self
        }
    }

    /// The same, as the caller asked: `"fresh": true` asks again whatever the cache holds, and a number `"wait_ms"` is the
    /// hooks' wait for GitHub: an answer is kept just under it (`pace::keep_s`; the wait grows, so the cache does too).
    pub fn asked(self, ask: &Value) -> Real {
        let real = if ask["fresh"] == true {
            self.fresh()
        } else {
            self
        };
        match ask["wait_ms"].as_i64().filter(|wait| *wait > 0) {
            Some(wait_ms) => Real {
                keep_s: pace::keep_s(wait_ms),
                ..real
            },
            None => real,
        }
    }

    /// One git call in `repo`: its answer, "" when it fails.
    fn ask(&self, repo: &Path, args: &[&str]) -> String {
        self.git.run(repo, args).unwrap_or_default()
    }

    pub(crate) fn cached(
        &self,
        name: &str,
        max_s: i64,
        ask: impl FnOnce() -> Option<Value>,
    ) -> Option<Value> {
        cached_in(&self.cache, self.fresh, name, max_s, ask)
    }

    /// `gh <args>` on `host` as JSON, kept 30 s; none when gh is not there or does not answer. gh never runs in a
    /// repo's folder: the repo is named in the arguments.
    pub(crate) fn gh(&self, host: &str, args: Vec<String>) -> Option<Value> {
        let github = self.github.as_ref()?;
        let name = json!([host, args]).to_string();
        self.cached(&name, self.keep_s, || {
            let out = github.read_within(host, &args, GH_LIMIT).ok()?;
            serde_json::from_str(&out).ok()
        })
    }

    /// The host and `owner/name` of a repo's origin.
    pub(crate) fn origin(&self, repo: &Path) -> Option<(String, String)> {
        place(&self.ask(repo, &["remote", "get-url", "origin"]))
    }

    /// `gh <args> -R owner/name` for the repo's origin, as a list.
    fn gh_list(&self, repo: &Path, args: &[&str]) -> Vec<Value> {
        let Some((host, name)) = self.origin(repo) else {
            return Vec::new();
        };
        let mut all: Vec<String> = args.iter().take(2).map(ToString::to_string).collect();
        all.extend(["-R".to_string(), name]);
        all.extend(args.iter().skip(2).map(ToString::to_string));
        self.gh(&host, all)
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
    }

    /// The PRs that name `key`, on the host of `repo`'s origin; none when GitHub does not answer.
    fn prs_naming(&self, repo: &Path, key: &str) -> Option<Vec<GhPr>> {
        let (host, _) = self.origin(repo)?;
        let args = [
            "api",
            "graphql",
            "-f",
            &format!("query={KEY_PRS}"),
            "-f",
            &format!("q=\"{key}\" type:pr"),
        ];
        let found = self.gh(&host, args.map(String::from).to_vec())?;
        GhPr::naming(&found, key)
    }

    /// Jira, opened at the first ask.
    fn opened(&self) -> Result<&Jira, Error> {
        let opened = self.jira.get_or_init(|| Jira::open(&self.config));
        opened.as_ref().map_err(Error::jira_open)
    }

    /// One Jira answer kept 2 minutes under `name`; a failure is not kept.
    fn kept_ask(
        &self,
        name: &Value,
        call: impl FnOnce(&Jira) -> Result<Value, Fail>,
    ) -> Result<Value, Error> {
        let jira = self.opened()?;
        let mut why = Error::JiraSilent;
        let kept = self.cached(&name.to_string(), JIRA_KEEP_S, || {
            call(jira)
                .map_err(|fail| why = Error::jira_call(&fail))
                .ok()
        });
        kept.ok_or(why)
    }

    fn jira_get(&self, path: &str) -> Result<Value, Error> {
        self.kept_ask(&json!(["jira", path]), |jira| jira.get(path))
    }

    /// The login's account id.
    fn account(&self) -> Result<String, Error> {
        Ok(text(&self.jira_get("/rest/api/3/myself")?, "accountId"))
    }

    /// The change probe: one search, only `updated`, asked every time, never read from the cache or written to it.
    pub(crate) fn probe(
        &self,
        keys: &[String],
        parent: &str,
    ) -> Result<BTreeMap<String, String>, Error> {
        let jql = format!("key in ({}) OR parent = {parent}", keys.join(","));
        let body = json!({"jql": jql, "fields": ["updated"], "maxResults": 100});
        let found = self
            .opened()?
            .search(&body)
            .map_err(|fail| Error::jira_call(&fail))?;
        Ok(stamps_of_search(&found))
    }
}

/// The `updated` of each ticket of a search answer.
fn stamps_of_search(found: &Value) -> BTreeMap<String, String> {
    let issues = found["issues"].as_array().into_iter().flatten();
    issues
        .map(|i| (text(i, "key"), text(&i["fields"], "updated")))
        .collect()
}

/// Every file under `dir`, by its path below `dir`, "/" between the parts (a branch name such as feature/ABC-1).
fn below(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            below(&entry.path(), &format!("{name}/"), out);
        } else {
            out.push(name);
        }
    }
}

/// The names a `packed-refs` file holds for branches here and on origin.
fn packed(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let (sha, name) = line.split_once(' ')?;
            let name = name
                .strip_prefix("refs/heads/")
                .or_else(|| name.strip_prefix("refs/remotes/origin/"))?;
            let hash =
                !sha.is_empty() && sha.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            (hash && !name.is_empty() && !name.contains(char::is_whitespace))
                .then(|| name.to_string())
        })
        .collect()
}

/// Every file under `dir` but the dot ones, as paths.
fn tree(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        // a link is not followed: it may lead back up, and `find -type f` does not list it either
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            tree(&entry.path(), out);
        } else if kind.is_file() {
            out.push(entry.path());
        }
    }
}

/// A repo's name from its origin's url (`git@host:acme/repo.git`: repo); the folder's own name when it has no origin.
fn repo_name(url: &str, root: &Path) -> String {
    if url.is_empty() {
        return Words::basename(root);
    }
    let last = url.trim_end_matches('/').rsplit('/').next();
    let name = last.and_then(|part| part.rsplit(':').next()).unwrap_or("");
    name.strip_suffix(".git").unwrap_or(name).to_string()
}

/// The processes `ps -o pid=,lstart=,stat=` lists: a line is the pid, the start's five words, the state.
fn parse_ps(listing: &str) -> BTreeMap<i64, Proc> {
    let mut found = BTreeMap::new();
    for line in listing.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [pid, start @ .., stat] = words.as_slice() else {
            continue;
        };
        if let (Ok(pid), 5) = (pid.parse(), start.len()) {
            let (start, stat) = (start.join(" "), (*stat).to_string());
            found.insert(pid, Proc { start, stat });
        }
    }
    found
}

/// The processes among `pids` that are there: one `ps` in the C locale. When ps cannot run, `kill -0` for each, and
/// then neither start nor state is known.
fn ps_of(pids: &[i64]) -> BTreeMap<i64, Proc> {
    let list: Vec<String> = pids.iter().map(i64::to_string).collect();
    let mut ps = Command::new("/bin/ps");
    ps.env("LC_ALL", "C")
        .args(["-o", "pid=,lstart=,stat=", "-p", &list.join(",")]);
    if let Ok(listing) = process::run(ps, "ps", PS_LIMIT) {
        return parse_ps(&listing);
    }
    let mut found = BTreeMap::new();
    for (pid, text) in pids.iter().zip(&list) {
        let mut kill = Command::new("/bin/kill");
        kill.args(["-0", text]);
        if process::run(kill, "kill", PS_LIMIT).is_ok() {
            found.insert(*pid, Proc::default());
        }
    }
    found
}

impl Facts for Real {
    fn root(&self, cwd: &Path) -> Option<PathBuf> {
        let top = self.ask(cwd, &["rev-parse", "--show-toplevel"]);
        (!top.is_empty()).then(|| PathBuf::from(top))
    }

    fn git_info(&self, cwd: &Path) -> (String, String) {
        let root = cwd.is_dir().then(|| self.root(cwd)).flatten();
        let Some(root) = root else {
            return (String::new(), String::new());
        };
        let url = self.ask(&root, &["remote", "get-url", "origin"]);
        (repo_name(&url, &root), self.head(&root))
    }

    fn sessions_dir(&self) -> PathBuf {
        let home = std::env::var_os("HOME").unwrap_or_default();
        let own = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|dir| !dir.is_empty());
        own.map_or_else(|| Path::new(&home).join(".claude"), PathBuf::from)
            .join("sessions")
    }

    /// The program's parent: the hook that runs it is Claude Code's own process.
    fn own_pid(&self) -> i64 {
        i64::from(std::os::unix::process::parent_id())
    }

    fn processes(&self, pids: &[i64]) -> BTreeMap<i64, Proc> {
        match pids.is_empty() {
            true => BTreeMap::new(),
            false => ps_of(pids),
        }
    }

    fn head(&self, repo: &Path) -> String {
        self.ask(repo, &["rev-parse", "--abbrev-ref", "HEAD"])
    }

    fn local(&self, repo: &Path) -> Vec<String> {
        let out = self.ask(
            repo,
            &[
                "for-each-ref",
                "--sort=-committerdate",
                "--format=%(refname:short)",
                "refs/heads",
            ],
        );
        out.split_whitespace().map(String::from).collect()
    }

    fn branches(&self, repo: &Path) -> Vec<String> {
        let out = self.ask(
            repo,
            &[
                "for-each-ref",
                "--sort=-committerdate",
                "--format=%(refname)",
                "refs/heads",
                "refs/remotes/origin",
            ],
        );
        let mut names: Vec<String> = Vec::new();
        for full in out.split_whitespace() {
            let name = full
                .strip_prefix("refs/heads/")
                .or_else(|| full.strip_prefix("refs/remotes/origin/"))
                .unwrap_or(full);
            if name != "HEAD" && !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        }
        names
    }

    fn default_branch(&self, repo: &Path) -> String {
        let out = self.ask(
            repo,
            &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
        );
        out.split_once('/')
            .map_or("main", |(_, name)| name)
            .to_string()
    }

    /// Whether `class` has a `method` at the commit of `at`, kept per commit: a warm read greps nothing.
    fn test_present(&self, repo: &Path, at: &str, class: &str, method: &str) -> Option<bool> {
        if repo.as_os_str().is_empty() {
            return None;
        }
        let sha = self.ask(
            repo,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{at}^{{commit}}"),
            ],
        );
        if sha.is_empty() {
            return None;
        }
        let name = json!(["test", repo.to_string_lossy(), sha, class, method]).to_string();
        let found = self.cached(&name, TEST_KEEP_S, || {
            let simple = class.rsplit('.').next().unwrap_or(class);
            // no \b: git grep -E does not know it, so the end of the name is spelled out
            let pattern = format!("(class|object|record) {simple}([^A-Za-z0-9_$]|$)");
            let listed = self
                .git
                .read(
                    repo,
                    &[
                        "grep", "-l", "-E", &pattern, &sha, "--", "*.java", "*.kt", "*.groovy",
                    ],
                    &[1],
                )
                .ok()?
                .1;
            for line in listed.split_whitespace() {
                let path = line.split_once(':').map_or(line, |(_, path)| path);
                let (code, _) = self
                    .git
                    .read(repo, &["grep", "-q", "-w", method, &sha, "--", path], &[1])
                    .ok()?;
                if code == 0 {
                    return Some(json!({"present": true}));
                }
            }
            Some(json!({"present": false}))
        })?;
        found["present"].as_bool()
    }

    fn siblings(&self, root: &Path) -> Vec<PathBuf> {
        let Some(parent) = root.parent() else {
            return Vec::new();
        };
        let found: BTreeSet<PathBuf> = fs::read_dir(parent)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        found.into_iter().collect()
    }

    /// From the repo's .git folder (its refs and packed-refs), with no git program: every repo of the workspace can be
    /// asked on each read.
    fn key_branches(&self, repo: &Path, keys: &[String]) -> Vec<String> {
        if keys.is_empty() {
            return Vec::new();
        }
        let git = repo.join(".git");
        let mut names = Vec::new();
        below(&git.join("refs/heads"), "", &mut names);
        below(&git.join("refs/remotes/origin"), "", &mut names);
        names.extend(packed(
            &fs::read_to_string(git.join("packed-refs")).unwrap_or_default(),
        ));
        let found: BTreeSet<String> = names
            .into_iter()
            .filter(|n| n != "HEAD" && !Words::key_of(n, keys).is_empty())
            .collect();
        found.into_iter().collect()
    }

    /// GitHub's head: search matches a prefix, and finds merged follow-ups whose branch is deleted.
    fn prs_for(&self, repo: &Path, branch: &str) -> Vec<GhPr> {
        let search = format!("head:{branch}");
        let fields = "number,state,headRefName,baseRefName,url,title,headRefOid,mergedAt";
        let prs = self.gh_list(
            repo,
            &[
                "pr", "list", "--state", "all", "--search", &search, "--limit", "30", "--json",
                fields,
            ],
        );
        let follow_up = format!("{branch}-");
        prs.iter()
            .map(GhPr::from_json)
            .filter(|p| p.head == branch || p.head.starts_with(&follow_up))
            .collect()
    }

    fn pr_info(&self, _repo: &Path, pr: &GhPr) -> Review {
        let place = host_repo(&pr.url);
        let number: String = pr
            .url
            .split("/pull/")
            .nth(1)
            .map_or("", |tail| tail)
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        let mut at = place.split('/');
        let (Some(host), Some(owner), Some(name)) = (at.next(), at.next(), at.next()) else {
            return Review::default();
        };
        if number.is_empty() {
            return Review::default();
        }
        let args = [
            "api".to_string(),
            "graphql".into(),
            "-f".into(),
            format!("query={PR_QUERY}"),
            "-F".into(),
            format!("owner={owner}"),
            "-F".into(),
            format!("name={name}"),
            "-F".into(),
            format!("number={number}"),
        ];
        self.gh(host, args.to_vec())
            .map_or_else(Review::default, |raw| Review::of(&raw))
    }

    fn runs(&self, repo: &Path, branch: &str) -> Vec<Run> {
        let fields = "databaseId,status,conclusion,workflowName,headSha,event";
        let runs = self.gh_list(
            repo,
            &[
                "run", "list", "--branch", branch, "--limit", "10", "--json", fields,
            ],
        );
        runs.iter().map(Run::from_json).collect()
    }

    fn push_runs(&self, host_repo: &str, branch: &str) -> Option<Vec<Run>> {
        let (host, name) = host_repo.split_once('/')?;
        let fields = "databaseId,status,conclusion,workflowName,headSha,createdAt,url";
        let args = [
            "run", "list", "-R", name, "--branch", branch, "--event", "push", "--limit", "20",
            "--json", fields,
        ];
        let runs = self.gh(host, args.map(String::from).to_vec())?;
        Some(runs.as_array()?.iter().map(Run::from_json).collect())
    }

    fn key_prs(&self, repo: &Path, key: &str) -> Option<Vec<GhPr>> {
        self.prs_naming(repo, key)
    }

    fn jira_site(&self) -> Result<String, Error> {
        Ok(self.opened()?.site().to_string())
    }

    fn jira_issues(&self, keys: &[String]) -> Result<Vec<JiraIssue>, Error> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let me = self.account()?;
        let mut sorted = keys.to_vec();
        sorted.sort();
        let body = json!({"jql": format!("key in ({})", sorted.join(",")), "fields": FIELDS, "maxResults": keys.len()});
        let found = self.kept_ask(&json!(["jira", &body]), |jira| jira.search(&body))?;
        let issues = found["issues"].as_array().into_iter().flatten();
        Ok(issues.map(|i| JiraIssue::of_jira(i, &me)).collect())
    }

    fn jira_events(&self, key: &str) -> Result<Vec<JiraEvent>, Error> {
        let (me, site) = (self.account()?, self.jira_site()?);
        let (mut pages, mut start) = (Vec::new(), 0);
        loop {
            let page = self.jira_get(&format!(
                "/rest/api/3/issue/{key}/changelog?startAt={start}&maxResults=100"
            ))?;
            let count = page["values"].as_array().map_or(0, Vec::len);
            let last = page["isLast"].as_bool().unwrap_or(true);
            pages.push(page);
            if last || count == 0 {
                break;
            }
            start += count;
        }
        let comments = self.jira_get(&format!(
            "/rest/api/3/issue/{key}/comment?orderBy=-created&maxResults=30"
        ))?;
        Ok(JiraEvent::of_jira(&pages, &comments, &me, &site, key))
    }

    fn jira_probe(&self, keys: &[String], parent: &str) -> Result<BTreeMap<String, String>, Error> {
        self.probe(keys, parent)
    }

    /// The story's exports saved again in the story's own folder, found from `cwd`: true when every file is saved.
    fn jira_sync(&self, story: &str, cwd: &Path) -> bool {
        let found = Story::locate(self, cwd, story, &self.config.tickets_dir);
        let (Ok(found), Ok(jira)) = (found, self.opened()) else {
            return false;
        };
        Export::save(jira, &found.folder, story).is_ok()
    }

    fn read(&self, path: &Path) -> Option<String> {
        fs::read_to_string(path).ok()
    }

    fn list(&self, dir: &Path) -> Option<Vec<Entry>> {
        let entries = fs::read_dir(dir).ok()?;
        Some(
            entries
                .flatten()
                .map(|e| Entry {
                    name: e.file_name().to_string_lossy().into_owned(),
                    dir: e.path().is_dir(),
                })
                .collect(),
        )
    }

    fn files(&self, root: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        tree(root, &mut found);
        found.sort();
        found
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn mtime(&self, path: &Path) -> Option<i64> {
        let at = fs::metadata(path).and_then(|meta| meta.modified()).ok()?;
        i64::try_from(at.duration_since(UNIX_EPOCH).ok()?.as_millis()).ok()
    }

    fn now_ms(&self) -> i64 {
        clock::wall_ms()
    }
}

#[cfg(test)]
#[path = "tests/real.rs"]
mod tests;
