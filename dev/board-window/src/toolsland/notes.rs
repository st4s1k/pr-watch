use super::noteedit::NoteEdit;
use crate::queue::Queue;
use crate::quotes::Quotes;

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

const BASE: &str = ".notes-base";

pub struct Notes<'a> {
    pub q: &'a Queue,
    pub dirs: &'a [String],
    pub main: &'a str,
    pub tree: &'a Path,
}

impl Notes<'_> {
    pub const COMMIT: &'static str = "Memory and notes, from the clone";

    pub fn strip_meta(text: &str) -> String {
        let after_open = if let Some(rest) = text.strip_prefix("---\r\n") {
            rest
        } else if let Some(rest) = text.strip_prefix("---\n") {
            rest
        } else {
            return text.to_string();
        };
        let open_len = text.len() - after_open.len();
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..open_len]);
        let mut offset = 0usize;
        for line in after_open.split_inclusive('\n') {
            offset += line.len();
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if trimmed == "---" {
                out.push_str(line);
                out.push_str(&after_open[offset..]);
                return out;
            }
            if !trimmed.starts_with("originSessionId:") && !trimmed.starts_with("modified:") {
                out.push_str(line);
            }
        }
        text.to_string()
    }

    pub fn strip_staged_meta(root: &Path) {
        let Ok(staged) = Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "diff",
                "--cached",
                "--name-only",
                "--diff-filter=ACMR",
                "-z",
                "--",
                "dev/memory/",
            ])
            .output()
        else {
            return;
        };
        if !staged.status.success() {
            return;
        }
        for rel in staged.stdout.split(|&b| b == 0) {
            let Ok(path) = std::str::from_utf8(rel) else {
                continue;
            };
            if path.is_empty() || !Quotes::is_markdown(path) {
                continue;
            }
            let Ok(blob) = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["show", &format!(":{path}")])
                .output()
            else {
                continue;
            };
            if !blob.status.success() {
                continue;
            }
            let Ok(old_text) = String::from_utf8(blob.stdout) else {
                continue;
            };
            let stripped = Self::strip_meta(&old_text);
            if stripped == old_text {
                continue;
            }
            let Ok(mut hash) = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["hash-object", "-w", "--stdin"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
            else {
                continue;
            };
            if let Some(mut stdin) = hash.stdin.take() {
                let _ = stdin.write_all(stripped.as_bytes());
            }
            let Ok(hashed) = hash.wait_with_output() else {
                continue;
            };
            if !hashed.status.success() {
                continue;
            }
            let sha = String::from_utf8_lossy(&hashed.stdout).trim().to_string();
            let _ = Command::new("git")
                .arg("-C")
                .arg(root)
                .args([
                    "update-index",
                    "--cacheinfo",
                    &format!("100644,{sha},{path}"),
                ])
                .status();
            let disk = root.join(path);
            if fs::read_to_string(&disk).is_ok_and(|t| t == old_text) {
                let _ = fs::write(&disk, &stripped);
            }
        }
    }

    fn edited(&self) -> Vec<NoteEdit> {
        let (q, dirs) = (self.q, self.dirs);
        let args: Vec<&str> = ["status", "--porcelain", "-uall", "--"]
            .into_iter()
            .chain(dirs.iter().map(String::as_str))
            .collect();
        let lines = q.branch.run(&q.branch.repo, &args, "").stdout;
        lines.lines().filter_map(NoteEdit::of_status).collect()
    }

    pub fn has_edits(&self) -> bool {
        !self.edited().is_empty()
    }

    fn merged_in(&self, e: &NoteEdit) -> bool {
        let (q, tree) = (self.q, self.tree);
        let (mine, theirs, base) = (
            q.branch.repo.join(&e.path),
            tree.join(&e.path),
            tree.join(BASE),
        );
        if !mine.exists() || !theirs.exists() {
            return false;
        }
        let was = if e.fresh {
            String::new()
        } else {
            q.branch
                .run(&q.branch.repo, &["show", &format!("HEAD:{}", e.path)], "")
                .stdout
        };
        let _ = fs::write(&base, was);
        let union: &[&str] = if e.path.ends_with("memory/checks.md") {
            &["--union"]
        } else {
            &[]
        };
        let files = [&theirs, &base, &mine].map(|file| file.display().to_string());
        let merged = q
            .branch
            .run(
                tree,
                &[
                    &["merge-file"],
                    union,
                    &files.each_ref().map(String::as_str)[..],
                ]
                .concat(),
                "",
            )
            .ok();
        let _ = fs::remove_file(&base);
        merged
    }

    fn committed(&self, files: &[NoteEdit]) -> String {
        let (q, dirs, main, tree) = (self.q, self.dirs, self.main, self.tree);
        for e in files {
            let moved = if e.fresh {
                q.branch
                    .run(
                        &q.branch.repo,
                        &["cat-file", "-e", &format!("{main}:{}", e.path)],
                        "",
                    )
                    .ok()
            } else {
                !q.branch
                    .run(
                        &q.branch.repo,
                        &["diff", "--quiet", "HEAD", main, "--", &e.path],
                        "",
                    )
                    .ok()
            };
            let (mine, theirs) = (q.branch.repo.join(&e.path), tree.join(&e.path));
            if moved {
                if !self.merged_in(e) {
                    return format!("your edits to {} in the clone clash with main", e.path);
                }
            } else if mine.exists() {
                let _ = theirs.parent().map(fs::create_dir_all);
                let _ = fs::copy(&mine, &theirs);
            } else {
                let _ = fs::remove_file(&theirs);
            }
            if Quotes::is_markdown(&e.path) && theirs.is_file() {
                if let Ok(text) = fs::read_to_string(&theirs) {
                    let stripped = Self::strip_meta(&text);
                    if stripped != text {
                        let _ = fs::write(&theirs, stripped);
                    }
                }
            }
        }
        let add: Vec<&str> = ["add", "-A", "--"]
            .into_iter()
            .chain(dirs.iter().map(String::as_str))
            .collect();
        if !q.branch.run(tree, &add, "").ok()
            || !q
                .branch
                .run(tree, &["commit", "-q", "-m", Self::COMMIT], "")
                .ok()
        {
            return "the clone's notes could not be committed".to_string();
        }
        if !q
            .branch
            .quiet(tree, &["push", "-q", "origin", "HEAD:main"], true)
        {
            return "the clone's notes could not be pushed to main".to_string();
        }
        String::new()
    }

    pub fn to_main(&self) -> String {
        let (q, main, tree) = (self.q, self.main, self.tree);
        let files = self.edited();
        if files.is_empty() {
            return String::new();
        }
        let place = tree.display().to_string();
        if tree.is_dir() {
            q.branch.run(
                &q.branch.repo,
                &["worktree", "remove", "--force", &place],
                "",
            );
        }
        let _ = tree.parent().map(fs::create_dir_all);
        if !q
            .branch
            .run(
                &q.branch.repo,
                &["worktree", "add", "-q", "--detach", &place, main],
                "",
            )
            .ok()
        {
            return "no worktree for the clone's notes".to_string();
        }
        let why = self.committed(&files);
        q.branch.run(
            &q.branch.repo,
            &["worktree", "remove", "--force", &place],
            "",
        );
        if !why.is_empty() {
            return why;
        }
        for e in &files {
            if e.fresh {
                let _ = fs::remove_file(q.branch.repo.join(&e.path));
            } else {
                q.branch.run(
                    &q.branch.repo,
                    &["checkout", "-q", "HEAD", "--", &e.path],
                    "",
                );
            }
        }
        String::new()
    }
}
