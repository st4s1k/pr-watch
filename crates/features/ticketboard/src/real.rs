//! The reader's facts from the machine: git by its program (through core's `Git`), GitHub by its (core's `Github`),
//! the files by `std::fs`. GitHub's answers are kept 30 seconds in the temp folder, shared by every session.
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use prw_core::clock;
use prw_core::git::Git;
use prw_core::github::Github;
use prw_core::here::place;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::ci::PR_QUERY;
use crate::facts::{Entry, Facts, GhPr, Review, Run};
use crate::linked::host_repo;
use crate::words::key_of;

/// How long a GitHub answer is kept.
const GH_KEEP_S: i64 = 30;
/// Whether a test is in a commit never changes: a day, to stay small.
const TEST_KEEP_S: i64 = 24 * 3600;
/// The limit of one `gh` call.
const GH_LIMIT: Duration = Duration::from_secs(60);

pub struct Real {
    git: Git,
    /// None when `gh` is not installed: every GitHub answer is then the empty one.
    github: Option<Github>,
    /// Ask again whatever the cache holds.
    fresh: bool,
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
    let sum = Sha256::digest(name.as_bytes());
    let hex: String = sum.iter().map(|byte| format!("{byte:02x}")).collect();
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
    pub fn open() -> Result<Real, String> {
        Ok(Real {
            git: Git::find()?,
            github: Github::find().ok(),
            fresh: false,
        })
    }

    /// One git call in `repo`: its answer, "" when it fails.
    fn ask(&self, repo: &Path, args: &[&str]) -> String {
        self.git.run(repo, args).unwrap_or_default()
    }

    fn cached(&self, name: &str, max_s: i64, ask: impl FnOnce() -> Option<Value>) -> Option<Value> {
        let dir = std::env::temp_dir().join("ticketboard-cache");
        cached_in(&dir, self.fresh, name, max_s, ask)
    }

    /// `gh <args>` on `host` as JSON, kept 30 s; none when gh is not there or does not answer. gh never runs in a
    /// repo's folder: the repo is named in the arguments.
    fn gh(&self, host: &str, args: Vec<String>) -> Option<Value> {
        let github = self.github.as_ref()?;
        let name = json!([host, args]).to_string();
        self.cached(&name, GH_KEEP_S, || {
            let out = github.read_within(host, &args, GH_LIMIT).ok()?;
            serde_json::from_str(&out).ok()
        })
    }

    /// The host and `owner/name` of a repo's origin.
    fn origin(&self, repo: &Path) -> Option<(String, String)> {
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

impl Facts for Real {
    fn root(&self, cwd: &Path) -> Option<PathBuf> {
        let top = self.ask(cwd, &["rev-parse", "--show-toplevel"]);
        (!top.is_empty()).then(|| PathBuf::from(top))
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
            .filter(|n| n != "HEAD" && !key_of(n, keys).is_empty())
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
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    static COUNT: AtomicUsize = AtomicUsize::new(0);

    /// A temp folder, gone when dropped.
    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Temp {
            let name = format!(
                "prw-ticketboard-{}-{}",
                std::process::id(),
                COUNT.fetch_add(1, Ordering::SeqCst)
            );
            let path = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("a temp folder");
            Temp(path)
        }

        fn put(&self, name: &str, text: &str) {
            let file = self.0.join(name);
            fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
            fs::write(file, text).expect("a file");
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn loose_and_packed_refs_give_the_branches_that_carry_a_key() {
        let temp = Temp::new();
        temp.put("acme-platform/.git/refs/heads/feature/ABC-1", "x\n");
        temp.put("acme-platform/.git/refs/remotes/origin/fix/ABC-2", "x\n");
        temp.put(
            "acme-platform/.git/refs/remotes/origin/HEAD",
            "ref: refs/remotes/origin/main\n",
        );
        let packed = "# pack-refs with: peeled fully-peeled\n4be8 refs/remotes/origin/feature/ABC-3-x\n^4be8\n4be8 refs/heads/main\n4be8 refs/tags/ABC-4\n";
        temp.put("acme-platform/.git/packed-refs", packed);
        let keys: Vec<String> = ["ABC-1", "ABC-2", "ABC-3", "ABC-4"]
            .map(String::from)
            .to_vec();
        let real = Real::open().expect("git is installed");
        let found = real.key_branches(&temp.0.join("acme-platform"), &keys);
        assert_eq!(found, ["feature/ABC-1", "feature/ABC-3-x", "fix/ABC-2"]);
        assert!(real.key_branches(&temp.0.join("none"), &keys).is_empty());
    }

    #[test]
    fn files_leave_out_dot_folders_and_never_follow_a_link() {
        let temp = Temp::new();
        temp.put("a/b.xml", "<item/>");
        temp.put("a/c/d.md", "d");
        temp.put(".checkouts/e.xml", "e");
        temp.put("a/.hidden", "h");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&temp.0, temp.0.join("a/up")).expect("a link");
        let real = Real::open().expect("git is installed");
        let found: Vec<PathBuf> = real
            .files(&temp.0)
            .iter()
            .map(|p| p.strip_prefix(&temp.0).expect("below").to_path_buf())
            .collect();
        assert_eq!(found, [PathBuf::from("a/b.xml"), PathBuf::from("a/c/d.md")]);
        assert_eq!(real.siblings(&temp.0.join("a")).len(), 2); // a and .checkouts beside it
    }

    #[test]
    fn a_cached_answer_is_read_when_young_asked_again_when_old_or_fresh_and_none_is_not_kept() {
        let temp = Temp::new();
        let ask = |n: i64| move || Some(json!(n));
        assert_eq!(cached_in(&temp.0, false, "a", 30, ask(1)), Some(json!(1))); // asked, then written
        assert_eq!(cached_in(&temp.0, false, "a", 30, ask(2)), Some(json!(1))); // young: read
        assert_eq!(cached_in(&temp.0, false, "a", 0, ask(3)), Some(json!(3))); // older than 0 s: asked again
        assert_eq!(cached_in(&temp.0, true, "a", 30, ask(4)), Some(json!(4))); // fresh: asked again
        assert_eq!(cached_in(&temp.0, false, "a", 30, ask(5)), Some(json!(4))); // and kept
        assert_eq!(cached_in(&temp.0, false, "b", 30, || None), None);
        assert_eq!(cached_in(&temp.0, false, "b", 30, ask(6)), Some(json!(6))); // none was not kept
    }
}
