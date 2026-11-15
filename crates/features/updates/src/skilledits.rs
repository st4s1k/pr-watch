//! A git checkout's own skill files you edited, which an update is about to replace. Only a fast-forward is ever done,
//! so a local change to a file the release changes would stop it; for skill files that is the exception: a copy goes to
//! `<state folder>/skill-edits/<time>/<skill>/...`, the file is put back as committed, the update goes on, and the Errors
//! panel and a notification say so. (The skills Claude uses are the copies in the state folder: edits there stay across
//! updates.)
use prw_core::config::Settings;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use prw_core::git::Git;
use prw_core::statedir::StateDir;
use prw_core::{clock, notify};
use prw_errors::Report;

use crate::time;
use crate::Error;

/// A git checkout's skill files, looked at for edits an update is about to replace.
pub(crate) struct SkillEdits<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a Git,
    pub dir: &'a Path,
}

impl SkillEdits<'_> {
    /// The kept folder of an update at `now`: `20261106-082512`.
    fn stamp(now: i64) -> String {
        clock::stamp(now)
            .replace(['-', ':', 'Z'], "")
            .replace('T', "-")
    }

    /// The tracked skill files with local changes (a rename: both names).
    fn changed(&self) -> Result<BTreeSet<String>, Error> {
        let listing = self
            .git
            .read(
                self.dir,
                &[
                    "status",
                    "--porcelain",
                    "--untracked-files=no",
                    "--",
                    "skills",
                ],
                &[],
            )?
            .1;
        Ok(listing
            .lines()
            .filter_map(|line| line.get(3..))
            .flat_map(|paths| paths.split(" -> ").map(String::from))
            .collect())
    }

    /// Keeps the edited skill files the update from `old` to `new` replaces, and puts them back as committed so the
    /// fast-forward can go on. The steps to tell: one line, or none when nothing was edited. An Err says why a copy
    /// failed; then nothing was put back.
    pub fn keep(&self, old: &str, new: &str) -> Result<Vec<String>, Error> {
        let (git, dir) = (self.git, self.dir);
        let replaced = git.run(dir, &["diff", "--name-only", old, new, "--", "skills"])?;
        let replaced: BTreeSet<&str> = replaced.lines().collect();
        let edited: Vec<String> = self
            .changed()?
            .into_iter()
            .filter(|path| replaced.contains(path.as_str()))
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
            // an edit that deleted the file has nothing to keep
            if !source.is_file() {
                continue;
            }
            let target = kept.join(rel.strip_prefix("skills/").unwrap_or(rel));
            let done = target
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::copy(&source, &target).map(|_| ()));
            if let Err(why) = done {
                let _ = fs::remove_dir_all(&kept);
                return Err(Error::Copy(why));
            }
            copied += 1;
        }
        let mut args = vec!["checkout", "HEAD", "--"];
        args.extend(edited.iter().map(String::as_str));
        git.run(dir, &args)?;
        Ok(vec![self.told(&edited, copied, &kept)])
    }

    /// The Errors panel and a notification hear of the replaced edits; the step line.
    fn told(&self, edited: &[String], copied: usize, kept: &Path) -> String {
        let state_dir = self.state_dir;
        let names: BTreeSet<&str> = edited
            .iter()
            .filter_map(|rel| rel.split('/').nth(1))
            .collect();
        let which = format!(
            "skill{} {}",
            if names.len() > 1 { "s" } else { "" },
            names.iter().copied().collect::<Vec<_>>().join(", ")
        );
        let place = if copied > 0 {
            format!("kept in {}", kept.display())
        } else {
            "nothing to keep: you had deleted the files".to_string()
        };
        let said = format!("The update replaced your edits to the {which}; {place}");
        let mut report = Report::new("updates", "warning", &said);
        report.detail = Some(edited.join("\n"));
        report.fix_hint = Some(
            "Copy back what you still need. These were edits to the checkout's own files; the skills Claude uses are the \
             copies in the state folder (skills/), and edits there stay across updates."
                .into(),
        );
        prw_errors::report(state_dir, &report);
        let settings = Settings::of(state_dir);
        if settings.notifications_on() && !time::after_hours(settings.working_hours(), clock::now())
        {
            let title = settings.setting("title");
            let title = title
                .as_str()
                .filter(|t| !t.is_empty())
                .unwrap_or("PR Watch");
            notify::send(title, &format!("{said}."), "");
        }
        format!("your edits to the {which} {place}")
    }
}
