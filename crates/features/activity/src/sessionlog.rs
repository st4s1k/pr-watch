//! Export of a session: its Claude Code log (`projects/<folder>/<id>.jsonl`) as one readable Markdown file, in code (no
//! session, no tokens): the facts, then each turn: PR Watch's first prompt, your messages, Claude's answers, each command
//! with its description, and each tool result folded to its first lines. Saved to
//! `<state folder>/exports/<session>-<time>.md`; an earlier export is never overwritten.
use std::path::{Path, PathBuf};

use prw_core::clock::{self, when};
use prw_core::statedir::StateDir;

use crate::turn::Turn;
use crate::Error;

/// A session to export: its name, the path of its log, the title and the facts (`label: value`) the file opens with.
pub struct SessionLog<'a> {
    pub name: &'a str,
    pub log: &'a Path,
    pub title: &'a str,
    pub facts: &'a [(&'a str, String)],
}

impl SessionLog<'_> {
    /// The whole export: a title, the facts (`label: value`, none for an empty value), then each turn with its time as `now`
    /// would say it.
    fn markdown(&self, log: &str, now: i64) -> String {
        let (title, facts) = (self.title, self.facts);
        let mut lines = vec![format!("# {title}"), String::new()];
        lines.extend(
            facts
                .iter()
                .filter(|(_, value)| !value.is_empty())
                .map(|(label, value)| format!("- **{label}:** {value}")),
        );
        lines.push(String::new());
        for turn in Turn::all(log) {
            let said = clock::parse_ms(&turn.at)
                .map(|ms| format!(" · {}", when(ms.div_euclid(1000), now)))
                .unwrap_or_default();
            lines.extend([
                format!("## {}{said}", turn.who),
                String::new(),
                turn.text,
                String::new(),
            ]);
        }
        lines.join("\n")
    }

    /// `20261105-010000`: the local time as a file name has it.
    fn file_stamp(now: i64) -> String {
        clock::stamp(now + clock::local_offset(now))
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == 'T')
            .collect::<String>()
            .replace('T', "-")
    }

    /// Writes the export of the log at `log` to `exports/<name>-<time>.md` of the state folder; its path.
    pub fn export(&self, state_dir: &StateDir, now: i64) -> Result<PathBuf, Error> {
        let (name, log) = (self.name, self.log);
        let text = std::fs::read(log).map_err(|why| Error::File {
            path: log.to_path_buf(),
            why,
        })?;
        let text = self.markdown(&String::from_utf8_lossy(&text), now);
        let folder = state_dir.join("exports");
        let file = folder.join(format!("{name}-{}.md", Self::file_stamp(now)));
        let part = file.with_extension("md.tmp");
        std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&part, text))
            .and_then(|()| std::fs::rename(&part, &file))
            .map_err(|why| Error::File {
                path: file.to_path_buf(),
                why,
            })?;
        Ok(file)
    }
}
