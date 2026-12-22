use prw_action::wire::{self, Args};
use prw_install::check::Check;
use prw_install::uninstall::{Ask, Uninstall};
use prw_install::Install;
use prw_switch::{OldFiles, Switch};
use prw_types::failure::{refused, Reply};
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
        let adapters = self.app.adapters();
        if let Some(tool) = args.flag("--fix") {
            return Install::fix(adapters.programs(), tool)
                .map(|line| format!("{line}\n"))
                .map_err(|why| refused(why.to_string()));
        }
        if args.has("--check") {
            let (lines, missing) =
                Check::new(state_dir, adapters.programs(), adapters.host()).report();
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
        let lines = ask
            .run(
                state_dir,
                adapters.programs(),
                adapters.git(),
                adapters.host_or(),
            )
            .map_err(|why| refused(why.to_string()))?;
        Ok(Self::finished(lines, ask.dry))
    }

    pub fn switch(&self) -> Reply {
        let dry = self.args.has("--dry-run");
        let adapters = self.app.adapters();
        let lines = Switch::new(
            self.app.state_dir(),
            self.app.registry(),
            adapters.programs(),
            adapters.git(),
        )
        .run(dry)
        .map_err(|why| refused(why.to_string()))?;
        Ok(Self::finished(lines, dry))
    }

    pub fn old_files(&self) -> Reply {
        let dry = self.args.has("--dry-run");
        let adapters = self.app.adapters();
        let lines = OldFiles::new(self.app.state_dir(), adapters.programs(), adapters.git())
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
        let adapters = self.app.adapters();
        let uninstall = Uninstall::new(state_dir, adapters.sessions(), adapters.tokens(), &ask);
        uninstall.refuse().map_err(|why| refused(why.to_string()))?;
        if !ask.dry {
            crate::appclient::AppClient::of(state_dir).quit()?;
        }
        let done = uninstall.run().map_err(|why| refused(why.to_string()))?;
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
