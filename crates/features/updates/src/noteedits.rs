use prw_core::config::Settings;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use prw_core::git::{Files, Git};
use prw_core::notifier::Notifier;
use prw_core::notify::Notice;
use prw_errors::Report;
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::swapops::remove_dir_logged;
use crate::Error;

pub(crate) struct NoteEdits<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub notifier: &'a dyn Notifier,
    pub dir: &'a Path,
}

impl NoteEdits<'_> {
    fn stamp(now: i64) -> String {
        clock::stamp(now)
            .replace(['-', ':', 'Z'], "")
            .replace('T', "-")
    }

    pub fn is_note(path: &str) -> bool {
        path.starts_with("dev/memory/")
    }

    fn changed(&self) -> Result<BTreeSet<String>, Error> {
        Ok(self
            .git
            .files(self.dir, Files::Tracked)?
            .into_iter()
            .filter(|path| Self::is_note(path))
            .collect())
    }

    pub fn keep(&self, old: &str, new: &str) -> Result<Vec<String>, Error> {
        let (git, dir) = (self.git, self.dir);
        let replaced: BTreeSet<String> = git.changed(dir, old, new)?.into_iter().collect();
        let edited: Vec<String> = self
            .changed()?
            .into_iter()
            .filter(|path| replaced.contains(path))
            .collect();
        if edited.is_empty() {
            return Ok(Vec::new());
        }
        let kept = self
            .state_dir
            .join("skill-edits")
            .join(Self::stamp(clock::now()));
        let mut copied = 0;
        for rel in &edited {
            let source = dir.join(rel);
            if !source.is_file() {
                continue;
            }
            let target = kept.join(rel);
            let done = target
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::copy(&source, &target).map(|_| ()));
            if let Err(why) = done {
                remove_dir_logged(&kept, "note edits backup");
                return Err(Error::Copy(why));
            }
            copied += 1;
        }
        git.restore(dir, &edited)?;
        Ok(vec![self.told(&edited, copied, &kept)])
    }

    fn told(&self, edited: &[String], copied: usize, kept: &Path) -> String {
        let state_dir = self.state_dir;
        let place = if copied > 0 {
            format!("kept in {}", kept.display())
        } else {
            "nothing to keep: you had deleted the files".to_string()
        };
        let said = format!("The update replaced your edits to the notes in dev/memory; {place}");
        let mut report = Report::new("updates", "warning", &said);
        report.detail = Some(edited.join("\n"));
        report.fix_hint = Some("Copy back what you still need.".into());
        report.send(state_dir);
        if Settings::of(state_dir).tells_at(clock::now()) {
            let notice = Notice {
                message: format!("{said}."),
                ..Default::default()
            };
            self.notifier.send("PR Watch", &notice);
        }
        format!("your edits to the notes in dev/memory {place}")
    }
}

#[cfg(test)]
#[path = "tests/noteedits.rs"]
mod tests;
