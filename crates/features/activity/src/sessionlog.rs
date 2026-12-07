use std::path::{Path, PathBuf};

use prw_core::cli::Cli;
use prw_types::clock::{self, when};
use prw_types::statedir::StateDir;

use crate::turn::Turn;
use crate::Error;

pub struct SessionLog<'a> {
    pub name: &'a str,
    pub cli: Cli,
    pub log: &'a Path,
    pub title: &'a str,
    pub facts: &'a [(&'a str, String)],
}

impl SessionLog<'_> {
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
        for turn in Turn::all_for(self.cli, log) {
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

    fn file_stamp(now: i64) -> String {
        clock::stamp(now + clock::local_offset(now))
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == 'T')
            .collect::<String>()
            .replace('T', "-")
    }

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
                path: file.clone(),
                why,
            })?;
        Ok(file)
    }
}
