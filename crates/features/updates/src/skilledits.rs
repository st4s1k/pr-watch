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

use crate::time;
use crate::Error;

pub(crate) struct SkillEdits<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub notifier: &'a dyn Notifier,
    pub dir: &'a Path,
}

impl SkillEdits<'_> {
    fn stamp(now: i64) -> String {
        clock::stamp(now)
            .replace(['-', ':', 'Z'], "")
            .replace('T', "-")
    }

    pub fn is_session_file(path: &str) -> bool {
        path.starts_with("skills/") || path.starts_with("dev/memory/")
    }

    fn changed(&self) -> Result<BTreeSet<String>, Error> {
        Ok(self
            .git
            .files(self.dir, Files::Tracked)?
            .into_iter()
            .filter(|path| Self::is_session_file(path))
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
        git.restore(dir, &edited)?;
        Ok(vec![self.told(&edited, copied, &kept)])
    }

    fn told(&self, edited: &[String], copied: usize, kept: &Path) -> String {
        let state_dir = self.state_dir;
        let names: BTreeSet<&str> = edited
            .iter()
            .filter_map(|rel| rel.strip_prefix("skills/")?.split('/').next())
            .collect();
        let which = if names.is_empty() {
            "notes in dev/memory".to_string()
        } else {
            format!(
                "skill{} {}",
                if names.len() > 1 { "s" } else { "" },
                names.iter().copied().collect::<Vec<_>>().join(", ")
            )
        };
        let place = if copied > 0 {
            format!("kept in {}", kept.display())
        } else {
            "nothing to keep: you had deleted the files".to_string()
        };
        let said = format!("The update replaced your edits to the {which}; {place}");
        let mut report = Report::new("updates", "warning", &said);
        report.detail = Some(edited.join("\n"));
        report.fix_hint = Some(
            "Copy back what you still need. These were edits to the checkout's own files; the skills sessions use are the \
             copies in the state folder (skills/), and edits there stay across updates."
                .into(),
        );
        report.send(state_dir);
        let settings = Settings::of(state_dir);
        if settings.notifications_on() && !time::after_hours(settings.working_hours(), clock::now())
        {
            let title = settings.setting("title");
            let title = title
                .as_str()
                .filter(|t| !t.is_empty())
                .unwrap_or("PR Watch");
            let notice = Notice {
                message: format!("{said}."),
                ..Default::default()
            };
            self.notifier.send(title, &notice);
        }
        format!("your edits to the {which} {place}")
    }
}

#[cfg(test)]
#[path = "tests/skilledits.rs"]
mod tests;
