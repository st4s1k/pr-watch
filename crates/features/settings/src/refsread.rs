use std::path::Path;

use prw_action::action::{GrepWords, Refs};
use prw_core::git::{self, Git};
use prw_core::jira::confluence;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_core::GitError;
use prw_store::sessionreads::SessionReads;
use prw_types::binary::Binary;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::refcommits::RefCommits;
use crate::refconfluence::{self, RefConfluence};
use crate::refdocs::RefDocs;
use crate::refs::{label, line, Kind, RefRepos};

const HIDDEN: [&str; 2] = [":(exclude,glob)**/.*", ":(exclude,glob)**/.*/**"];

pub type Said = Result<String, (u8, String)>;

struct GrepQuery<'a> {
    words: &'a [String],
    options: &'a [&'a str],
    paths: &'a [&'a str],
}

pub struct RefRead<'a> {
    state_dir: &'a StateDir,
    git: Option<&'a dyn Git>,
    board: Result<&'a dyn TicketBoard, SignedOut>,
    sandboxed: bool,
}

impl<'a> RefRead<'a> {
    pub fn of(state_dir: &'a StateDir, git: Option<&'a dyn Git>) -> Self {
        Self {
            state_dir,
            git,
            board: Err(SignedOut::NothingSaved),
            sandboxed: false,
        }
    }

    #[must_use]
    pub fn with_board(mut self, board: Result<&'a dyn TicketBoard, SignedOut>) -> Self {
        self.board = board;
        self
    }

    #[must_use]
    pub fn with_sandboxed(mut self, sandboxed: bool) -> Self {
        self.sandboxed = sandboxed;
        self
    }

    pub fn in_sandbox() -> bool {
        std::env::var("PRW_SANDBOX")
            .is_ok_and(|value| !value.trim().is_empty() && value.trim() != "0")
    }

