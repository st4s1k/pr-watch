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

struct BlobPair {
    main_blob: String,
    change_blob: String,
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
        let changed_out = run(&["-c", "core.quotePath=false", "diff", "--name-only", &range]);
        let changed: Vec<&str> = changed_out.lines().filter(|l| !l.is_empty()).collect();
        if changed.is_empty() {
            return Self::default();
        }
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
        let paths: Vec<&str> = changed
            .into_iter()
            .filter(|path| !excluded.contains(*path))
            .collect();
        if paths.is_empty() {
            return Self::default();
        }
        let mut diff_args = vec![
            "-c",
            "core.quotePath=false",
            "diff",
            "--raw",
            "--no-abbrev",
            "--no-renames",
            main_ref,
            sha,
            "--",
        ];
        diff_args.extend(paths.iter().copied());
        let diff_raw = run(&diff_args);
        if diff_raw.is_empty() {
            return Self::default();
        }
        let older = format!("{main_ref}~{RECENT_COMMITS}");
        let window = if run(&["rev-parse", "--verify", "--quiet", &older]).is_empty() {
            main_ref.to_string()
        } else {
            format!("{older}..{main_ref}")
        };
        let mut log_args = vec![
            "-c",
            "core.quotePath=false",
            "log",
            "--raw",
            "--no-abbrev",
            "--no-renames",
            "--format=%H",
            "-n",
            RECENT_COMMITS,
            &window,
            "--",
        ];
        log_args.extend(paths.iter().copied());
        let log_raw = run(&log_args);
        let after_base = Self::commits_after_base(run, main_ref, sha);
        Self::from_history_with_after_base(&diff_raw, &log_raw, &excluded, &after_base)
    }

    fn commits_after_base(
        run: &dyn Fn(&[&str]) -> String,
        main_ref: &str,
        sha: &str,
    ) -> HashSet<String> {
        let base = run(&["merge-base", main_ref, sha]);
        if base.is_empty() {
            return HashSet::new();
        }
        let range = format!("{base}..{main_ref}");
        run(&["rev-list", &range])
            .lines()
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
        Self::from_history_with_after_base(diff_raw, log_raw, excluded, &HashSet::new())
    }

    fn from_history_with_after_base(
        diff_raw: &str,
        log_raw: &str,
        excluded: &HashSet<String>,
        after_base: &HashSet<String>,
    ) -> Self {
        let pending = Self::parse_diff_raw(diff_raw, excluded);
        if pending.is_empty() {
            return Self::default();
        }
        let mut found: HashMap<String, (String, bool)> = HashMap::new();
        let mut current_sha = "";
        for line in log_raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(entry) = Self::parse_raw_line(line) {
                if current_sha.is_empty() || found.contains_key(entry.path) {
                    continue;
                }
                if let Some(pair) = pending.get(entry.path) {
                    if pair.change_blob == entry.old_blob && pair.change_blob != pair.main_blob {
                        let is_delete = Self::is_null_oid(&pair.change_blob);
                        found.insert(entry.path.to_string(), (current_sha.to_string(), is_delete));
                    }
                }
            } else if (7..=40).contains(&trimmed.len())
                && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
            {
                current_sha = trimmed;
            }
        }
        let has_nonzero_undo = found.values().any(|(_, is_delete)| !is_delete);
        let mut hits: Vec<UndoneFile> = found
            .into_iter()
            .filter(|(_, (main_sha, is_delete))| {
                !*is_delete || has_nonzero_undo || after_base.contains(main_sha)
            })
            .map(|(path, (main_sha, _))| UndoneFile { path, main_sha })
            .collect();
        hits.sort_by(|a, b| a.path.cmp(&b.path));
        Self { hits }
    }

    fn is_null_oid(blob: &str) -> bool {
        !blob.is_empty() && blob.bytes().all(|b| b == b'0')
    }

    fn parse_diff_raw(diff_raw: &str, excluded: &HashSet<String>) -> HashMap<String, BlobPair> {
        let mut map = HashMap::new();
        for line in diff_raw.lines() {
            let Some(entry) = Self::parse_raw_line(line) else {
                continue;
            };
            if excluded.contains(entry.path) || entry.old_blob == entry.new_blob {
                continue;
            }
            map.insert(
                entry.path.to_string(),
                BlobPair {
                    main_blob: entry.old_blob.to_string(),
                    change_blob: entry.new_blob.to_string(),
                },
            );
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
