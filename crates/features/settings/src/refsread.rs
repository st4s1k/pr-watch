use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::ops::{Deref, DerefMut};
use std::path::Path;

use prw_action::action::{GrepWords, Refs};
use prw_core::git::{self, Git};
use prw_core::jira::confluence;
use prw_core::ticketboard::TicketBoard;
use prw_core::GitError;
use prw_store::store::Db;
use prw_store::{keep, store};
use prw_types::binary::Binary;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::refcommits::RefCommits;
use crate::refconfluence::{self, RefConfluence};
use crate::refdocs::RefDocs;
use crate::refs::{label, line, Kind, RefRepos};

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Reads(BTreeMap<String, BTreeMap<String, String>>);

impl Deref for Reads {
    type Target = BTreeMap<String, BTreeMap<String, String>>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Reads {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl IntoIterator for Reads {
    type Item = (String, BTreeMap<String, String>);
    type IntoIter = std::collections::btree_map::IntoIter<String, BTreeMap<String, String>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a Reads {
    type Item = (&'a String, &'a BTreeMap<String, String>);
    type IntoIter = std::collections::btree_map::Iter<'a, String, BTreeMap<String, String>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

const SESSION_READS: &str = "refs-session";
const OLD: i64 = 3600;
const HIDDEN: [&str; 2] = [":(exclude,glob)**/.*", ":(exclude,glob)**/.*/**"];

pub type Said = Result<String, (u8, String)>;

pub struct RefRead<'a> {
    state_dir: &'a StateDir,
    git: Option<&'a dyn Git>,
    board: Option<&'a dyn TicketBoard>,
}

impl<'a> RefRead<'a> {
    pub fn of(state_dir: &'a StateDir, git: Option<&'a dyn Git>) -> Self {
        Self {
            state_dir,
            git,
            board: None,
        }
    }

    #[must_use]
    pub fn with_board(mut self, board: Option<&'a dyn TicketBoard>) -> Self {
        self.board = board;
        self
    }

    fn page_id(record: &Value, path: &str) -> Result<String, (u8, String)> {
        if let Some(id) = record["pageId"].as_str().filter(|id| !id.is_empty()) {
            return Ok(id.to_string());
        }
        confluence::parse_address(path)
            .map(|addr| addr.id)
            .map_err(Self::fail)
    }

    fn fail(why: impl std::fmt::Display) -> (u8, String) {
        (1, why.to_string())
    }

    fn git(&self) -> Result<&'a dyn Git, (u8, String)> {
        self.git.ok_or_else(|| Self::fail(GitError::NoGit))
    }

    fn reading(&self, key: &str) -> Result<(String, Value, String), (u8, String)> {
        let (path, name) = RefRepos::of(self.state_dir).find(key).map_err(Self::fail)?;
        let (record, commit) = RefCommits::of(self.state_dir, self.git)
            .with_board(self.board)
            .commit_read(&path, &name)
            .map_err(Self::fail)?;
        let kind = Kind::of(&record);
        if kind == Kind::Docs {
            return Ok((path, record, commit));
        }
        let now = clock::now();
        let reading = match kind {
            Kind::Confluence => format!("reading {}", label(&record).unwrap_or_default()),
            Kind::Git | Kind::Docs => {
                let shown = &commit[..7.min(commit.len())];
                format!(
                    "reading {} at {shown}",
                    record["branch"].as_str().unwrap_or("")
                )
            }
        };
        let who = record["name"].as_str().unwrap_or("");
        if let Some(error) = record["error"].as_str() {
            eprintln!("note: {who}: {error}; {reading}");
        } else if record["fetchedAt"].is_null() {
            eprintln!("note: {who}: never fetched here; {reading} as the folder has it (ticket-workflow read refs sync fetches it)");
        } else if record["fetchedAt"]
            .as_str()
            .and_then(clock::parse)
            .is_some_and(|then| now - then > OLD)
        {
            eprintln!(
                "note: {who}: {}; ticket-workflow read refs sync reads the latest main",
                line(&record, now)
            );
        }
        Ok((path, record, commit))
    }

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

    pub fn run(&self, json: bool, said: &Refs<'_>) -> Said {
        let state_dir = self.state_dir;
        match *said {
            Refs::Sync | Refs::Status => {
                let (syncing, now) = (*said == Refs::Sync, clock::now());
                let records = if syncing {
                    RefCommits::of(state_dir, self.git)
                        .with_board(self.board)
                        .sync()
                } else {
                    RefRepos::of(state_dir).status()
                };
                let failed = syncing && records.iter().any(|r| !r["error"].is_null());
                let out = if json {
                    prw_action::wire::json(serde_json::json!({"repos": records}))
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
                let (out, commit, noted_path) = match Kind::of(&record) {
                    Kind::Git => (
                        self.git()?
                            .show(Path::new(&path), &commit, clean)
                            .map_err(|failed| Self::fail(git::said(failed)))?,
                        commit,
                        clean.to_string(),
                    ),
                    Kind::Docs => (
                        RefDocs::of(&path).show(clean).map_err(Self::fail)?,
                        RefDocs::of(&path).file_hash(clean),
                        clean.to_string(),
                    ),
                    Kind::Confluence => {
                        let id = Self::page_id(&record, &path)?;
                        let text = RefConfluence::of(self.state_dir)
                            .read_text(&id)
                            .map_err(Self::fail)?;
                        (text, commit, refconfluence::PAGE_FILE.to_string())
                    }
                };
                self.noted(
                    record["name"].as_str().unwrap_or(""),
                    &commit,
                    &[noted_path],
                );
                Ok(out)
            }
            Refs::Ls { repo: key, dir } => {
                let folder = dir.map_or("", |f| f.trim_matches('/'));
                let (path, record, commit) = self.reading(key)?;
                if Kind::of(&record) == Kind::Docs {
                    return RefDocs::of(&path).ls(folder).map_err(Self::fail);
                }
                if Kind::of(&record) == Kind::Confluence {
                    if !folder.is_empty() {
                        return Err(Self::fail(format!("{folder}: not a folder in this page")));
                    }
                    return Ok(format!("{}\n", refconfluence::PAGE_FILE));
                }
                let tree = if folder.is_empty() {
                    commit
                } else {
                    format!("{commit}:{folder}")
                };
                let entries = self
                    .git()?
                    .ls_tree(Path::new(&path), &tree)
                    .map_err(|failed| Self::fail(git::said(failed)))?;
                Ok(entries
                    .into_iter()
                    .fold(String::new(), |mut out, (name, is_dir)| {
                        let _ = writeln!(out, "{name}{}", if is_dir { "/" } else { "" });
                        out
                    }))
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
                    return Ok(paths.iter().fold(String::new(), |mut out, one| {
                        let _ = write!(
                            out,
                            "== {one}\n{}",
                            RefDocs::of(&path)
                                .show(one)
                                .unwrap_or_else(|_| "(not there)\n".into())
                        );
                        out
                    }));
                }
                if Kind::of(&record) == Kind::Confluence {
                    eprintln!(
                        "note: {} is a Confluence page with no history: the page whole as it is now",
                        record["name"].as_str().unwrap_or("")
                    );
                    let id = Self::page_id(&record, &path)?;
                    let text = RefConfluence::of(self.state_dir)
                        .read_text(&id)
                        .unwrap_or_else(|_| "(not there)\n".into());
                    let listed: Vec<&str> = if paths.is_empty() {
                        vec![refconfluence::PAGE_FILE]
                    } else {
                        paths.to_vec()
                    };
                    return Ok(listed.iter().fold(String::new(), |mut out, one| {
                        let _ = write!(out, "== {one}\n{text}");
                        out
                    }));
                }
                let git = self.git()?;
                let dir = Path::new(&path);
                if !since.parse().is_ok_and(|sha| git.has_commit(dir, &sha)) {
                    eprintln!(
                        "note: {} is not in the folder (main was rewritten): the files whole at {}",
                        &since[..7.min(since.len())],
                        &commit[..7.min(commit.len())]
                    );
                    let mut out = String::new();
                    for one in paths {
                        let shown = git
                            .show(dir, &commit, one.trim_matches('/'))
                            .unwrap_or_default();
                        let _ = write!(out, "== {one}\n{shown}");
                    }
                    return Ok(out);
                }
                let list: Vec<String> = paths.iter().map(|one| (*one).to_string()).collect();
                git.diff_paths(dir, since, &commit, &list)
                    .map_err(|failed| Self::fail(git::said(failed)))
            }
            Refs::Permalink { repo, path, lines } => self.permalink(repo, path, lines),
            Refs::Grep(args) => self.grep(args),
        }
    }

    fn grep(&self, args: &[&str]) -> Said {
        let GrepWords {
            options,
            patterns,
            repos: args,
            paths,
        } = GrepWords::of(args);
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
            args.iter().map(std::string::ToString::to_string).collect()
        };
        let (mut out, mut matched) = (String::new(), false);
        for key in &keys {
            let (path, record, commit) = match self.reading(key) {
                Ok(found) => found,
                Err(why) if args.is_empty() => {
                    eprintln!("{}: {}", Binary::name(), why.1);
                    continue;
                }
                Err(why) => return Err(why),
            };
            let kind = Kind::of(&record);
            let words: Vec<String> = options
                .iter()
                .chain(patterns.iter())
                .map(|word| (*word).to_string())
                .collect();
            let rev = match kind {
                Kind::Git => Some(commit.clone()),
                Kind::Docs | Kind::Confluence => None,
            };
            let mut targets: Vec<String> = paths.iter().map(|one| (*one).to_string()).collect();
            if matches!(kind, Kind::Docs | Kind::Confluence) {
                if paths.is_empty() {
                    targets.push(".".into());
                }
                targets.extend(HIDDEN.iter().map(|one| (*one).to_string()));
            }
            let git = self.git()?;
            let page_dir = if kind == Kind::Confluence {
                Some(RefConfluence::of(self.state_dir).page_dir(&Self::page_id(&record, &path)?))
            } else {
                None
            };
            let dir = page_dir.as_deref().unwrap_or_else(|| Path::new(&path));
            let (hit, found) = git
                .grep_at(dir, &words, rev, &targets)
                .map_err(|failed| Self::fail(git::said(failed)))?;
            let who = record["name"].as_str().unwrap_or("");
            let prefix = match kind {
                Kind::Git => format!("{commit}:"),
                Kind::Docs | Kind::Confluence => String::new(),
            };
            for row in found.lines() {
                match row.strip_prefix(prefix.as_str()) {
                    Some(rest) => {
                        let _ = writeln!(out, "{who}:{rest}");
                    }
                    None => {
                        let _ = writeln!(out, "{row}");
                    }
                }
            }
            for one in Self::grepped(&found, &prefix, &options) {
                let at = match kind {
                    Kind::Git => git
                        .resolve(dir, &format!("{commit}:{one}"))
                        .map(|_| commit.clone())
                        .unwrap_or_default(),
                    Kind::Docs => RefDocs::of(&path).file_hash(&one),
                    Kind::Confluence => commit.clone(),
                };
                if !at.is_empty() {
                    self.noted(who, &at, &[one]);
                }
            }
            matched |= hit;
        }
        if matched {
            Ok(out)
        } else {
            Err((1, "no match".to_string()))
        }
    }

    pub fn noted(&self, repo: &str, commit: &str, paths: &[String]) {
        let Ok(session) = std::env::var("PR_WATCH_BACKGROUND") else {
            return;
        };
        if session.is_empty() || repo.is_empty() || paths.is_empty() {
            return;
        }
        let Ok(conn) = store::open(&self.state_dir.db()) else {
            return;
        };
        let mut kept = Self::reads_of(&conn, &session);
        let mine = kept.entry(repo.to_string()).or_default();
        for one in paths {
            mine.entry(one.clone())
                .or_insert_with(|| commit.to_string());
        }
        if let Ok(text) = serde_json::to_string(&kept) {
            let _ = keep::Keep::on(&conn).note_put(SESSION_READS, &session, &text);
        }
    }

    pub fn reads_of(conn: &Db, session: &str) -> Reads {
        keep::Keep::on(conn)
            .note_get(SESSION_READS, session)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn forget_reads(conn: &mut Db, session: &str) {
        let _ = keep::Keep::on(conn).note_del(SESSION_READS, session);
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

    fn grepped(found: &str, prefix: &str, options: &[&str]) -> Vec<String> {
        let short = |flag: char| {
            options
                .iter()
                .any(|o| o.starts_with('-') && !o.starts_with("--") && o[1..].contains(flag))
        };
        let names = options
            .iter()
            .any(|o| matches!(*o, "--files-with-matches" | "--name-only"))
            || short('l');
        let counts = options.contains(&"--count") || short('c');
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

    pub(crate) fn github_web_url(remote: &str) -> Option<String> {
        Self::web_url(remote).filter(|url| url.starts_with("https://github.com/"))
    }

    fn permalink(&self, key: &str, target: &str, lines: Option<&str>) -> Said {
        let (path, record, commit) = self.reading(key)?;
        if Kind::of(&record) == Kind::Docs {
            let who = record["name"].as_str().unwrap_or("");
            return Ok(format!("{who}/{}\n", target.trim_matches('/')));
        }
        if Kind::of(&record) == Kind::Confluence {
            let web = record["web"].as_str().unwrap_or(&path);
            return Ok(format!("{web}\n"));
        }
        let git = self.git()?;
        let dir = Path::new(&path);
        let remote = git.remote_url(dir).unwrap_or_default();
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
            git.object_kind(dir, &format!("{commit}:{target}"))
                .map_err(|failed| Self::fail(git::said(failed)))?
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
            let _ = write!(
                url,
                "#L{first}{}",
                last.map_or(String::new(), |l| format!("-L{l}"))
            );
        }
        Ok(format!("{url}\n"))
    }
}

#[cfg(test)]
#[path = "tests/refsread.rs"]
mod tests;
