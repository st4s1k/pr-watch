use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use std::fs;

use prw_core::programs::Programs;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::config::Config;
use crate::hook::Hook;
use crate::skills::{Ask, Skills, OPTIONAL};
use crate::Error;

#[derive(Default)]
pub struct SkillChoice {
    pub review: bool,
    pub force: bool,
    pub ticket_workflow: bool,
}

#[derive(Default)]
pub struct Install<'a> {
    pub dry: bool,
    pub skills: SkillChoice,
    pub session_list: bool,
    pub host: &'a str,
    pub repos: &'a [&'a str],
}

impl Install<'_> {
    pub fn fix(programs: &dyn Programs, tool: &str) -> Result<String, Error> {
        Ok(programs.install(tool)?)
    }

    fn need(found: Option<std::path::PathBuf>, what: &str, fix: &str) -> Result<(), Error> {
        found.map(|_| ()).ok_or_else(|| Error::Missing {
            what: what.into(),
            fix: fix.into(),
        })
    }

    pub fn run(
        &self,
        state_dir: &StateDir,
        programs: &dyn Programs,
        git: Option<&dyn Git>,
        account: Result<&dyn GitHost, &str>,
    ) -> Result<Vec<String>, Error> {
        Install::need(
            programs.find("gh"),
            "GitHub CLI",
            &programs.fix("gh").text(),
        )?;
        let mut lines = Vec::new();
        if !self.dry {
            fs::create_dir_all(state_dir).map_err(|why| Error::NotMade {
                path: state_dir.to_path_buf(),
                why,
            })?;
        }
        if state_dir.config().is_file() {
            lines.push(format!("config: {}", state_dir.config().display()));
        } else if self.dry {
            lines.push(
                "no config yet: a real run reads your GitHub login and writes config.json".into(),
            );
        } else {
            let host = if self.host.is_empty() {
                "github.com"
            } else {
                self.host
            };
            lines.push(Config::new(state_dir).first(host, self.repos, git, account)?);
        }
        if self.session_list && !self.dry {
            Settings::put(state_dir, &["session_list"], json!(true))?;
        }
        let extras: Vec<&str> = if self.skills.ticket_workflow {
            OPTIONAL.to_vec()
        } else {
            Vec::new()
        };
        if self.skills.review || !extras.is_empty() {
            let wanted = Ask {
                force: self.skills.force,
                dry: self.dry,
                review: self.skills.review,
                extras: &extras,
            };
            lines.extend(Skills::new(state_dir).install(&wanted)?);
        }
        let on =
            self.session_list || Settings::of(state_dir).setting("session_list") == json!(true);
        match Hook::new(state_dir).change(!on, self.dry) {
            Ok(done) => {
                lines.push(format!("waiting-PRs hook: {}", done.status));
                if let Some(backup) = done.backup {
                    lines.push(format!("  the settings before: {}", backup.display()));
                }
            }
            Err(why) => lines.push(format!("the waiting-PRs hook was not changed: {why}")),
        }
        Ok(lines)
    }
}
