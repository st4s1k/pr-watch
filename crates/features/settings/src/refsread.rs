//! `prw read refs sync|status|ls|show|grep|diff|permalink`: what a pass reads of the reference repos, a git repo at the
//! commit the last sync recorded, never from its own files, a folder with no git live from disk. A read notes on stderr when the repo was never fetched
//! here, its last sync failed, or is over an hour old.
use std::collections::BTreeMap;
use std::path::Path;

use prw_core::action::Refs;
use prw_core::git::{said, Git};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, keep, store};
use serde_json::Value;

use crate::refdocs::RefDocs;
use crate::refs::{label, line, Kind, RefRepos};

/// `{repo name: {path: the commit it was first read at}}` for one session.
pub type Reads = BTreeMap<String, BTreeMap<String, String>>;

const SESSION_READS: &str = "refs-session";
const OLD: i64 = 3600;
/// grep options whose value may be the next word (`-A 3`); `-e` takes the pattern the same way.
const VALUED: [&str; 8] = [
    "-A",
    "-B",
    "-C",
    "-m",
    "--after-context",
    "--before-context",
    "--context",
    "--max-count",
];

/// grep pathspecs that leave out hidden files and folders of a docs folder.
const HIDDEN: [&str; 2] = [":(exclude,glob)**/.*", ":(exclude,glob)**/.*/**"];

/// What a word prints, and its exit code: 0, or 1 for "no match" and a refusal.
pub type Said = Result<String, (u8, String)>;

/// What a pass reads of the reference repos of one state folder.
pub struct RefRead<'a> {
    state_dir: &'a StateDir,
}

