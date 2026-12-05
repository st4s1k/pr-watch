use prw_core::account::Account;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_core::wire::{self, refused, Args, Reply};
use prw_install::check::Check;
use prw_install::uninstall::{Ask, Uninstall};
use prw_install::Install;
use prw_switch::{OldFiles, Switch};
use serde_json::json;
use std::fmt::Write as _;

use crate::app::App;

pub struct InstallWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl InstallWords<'_> {
    fn bullets(lines: &[String]) -> String {
        lines
            .iter()
            .map(|line| {
                if line.starts_with(' ') {
                    format!("{line}\n")
                } else {
                    format!("• {line}\n")
                }
            })
            .collect()
    }

    fn finished(mut lines: Vec<String>, dry: bool) -> String {
        lines.push(
            if dry {
                "Dry run: nothing was changed."
            } else {
                "Done."
            }
            .into(),
        );
        Self::bullets(&lines)
    }

    pub fn install(&self) -> Reply {
        let (state_dir, args) = (self.app.state_dir(), self.args);
        if let Some(tool) = args.flag("--fix") {
            return Install::fix(tool)
                .map(|line| format!("{line}\n"))
                .map_err(|why| refused(why.to_string()));
        }
        if args.has("--check") {
            let github = Github::find().ok();
            let account = github.as_ref().map(|github| github as &dyn Account);
            let (lines, missing) = Check::new(state_dir, &HostPrograms, account).report();
            if missing {
                print!("{lines}");
                return Err(refused(
                    "something PR Watch needs is missing: see the list above",
                ));
            }
            return Ok(lines);
        }
        let repos = args.all("--repo");
        let ask = Install {
            dry: args.has("--dry-run"),
            skills: prw_install::SkillChoice {
                review: args.has("--skills"),
                force: args.has("--force"),
                ticket_workflow: args.has("--ticket-workflow"),
            },
            session_list: args.has("--session-list"),
            host: args.flag("--host").unwrap_or(""),
            repos: &repos,
        };
        let lines = ask.run(state_dir).map_err(|why| refused(why.to_string()))?;
        Ok(Self::finished(lines, ask.dry))
    }

    pub(crate) fn git() -> Option<GitCli> {
        GitCli::find().ok()
    }

    pub fn switch(&self) -> Reply {
        let dry = self.args.has("--dry-run");
        let git = Self::git();
        let lines = Switch::new(
            self.app.state_dir(),
            self.app.registry(),
            &HostPrograms,
            git.as_ref().map(|git| git as &dyn Git),
        )
        .run(dry)
        .map_err(|why| refused(why.to_string()))?;
        Ok(Self::finished(lines, dry))
    }

    pub fn old_files(&self) -> Reply {
        let dry = self.args.has("--dry-run");
        let git = Self::git();
        let lines = OldFiles::new(
            self.app.state_dir(),
            &HostPrograms,
            git.as_ref().map(|git| git as &dyn Git),
        )
        .run(dry)
        .map_err(|why| refused(why.to_string()))?;
        Ok(Self::finished(lines, dry))
    }

    pub fn uninstall(&self) -> Reply {
        let (state_dir, args) = (self.app.state_dir(), self.args);
        let ask = Ask {
            keep: args.has("--keep"),
            dry: args.has("--dry-run"),
            leave_app: args.has("--leave-app"),
        };
        if !ask.dry {
            prw_serve::Serve::of(state_dir).quit()?;
        }
        let done = Uninstall::new(state_dir, &SessionHost::new(state_dir), &ask)
            .run()
            .map_err(|why| refused(why.to_string()))?;
        if args.json() {
            return Ok(wire::json(json!({"lines": done.lines, "left": done.left})));
        }
        let mut out = Self::bullets(&done.lines);
        if !done.left.is_empty() {
            out.push_str("Still running:\n");
            done.left.iter().for_each(|line| {
                let _ = writeln!(out, "  {line}");
            });
        }
        Ok(out)
    }
}
