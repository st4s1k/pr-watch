use prw_core::config::Settings;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use prw_core::log;
use prw_pr::engine::Ctx;
use prw_pr::picture::{Mark, Resolved};
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::json;

const FILE: &str = "wrong-findings.log";
const NOTE_LINE: &str = "withdrawn by the author";
const SEED_DEPTH: usize = 5;

pub struct Wrongs<'a, 'b>(pub &'a mut Ctx<'b>);

impl Wrongs<'_, '_> {
    pub fn resolved_unchanged<'a>(
        before: &Mark,
        head: &str,
        resolved: &'a [Resolved],
    ) -> Vec<&'a Resolved> {
        if before.head.is_none()
            || before.head.as_ref().map(prw_types::CommitSha::as_str) != Some(head)
        {
            return Vec::new();
        }
        resolved
            .iter()
            .filter(|one| !before.resolved.contains(&one.id))
            .collect()
    }

    pub fn ended(&mut self, key: &str, id: &str, how: &str) {
        if !matches!(how, "not relevant" | "not a problem" | "left as is") {
            return;
        }
        let ctx = &mut *self.0;
        let found = crate::findings::Found::detail(ctx, key, id).unwrap_or_default();
        let head = ctx
            .picture(key)
            .map(|picture| picture.head_str().to_string())
            .unwrap_or_default();
        let text = format!("{} {}", found.title, found.problem);
        Wrong {
            pr: key,
            head: &head,
            finding: text.trim(),
            how,
        }
        .add(ctx.conn, ctx.now);
    }

    fn append(file: &Path, lines: &[String]) {
        let wrote = OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
            .and_then(|mut out| lines.iter().try_for_each(|line| writeln!(out, "{line}")));
        if let Err(why) = wrote {
            log::action(&format!("{}: not written: {why}", file.display()));
        }
    }

    fn seed(file: &Path) {
        let state = StateDir::from(file.parent().unwrap_or(Path::new("")));
        let tickets = Settings::of(&state).setting("tickets_dir");
        let tickets = prw_settings::file::ConfigFile::expand(tickets.as_str().unwrap_or(""));
        let mut lines = Vec::new();
        for notes in Self::work_files(&tickets, SEED_DEPTH) {
            for note in fs::read_to_string(&notes).unwrap_or_default().lines() {
                if note.contains(NOTE_LINE) {
                    let finding =
                        prw_core::redact::Redact(note.trim().trim_start_matches("- ")).text();
                    let line = json!({"at": "", "pr": Self::pr_named(note), "head": "", "finding": finding, "how": "seed"});
                    lines.push(line.to_string());
                }
            }
        }
        Self::append(file, &lines);
    }

    fn pr_named(note: &str) -> String {
        note.split("PR ")
            .skip(1)
            .map(|rest| {
                rest.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
            })
            .find(|number| !number.is_empty())
            .unwrap_or_default()
    }

    fn work_files(dir: &Path, depth: usize) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let Ok(entries) = fs::read_dir(dir) else {
            return found;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && depth > 0 {
                found.extend(Self::work_files(&path, depth - 1));
            } else if path.file_name().is_some_and(|name| name == "WORK.md") {
                found.push(path);
            }
        }
        found.sort();
        found
    }
}

pub struct Wrong<'a> {
    pub pr: &'a str,
    pub head: &'a str,
    pub finding: &'a str,
    pub how: &'a str,
}

impl Wrong<'_> {
    pub fn add(&self, conn: &Db, now: i64) {
        let Some(file) = conn
            .path()
            .and_then(|db| Path::new(db).parent())
            .map(|dir| dir.join(FILE))
        else {
            return;
        };
        if !file.exists() {
            Wrongs::seed(&file);
        }
        let finding = prw_core::redact::Redact(self.finding).text();
        let line = json!({"at": clock::stamp(now), "pr": self.pr, "head": self.head, "finding": finding, "how": self.how});
        Wrongs::append(&file, &[line.to_string()]);
    }
}

#[cfg(test)]
#[path = "tests/wrongs.rs"]
mod tests;
