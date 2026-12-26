use super::short;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

const RECENT_COMMITS: &str = "200";
const NAMED_FILES: usize = 5;
const NAMED_SHAS: usize = 5;
const REVERT_PREFIX: &str = "This reverts commit ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoneFile {
    pub path: String,
    pub main_sha: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UndoesMain {
    pub hits: Vec<UndoneFile>,
}

struct Candidate {
    main_sha: String,
    is_delete: bool,
}

struct RawEntry<'a> {
    old_blob: &'a str,
    new_blob: &'a str,
    path: &'a str,
}

impl UndoesMain {
    pub fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }

    pub fn files(&self) -> Vec<String> {
        self.hits.iter().map(|hit| hit.path.clone()).collect()
    }

    pub fn shas(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for hit in &self.hits {
            let s = short(&hit.main_sha);
            if seen.insert(s.clone()) {
                out.push(s);
            }
        }
        out
    }

    pub fn line(&self) -> String {
        let count = self.hits.len();
        let noun = if count == 1 { "file" } else { "files" };
        let files = Self::joined(&self.files(), NAMED_FILES);
        let shas = Self::joined(&self.shas(), NAMED_SHAS);
        format!(
            "the change puts {count} {noun} back as main had them before: {files} (main changed them in {shas}); put your own edits on main with git rebase"
        )
    }

    pub fn report(&self) -> String {
        let mut out = self.line();
        out.push_str("\n\n");
        for hit in &self.hits {
            let _ = writeln!(out, "{} (main {})", hit.path, short(&hit.main_sha));
        }
        out
    }

    pub fn check_repo(run: &dyn Fn(&[&str]) -> String, main_ref: &str, sha: &str) -> Self {
        let range = format!("{main_ref}...{sha}");
        let diff_raw = run(&[
            "-c",
            "core.quotePath=false",
            "diff",
            "--raw",
            "--no-abbrev",
            "--no-renames",
            &range,
        ]);
        let changed = Self::parse_change_blobs(&diff_raw);
        if changed.is_empty() {
            return Self::default();
        }
        let mut paths: Vec<&str> = changed.keys().map(String::as_str).collect();
        paths.sort_unstable();
        let (log_raw, bounded) = Self::recent_log(run, main_ref, &paths);
        if log_raw.is_empty() {
            return Self::default();
        }
        let mut found = Self::match_changes(&changed, &log_raw);
        if found.is_empty() {
            return Self::default();
        }
        let excluded = Self::excluded_paths(run, main_ref, sha);
        found.retain(|path, _| !excluded.contains(path));
        if found.is_empty() {
            return Self::default();
        }
        let has_nonzero_undo = found.values().any(|hit| !hit.is_delete);
        let after_base = if has_nonzero_undo {
            HashSet::new()
        } else {
            Self::commits_after_base(run, main_ref, sha, bounded)
        };
        Self::finish(found, has_nonzero_undo, &after_base)
    }

    fn recent_log(
        run: &dyn Fn(&[&str]) -> String,
        main_ref: &str,
        paths: &[&str],
    ) -> (String, bool) {
        let older = format!("{main_ref}~{RECENT_COMMITS}");
        let bounded_range = format!("{older}..{main_ref}");
        let log_raw = Self::run_log(run, &bounded_range, paths);
        if !log_raw.is_empty() {
            return (log_raw, true);
        }
        if !run(&["rev-parse", "--verify", "--quiet", &older]).is_empty() {
            return (String::new(), true);
        }
        (Self::run_log(run, main_ref, paths), false)
    }

    fn run_log(run: &dyn Fn(&[&str]) -> String, range: &str, paths: &[&str]) -> String {
        let mut args = vec![
            "-c",
            "core.quotePath=false",
            "log",
            "--raw",
            "--no-abbrev",
            "--no-renames",
            "--format=%H",
            "-m",
            "--first-parent",
            "-n",
            RECENT_COMMITS,
            range,
            "--",
        ];
        args.extend(paths.iter().copied());
        run(&args)
    }

    fn excluded_paths(
        run: &dyn Fn(&[&str]) -> String,
        main_ref: &str,
        sha: &str,
    ) -> HashSet<String> {
        let log_range = format!("{main_ref}..{sha}");
        let messages = run(&["log", "--format=%B", &log_range]);
        let mut excluded = HashSet::new();
        for rev in Self::reverted_shas(&messages) {
            let files = run(&[
                "-c",
                "core.quotePath=false",
                "diff-tree",
                "--no-commit-id",
                "--name-only",
                "-r",
                "--root",
                &rev,
            ]);
            for path in files.lines().filter(|l| !l.is_empty()) {
                excluded.insert(path.to_string());
            }
        }
        excluded
    }

    fn commits_after_base(
        run: &dyn Fn(&[&str]) -> String,
        main_ref: &str,
        sha: &str,
        bounded: bool,
    ) -> HashSet<String> {
        let out = if bounded {
            let range = format!("{main_ref}~{RECENT_COMMITS}..{main_ref}");
            let exclude = format!("^{sha}");
            run(&["rev-list", &range, &exclude])
        } else {
            let range = format!("{sha}..{main_ref}");
            run(&["rev-list", &range])
        };
        out.lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect()
    }

    pub fn reverted_shas(messages: &str) -> Vec<String> {
        let mut out = Vec::new();
        for line in messages.lines() {
            let mut rest = line;
            while let Some(pos) = rest.find(REVERT_PREFIX) {
                let after = &rest[pos + REVERT_PREFIX.len()..];
                let hex: String = after.chars().take_while(char::is_ascii_hexdigit).collect();
                if (7..=40).contains(&hex.len()) {
                    out.push(hex);
                }
                rest = after;
            }
        }
        out
    }

    pub fn from_history(diff_raw: &str, log_raw: &str, excluded: &HashSet<String>) -> Self {
        let changed = Self::parse_change_blobs(diff_raw);
        if changed.is_empty() {
            return Self::default();
        }
        let mut found = Self::match_changes(&changed, log_raw);
        found.retain(|path, _| !excluded.contains(path));
        let has_nonzero_undo = found.values().any(|hit| !hit.is_delete);
        Self::finish(found, has_nonzero_undo, &HashSet::new())
    }

    fn match_changes(
        changed: &HashMap<String, String>,
        log_raw: &str,
    ) -> HashMap<String, Candidate> {
        let mut main_blobs: HashMap<&str, &str> = HashMap::new();
        let mut found: HashMap<String, Candidate> = HashMap::new();
        let mut current_sha = "";
        for line in log_raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(entry) = Self::parse_raw_line(line) {
                if current_sha.is_empty() {
                    continue;
                }
                let main_blob = *main_blobs.entry(entry.path).or_insert(entry.new_blob);
                if found.contains_key(entry.path) {
                    continue;
                }
                if let Some(change_blob) = changed.get(entry.path) {
                    if change_blob == entry.old_blob && change_blob != main_blob {
                        let is_delete = Self::is_null_oid(change_blob);
                        found.insert(
                            entry.path.to_string(),
                            Candidate {
                                main_sha: current_sha.to_string(),
                                is_delete,
                            },
                        );
                    }
                }
            } else if (7..=40).contains(&trimmed.len())
                && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
            {
                current_sha = trimmed;
            }
        }
        found
    }

    fn finish(
        found: HashMap<String, Candidate>,
        has_nonzero_undo: bool,
        after_base: &HashSet<String>,
    ) -> Self {
        let mut hits: Vec<UndoneFile> = found
            .into_iter()
            .filter(|(_, hit)| {
                !hit.is_delete || has_nonzero_undo || after_base.contains(&hit.main_sha)
            })
            .map(|(path, hit)| UndoneFile {
                path,
                main_sha: hit.main_sha,
            })
            .collect();
        hits.sort_by(|a, b| a.path.cmp(&b.path));
        Self { hits }
    }

    fn is_null_oid(blob: &str) -> bool {
        !blob.is_empty() && blob.bytes().all(|b| b == b'0')
    }

    fn parse_change_blobs(diff_raw: &str) -> HashMap<String, String> {
        let mut map = HashMap::new();
        for line in diff_raw.lines() {
            let Some(entry) = Self::parse_raw_line(line) else {
                continue;
            };
            map.insert(entry.path.to_string(), entry.new_blob.to_string());
        }
        map
    }

    fn parse_raw_line(line: &str) -> Option<RawEntry<'_>> {
        if !line.starts_with(':') {
            return None;
        }
        let (meta, path) = line.split_once('\t')?;
        let mut parts = meta.split_ascii_whitespace();
        let _old_mode = parts.next()?;
        let _new_mode = parts.next()?;
        let old_blob = parts.next()?;
        let new_blob = parts.next()?;
        Some(RawEntry {
            old_blob,
            new_blob,
            path,
        })
    }

    fn joined(items: &[String], limit: usize) -> String {
        let head = items
            .iter()
            .take(limit)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if items.len() > limit {
            format!("{head} ...")
        } else {
            head
        }
    }
}