impl<'a> RefRead<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn fail(why: impl std::fmt::Display) -> (u8, String) {
        (1, why.to_string())
    }

    fn read(path: &str, args: &[&str], also: &[i32]) -> Result<(i32, String), (u8, String)> {
        Git::find()
            .map_err(Self::fail)?
            .read(Path::new(path), args, also)
            .map_err(|failed| Self::fail(said(failed)))
    }

    /// The folder, record and commit of one repo, with the note on stderr when it is due.
    fn reading(&self, key: &str) -> Result<(String, Value, String), (u8, String)> {
        let (path, name) = RefRepos::of(self.state_dir).find(key).map_err(Self::fail)?;
        let (record, commit) = RefRepos::of(self.state_dir)
            .commit_read(&path, &name)
            .map_err(Self::fail)?;
        if Kind::of(&record) == Kind::Docs {
            return Ok((path, record, commit));
        }
        let (shown, now) = (&commit[..7.min(commit.len())], clock::now());
        let reading = format!(
            "reading {} at {shown}",
            record["branch"].as_str().unwrap_or("")
        );
        let who = record["name"].as_str().unwrap_or("");
        if let Some(error) = record["error"].as_str() {
            eprintln!("note: {who}: {error}; {reading}");
        } else if record["fetchedAt"].is_null() {
            eprintln!("note: {who}: never fetched here; {reading} as the folder has it (prw read refs sync fetches it)");
        } else if record["fetchedAt"]
            .as_str()
            .and_then(clock::parse)
            .is_some_and(|then| now - then > OLD)
        {
            eprintln!(
                "note: {who}: {}; prw read refs sync reads the latest main",
                line(&record, now)
            );
        }
        Ok((path, record, commit))
    }

    /// One line for each repo: what a sync fetched, or with no sync where each repo is.
    fn told(syncing: bool, records: &[Value], now: i64) -> String {
        if records.is_empty() {
            return "no reference repos (Settings → Reference repos, or reference_repos in config.json)\n".into();
        }
        records
            .iter()
            .map(|record| {
                let who = record["name"].as_str().unwrap_or("");
                match (syncing, record["error"].is_null()) {
                    (true, true) => format!("{who}: {}\n", label(record).unwrap_or_default()),
                    (false, _) => format!(
                        "{who}: {}  ({})\n",
                        line(record, now),
                        record["path"].as_str().unwrap_or("")
                    ),
                    (true, false) => format!("{who}: {}\n", line(record, now)),
                }
            })
            .collect()
    }

    /// `prw read refs <said>`; `json` for status and sync. The call is parsed in prw-core (`Refs`).
    pub fn run(&self, json: bool, said: Refs) -> Said {
        let state_dir = self.state_dir;
        match said {
            Refs::Sync | Refs::Status => {
                let (syncing, now) = (said == Refs::Sync, clock::now());
                let records = if syncing {
                    RefRepos::of(state_dir).sync()
                } else {
                    RefRepos::of(state_dir).status()
                };
                let failed = syncing && records.iter().any(|r| !r["error"].is_null());
                let out = if json {
                    prw_core::wire::json(serde_json::json!({"repos": records}))
                } else {
                    Self::told(syncing, &records, now)
                };
                if failed {
                    Err((1, out.trim_end().to_string()))
                } else {
                    Ok(out)
                }
            }
            Refs::Show {
                repo: key,
                path: target,
            } => {
                let (path, record, commit) = self.reading(key)?;
                let clean = target.trim_matches('/');
                let (out, commit) = match Kind::of(&record) {
                    Kind::Git => (
                        Self::read(&path, &["show", &format!("{commit}:{clean}")], &[])?.1,
                        commit,
                    ),
                    Kind::Docs => (
                        RefDocs::of(&path).show(clean).map_err(Self::fail)?,
                        RefDocs::of(&path).file_hash(clean),
                    ),
                };
                self.noted(
                    record["name"].as_str().unwrap_or(""),
                    &commit,
                    &[clean.to_string()],
                );
                Ok(out)
            }
            Refs::Ls { repo: key, dir } => {
                let folder = dir.map_or("", |f| f.trim_matches('/'));
                let (path, record, commit) = self.reading(key)?;
                if Kind::of(&record) == Kind::Docs {
                    return RefDocs::of(&path).ls(folder).map_err(Self::fail);
                }
                let tree = if folder.is_empty() {
                    commit
                } else {
                    format!("{commit}:{folder}")
                };
                let (_, out) = Self::read(&path, &["ls-tree", "-z", &tree], &[])?;
                Ok(out
                    .split('\0')
                    .filter(|entry| !entry.is_empty())
                    .filter_map(|entry| {
                        entry.split_once('\t').map(|(info, name)| {
                            format!(
                                "{name}{}\n",
                                if info.split(' ').nth(1) == Some("tree") {
                                    "/"
                                } else {
                                    ""
                                }
                            )
                        })
                    })
                    .collect())
            }
            Refs::Diff {
                repo: key,
                from: since,
                paths,
            } => {
                let (path, record, commit) = self.reading(key)?;
                if Kind::of(&record) == Kind::Docs {
                    eprintln!(
                        "note: {} is a docs folder with no history: the files whole as they are now",
                        record["name"].as_str().unwrap_or("")
                    );
                    return Ok(paths
                        .iter()
                        .map(|one| {
                            format!(
                                "== {one}\n{}",
                                RefDocs::of(&path)
                                    .show(one)
                                    .unwrap_or_else(|_| "(not there)\n".into())
                            )
                        })
                        .collect());
                }
                if Self::read(
                    &path,
                    &["cat-file", "-e", &format!("{since}^{{commit}}")],
                    &[],
                )
                .is_err()
                {
                    eprintln!(
                        "note: {} is not in the folder (main was rewritten): the files whole at {}",
                        &since[..7.min(since.len())],
                        &commit[..7]
                    );
                    let mut out = String::new();
                    for one in paths {
                        let shown = Self::read(
                            &path,
                            &["show", &format!("{commit}:{}", one.trim_matches('/'))],
                            &[128],
                        )
                        .map(|(_, text)| text)
                        .unwrap_or_default();
                        out.push_str(&format!("== {one}\n{shown}"));
                    }
                    return Ok(out);
                }
                let mut args = vec!["diff", since, &commit, "--"];
                args.extend(paths);
                Self::read(&path, &args, &[]).map(|(_, out)| out)
            }
            Refs::Permalink { repo, path, lines } => self.permalink(repo, path, lines),
            Refs::Grep(args) => self.grep(args),
        }
    }

    fn grep(&self, args: &[&str]) -> Said {
        let (mut args, paths) = match args.iter().position(|a| *a == "--") {
            Some(at) => (args[..at].to_vec(), args[at + 1..].to_vec()),
            None => (args.to_vec(), Vec::new()),
        };
        let (mut options, mut patterns): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        while args.first().is_some_and(|a| a.starts_with('-')) {
            let option = args.remove(0);
            if (option == "-e" || VALUED.contains(&option)) && !args.is_empty() {
                let target = if option == "-e" {
                    &mut patterns
                } else {
                    &mut options
                };
                target.extend([option.to_string(), args.remove(0).to_string()]);
            } else {
                options.push(option.to_string());
            }
        }
        if patterns.is_empty() && !args.is_empty() {
            patterns = vec!["-e".into(), args.remove(0).into()];
        }
        if patterns.is_empty() || args.len() > 1 {
            return Err((
                2,
                "grep [<option>...] <pattern> [<repo>] [-- <path>...]".into(),
            ));
        }
        let keys: Vec<String> = if args.is_empty() {
            RefRepos::of(self.state_dir)
                .folders()
                .into_iter()
                .map(|(_, name)| name)
                .collect()
        } else {
            args.iter().map(|a| a.to_string()).collect()
        };
        let (mut out, mut matched) = (String::new(), false);
        for key in &keys {
            let (path, record, commit) = match self.reading(key) {
                Ok(found) => found,
                Err(why) if args.is_empty() => {
                    eprintln!("prw: {}", why.1);
                    continue;
                }
                Err(why) => return Err(why),
            };
            let kind = Kind::of(&record);
            let mut git: Vec<&str> = vec!["grep", "-n", "-I"];
            git.extend(
                options
                    .iter()
                    .map(String::as_str)
                    .chain(patterns.iter().map(String::as_str)),
            );
            match kind {
                Kind::Git => git.extend([commit.as_str(), "--"]),
                Kind::Docs => git.extend(["--no-index", "--"]),
            }
            git.extend(paths.iter().copied());
            if kind == Kind::Docs {
                git.extend(if paths.is_empty() {
                    vec!["."]
                } else {
                    Vec::new()
                });
                git.extend(HIDDEN);
            }
            let (code, found) = Self::read(&path, &git, &[1])?;
            let who = record["name"].as_str().unwrap_or("");
            let prefix = match kind {
                Kind::Git => format!("{commit}:"),
                Kind::Docs => String::new(),
            };
            for row in found.lines() {
                match row.strip_prefix(prefix.as_str()) {
                    Some(rest) => out.push_str(&format!("{who}:{rest}\n")),
                    None => out.push_str(&format!("{row}\n")),
                }
            }
            for one in Self::grepped(&found, &prefix, &options) {
                let at = match kind {
                    Kind::Git => {
                        Self::read(&path, &["cat-file", "-e", &format!("{commit}:{one}")], &[])
                            .map(|_| commit.clone())
                            .unwrap_or_default()
                    }
                    Kind::Docs => RefDocs::of(&path).file_hash(&one),
                };
                if !at.is_empty() {
                    self.noted(who, &at, &[one]);
                }
            }
            matched |= code == 0;
        }
        if matched {
            Ok(out)
        } else {
            Err((1, "no match".to_string()))
        }
    }

    /// The session's reads (`PR_WATCH_BACKGROUND`) kept with `paths` of `repo`, each at the commit it was first read at.
    pub fn noted(&self, repo: &str, commit: &str, paths: &[String]) {
        let Ok(session) = std::env::var("PR_WATCH_BACKGROUND") else {
            return;
        };
        if session.is_empty() || repo.is_empty() || paths.is_empty() {
            return;
        }
        let Ok(mut conn) = store::open(&self.state_dir.db()) else {
            return;
        };
        let mut kept = Self::reads_of(&conn, &session);
        let mine = kept.entry(repo.to_string()).or_default();
        for one in paths {
            mine.entry(one.clone())
                .or_insert_with(|| commit.to_string());
        }
        if let Ok(text) = serde_json::to_string(&kept) {
            let _ = keep::note_put(&mut conn, SESSION_READS, &session, &text);
        }
    }

    pub fn reads_of(conn: &Connection, session: &str) -> Reads {
        keep::note_get(conn, SESSION_READS, session)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn forget_reads(conn: &mut Connection, session: &str) {
        let _ = keep::note_del(conn, SESSION_READS, session);
    }

    fn match_path(rest: &str) -> Option<&str> {
        for (at, _) in rest.match_indices(':') {
            if at == 0 {
                continue;
            }
            if let Some((digits, _)) = rest[at + 1..].split_once(':') {
                if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                    return Some(&rest[..at]);
                }
            }
        }
        None
    }

    /// The files a grep's rows name; `prefix` is what git puts before each row ("<commit>:"), "" with `--no-index`.
    fn grepped(found: &str, prefix: &str, options: &[String]) -> Vec<String> {
        let short = |flag: char| {
            options
                .iter()
                .any(|o| o.starts_with('-') && !o.starts_with("--") && o[1..].contains(flag))
        };
        let names = options
            .iter()
            .any(|o| o == "--files-with-matches" || o == "--name-only")
            || short('l');
        let counts = options.iter().any(|o| o == "--count") || short('c');
        let mut list: Vec<String> = found
            .lines()
            .filter_map(|line| line.strip_prefix(prefix))
            .filter_map(|rest| {
                if names {
                    Some(rest.to_string())
                } else if counts {
                    rest.rsplit_once(':').map(|(file, _)| file.to_string())
                } else {
                    Self::match_path(rest).map(String::from)
                }
            })
            .collect();
        list.sort();
        list.dedup();
        list
    }

    /// https://<host>/<owner>/<repo> for a GitHub remote URL (https, ssh or user@host:owner/repo), else None.
    fn web_url(remote: &str) -> Option<String> {
        let url = remote.trim().trim_end_matches('/').trim_end_matches(".git");
        let (host, repo) = if let Some((_, rest)) = url.split_once("://") {
            let rest = rest.rsplit_once('@').map_or(rest, |(_, after)| after);
            let (host, repo) = rest.split_once('/')?;
            (host.split(':').next()?.to_string(), repo.to_string())
        } else {
            let rest = url.rsplit_once('@').map_or(url, |(_, after)| after);
            let (host, repo) = rest.split_once(':')?;
            (host.to_string(), repo.to_string())
        };
        (repo.split('/').count() == 2
            && !host.is_empty()
            && !host.contains('/')
            && !repo.starts_with('/'))
        .then(|| format!("https://{host}/{repo}"))
    }

    /// https://github.com/<owner>/<repo> for a github.com remote URL, else None (another host, or no remote).
    pub(crate) fn github_web_url(remote: &str) -> Option<String> {
        Self::web_url(remote).filter(|url| url.starts_with("https://github.com/"))
    }

    fn permalink(&self, key: &str, target: &str, lines: Option<&str>) -> Said {
        let (path, record, commit) = self.reading(key)?;
        if Kind::of(&record) == Kind::Docs {
            let who = record["name"].as_str().unwrap_or("");
            return Ok(format!("{who}/{}\n", target.trim_matches('/')));
        }
        let (_, remote) = Self::read(&path, &["config", "--get", "remote.origin.url"], &[1])?;
        let who = record["name"].as_str().unwrap_or("");
        let base = Self::web_url(&remote).ok_or_else(|| {
            Self::fail(format!(
                "{who}: origin ({}) is not a GitHub URL",
                if remote.trim().is_empty() {
                    "none"
                } else {
                    remote.trim()
                }
            ))
        })?;
        let target = target.trim_matches('/');
        let kind = if target.is_empty() {
            "tree".to_string()
        } else {
            Self::read(
                &path,
                &["cat-file", "-t", &format!("{commit}:{target}")],
                &[],
            )?
            .1
            .trim()
            .to_string()
        };
        let mut url = format!(
            "{base}/{}/{commit}/{target}",
            if kind == "tree" { "tree" } else { "blob" }
        );
        if let Some(lines) = lines {
            let text = lines.trim_start_matches('L');
            let (first, last) = text
                .split_once('-')
                .map_or((text, None), |(a, b)| (a, Some(b.trim_start_matches('L'))));
            if first.is_empty()
                || !first.chars().all(|c| c.is_ascii_digit())
                || last.is_some_and(|l| l.is_empty() || !l.chars().all(|c| c.is_ascii_digit()))
            {
                return Err(Self::fail(format!(
                    "not a line or a range of lines: {lines}"
                )));
            }
            url.push_str(&format!(
                "#L{first}{}",
                last.map_or(String::new(), |l| format!("-L{l}"))
            ));
        }
        Ok(format!("{url}\n"))
    }
}

#[cfg(test)]
#[path = "tests/refsread.rs"]
mod tests;