    fn page_id(record: &Value, path: &str) -> Result<String, (u8, String)> {
        if let Some(id) = record["pageId"].as_str().filter(|id| !id.is_empty()) {
            if !confluence::is_safe_page_id(id) {
                return Err(Self::fail(format!("invalid Confluence page id: {id}")));
            }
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

    pub(crate) fn note(record: &Value, commit: &str) -> Option<String> {
        let kind = Kind::of(record);
        if kind == Kind::Docs {
            return None;
        }
        let reading = match kind {
            Kind::Confluence => format!("reading {}", label(record).unwrap_or_default()),
            Kind::Git | Kind::Docs => {
                let shown = &commit[..7.min(commit.len())];
                format!(
                    "reading {} at {shown}",
                    record["branch"].as_str().unwrap_or("")
                )
            }
        };
        let who = Self::who(record);
        if let Some(error) = record["error"].as_str() {
            Some(format!("note: {who}: {error}; {reading}"))
        } else if record["fetchedAt"].is_null() {
            Some(format!(
                "note: {who}: never fetched here; {reading} as the folder has it (ticket-workflow read refs sync fetches it)"
            ))
        } else {
            None
        }
    }

    fn reading(&self, key: &str) -> Result<(String, Value, String), (u8, String)> {
        let (path, name) = RefRepos::of(self.state_dir).find(key).map_err(Self::fail)?;
        if !self.sandboxed && Kind::at(&path, self.git).ok() == Some(Kind::Git) {
            let stale = RefRepos::of(self.state_dir)
                .saved()
                .get(&path)
                .and_then(|record| record["fetchedAt"].as_str())
                .and_then(clock::parse)
                .is_none_or(|then| clock::now() - then > i64::from(clock::READ_FRESH));
            if stale {
                RefCommits::of(self.state_dir, self.git)
                    .with_board(self.board.clone())
                    .sync_one(&path, &name);
            }
        }
        let (record, commit) = RefCommits::of(self.state_dir, self.git)
            .with_board(self.board.clone())
            .commit_read(&path, &name)
            .map_err(Self::fail)?;
        if let Some(note) = Self::note(&record, &commit) {
            eprintln!("{note}");
        }
        Ok((path, record, commit))
    }

    fn told(syncing: bool, records: &[Value], now: i64) -> String {
        if records.is_empty() {
            return "no reference repos (Settings › Repos & rules › Reference repos, or reference_repos in config.json)\n".into();
        }
        records
            .iter()
            .map(|record| {
                let who = Self::who(record);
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
        match *said {
            Refs::Sync => self.repos(json, true),
            Refs::Status => self.repos(json, false),
            Refs::Show { repo, path } => self.show(repo, path),
            Refs::Ls { repo, dir } => self.ls(repo, dir),
            Refs::Diff { repo, from, paths } => self.diff(repo, from, paths),
            Refs::Permalink { repo, path, lines } => self.permalink(repo, path, lines),
            Refs::Grep(args) => self.grep(args),
        }
    }

    fn repos(&self, json: bool, syncing: bool) -> Said {
        let now = clock::now();
        let records = if syncing {
            RefCommits::of(self.state_dir, self.git)
                .with_board(self.board.clone())
                .sync()
        } else {
            RefRepos::of(self.state_dir).status_read()
        }
        .map_err(Self::fail)?;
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

    fn show(&self, key: &str, target: &str) -> Said {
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
        SessionReads::of(self.state_dir).noted(Self::who(&record), &commit, &[noted_path]);
        Ok(out)
    }

    fn ls(&self, key: &str, dir: Option<&str>) -> Said {
        let folder = dir.map_or("", |f| f.trim_matches('/'));
        let (path, record, commit) = self.reading(key)?;
        match Kind::of(&record) {
            Kind::Docs => RefDocs::of(&path).ls(folder).map_err(Self::fail),
            Kind::Confluence if folder.is_empty() => Ok(format!("{}\n", refconfluence::PAGE_FILE)),
            Kind::Confluence => Err(Self::fail(format!("{folder}: not a folder in this page"))),
            Kind::Git => self.ls_git(&path, &commit, folder),
        }
    }

    fn ls_git(&self, path: &str, commit: &str, folder: &str) -> Said {
        let tree = if folder.is_empty() {
            commit.to_string()
        } else {
            format!("{commit}:{folder}")
        };
        let entries = self
            .git()?
            .ls_tree(Path::new(path), &tree)
            .map_err(|failed| Self::fail(git::said(failed)))?;
        Ok(entries
            .into_iter()
            .fold(String::new(), |mut out, (name, is_dir)| {
                out.push_str(&name);
                if is_dir {
                    out.push('/');
                }
                out.push('\n');
                out
            }))
    }

    fn diff(&self, key: &str, since: &str, paths: &[&str]) -> Said {
        let (path, record, commit) = self.reading(key)?;
        match Kind::of(&record) {
            Kind::Docs => Ok(Self::whole_docs(&record, &path, paths)),
            Kind::Confluence => self.whole_page(&record, &path, paths),
            Kind::Git => self.diff_git(&path, since, &commit, paths),
        }
    }

    fn whole_docs(record: &Value, path: &str, paths: &[&str]) -> String {
        eprintln!(
            "note: {} is a docs folder with no history: the files whole as they are now",
            Self::who(record)
        );
        Self::headed(paths, |one| {
            RefDocs::of(path)
                .show(one)
                .unwrap_or_else(|_| "(not there)\n".into())
        })
    }

    fn whole_page(&self, record: &Value, path: &str, paths: &[&str]) -> Said {
        eprintln!(
            "note: {} is a Confluence page with no history: the page whole as it is now",
            Self::who(record)
        );
        let id = Self::page_id(record, path)?;
        let text = RefConfluence::of(self.state_dir)
            .read_text(&id)
            .unwrap_or_else(|_| "(not there)\n".into());
        let listed = if paths.is_empty() {
            &[refconfluence::PAGE_FILE]
        } else {
            paths
        };
        Ok(Self::headed(listed, |_| text.clone()))
    }

    fn diff_git(&self, path: &str, since: &str, commit: &str, paths: &[&str]) -> Said {
        let git = self.git()?;
        let dir = Path::new(path);
        if !since.parse().is_ok_and(|sha| git.has_commit(dir, &sha)) {
            eprintln!(
                "note: {} is not in the folder (main was rewritten): the files whole at {}",
                &since[..7.min(since.len())],
                &commit[..7.min(commit.len())]
            );
            return Ok(Self::headed(paths, |one| {
                git.show(dir, commit, one.trim_matches('/'))
                    .unwrap_or_default()
            }));
        }
        let list: Vec<String> = paths.iter().map(|one| (*one).to_string()).collect();
        git.diff_paths(dir, since, commit, &list)
            .map_err(|failed| Self::fail(git::said(failed)))
    }

    fn headed(paths: &[&str], text: impl Fn(&str) -> String) -> String {
        paths.iter().fold(String::new(), |mut out, one| {
            out.push_str("== ");
            out.push_str(one);
            out.push('\n');
            out.push_str(&text(one));
            out
        })
    }

    fn who(record: &Value) -> &str {
        record["name"].as_str().unwrap_or("")
    }

    fn grep_target(dir: &Path, target: &str) -> Result<String, (u8, String)> {
        if target.is_empty()
            || target.starts_with('/')
            || target.starts_with('\\')
            || target.starts_with(':')
            || target.contains('\0')
            || Path::new(target).is_absolute()
        {
            return Err(Self::fail(format!("{target}: not in the folder")));
        }
        let dir_str = dir.to_string_lossy();
        RefDocs::of(&dir_str)
            .inside(target)
            .ok_or_else(|| Self::fail(format!("{target}: not in the folder")))?;
        Ok(target.trim_end_matches('/').to_string())
    }

    fn grep_one(
        &self,
        path: &str,
        record: &Value,
        commit: &str,
        query: &GrepQuery<'_>,
        out: &mut String,
    ) -> Result<bool, (u8, String)> {
        let kind = Kind::of(record);
        let rev = match kind {
            Kind::Git => Some(commit.to_string()),
            Kind::Docs | Kind::Confluence => None,
        };
        let page_dir = if kind == Kind::Confluence {
            Some(
                RefConfluence::of(self.state_dir)
                    .page_dir(&Self::page_id(record, path)?)
                    .map_err(Self::fail)?,
            )
        } else {
            None
        };
        let dir = page_dir.as_deref().unwrap_or_else(|| Path::new(path));
        let mut targets: Vec<String> = query
            .paths
            .iter()
            .map(|one| Self::grep_target(dir, one))
            .collect::<Result<_, _>>()?;
        if matches!(kind, Kind::Docs | Kind::Confluence) {
            if targets.is_empty() {
                targets.push(".".into());
            }
            targets.extend(HIDDEN.iter().map(|one| (*one).to_string()));
        }
        let git = self.git()?;
        let (hit, found) = git
            .grep_at(dir, query.words, rev, &targets)
            .map_err(|failed| Self::fail(git::said(failed)))?;
        let who = Self::who(record);
        let prefix = match kind {
            Kind::Git => format!("{commit}:"),
            Kind::Docs | Kind::Confluence => String::new(),
        };
        for row in found.lines() {
            match row.strip_prefix(prefix.as_str()) {
                Some(rest) => {
                    out.push_str(who);
                    out.push(':');
                    out.push_str(rest);
                }
                None => out.push_str(row),
            }
            out.push('\n');
        }
        for one in Self::grepped(&found, &prefix, query.options) {
            let at = match kind {
                Kind::Git => git
                    .resolve(dir, &format!("{commit}:{one}"))
                    .map(|_| commit.to_string())
                    .unwrap_or_default(),
                Kind::Docs => RefDocs::of(path).file_hash(&one),
                Kind::Confluence => commit.to_string(),
            };
            if !at.is_empty() {
                SessionReads::of(self.state_dir).noted(who, &at, &[one]);
            }
        }
        Ok(hit)
    }

    fn grep(&self, args: &[&str]) -> Said {
        let GrepWords {
            options,
            patterns,
            repos: args,
            paths,
        } = GrepWords::of(args).map_err(|why| (2, why.line))?;
        if patterns.is_empty() || args.len() > 1 {
            return Err((
                2,
                "grep [<option>...] <pattern> [<repo>] [-- <path>...]".into(),
            ));
        }
        let keys: Vec<String> = if args.is_empty() {
            RefRepos::of(self.state_dir)
                .folders_read()
                .map_err(Self::fail)?
                .into_iter()
                .map(|(_, name)| name)
                .collect()
        } else {
            args.iter().map(std::string::ToString::to_string).collect()
        };
        let words: Vec<String> = options
            .iter()
            .chain(patterns.iter())
            .map(|word| (*word).to_string())
            .collect();
        let query = GrepQuery {
            words: &words,
            options: &options,
            paths: &paths,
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
            matched |= self.grep_one(&path, &record, &commit, &query, &mut out)?;
        }
        if matched {
            Ok(out)
        } else {
            Err((1, "no match".to_string()))
        }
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

    pub(crate) fn web_url(remote: &str) -> Option<String> {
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
            let who = Self::who(&record);
            return Ok(format!("{who}/{}\n", target.trim_matches('/')));
        }
        if Kind::of(&record) == Kind::Confluence {
            let web = record["web"].as_str().unwrap_or(&path);
            return Ok(format!("{web}\n"));
        }
        let git = self.git()?;
        let dir = Path::new(&path);
        let remote = git.remote_url(dir).unwrap_or_default();
        let who = Self::who(&record);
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
            url.push_str("#L");
            url.push_str(first);
            if let Some(l) = last {
                url.push_str("-L");
                url.push_str(l);
            }
        }
        Ok(format!("{url}\n"))
    }
}

#[cfg(test)]
#[path = "tests/refsread.rs"]
mod tests;
