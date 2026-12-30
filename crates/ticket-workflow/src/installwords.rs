use prw_action::wire::{self, Args};
use prw_install::check::Check;
use prw_install::uninstall::{Ask, Uninstall};
use prw_install::Install;
use prw_types::failure::{refused, Reply};
use serde_json::json;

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
        let login_line = if ask.dry {
            None
        } else {
            let app = prw_install::sharedapp::SharedApp::after_uninstall(state_dir);
            if app == prw_answers::uninstall::AppFate::Goes {
                crate::appclient::AppClient::of(state_dir).quit_for_uninstall()?
            } else {
                crate::appclient::AppClient::of(state_dir).quit()?;
                None
            }
        };
        let mut done = uninstall.run().map_err(|why| refused(why.to_string()))?;
        if let Some(line) = login_line {
            let pos = done.lines.len().saturating_sub(1);
            done.lines.insert(pos, line);
        }
        if args.json() {
            return Ok(wire::json(json!({"lines": done.lines, "left": done.left})));
        }
        let mut out = Self::bullets(&done.lines);
        if !done.left.is_empty() {
            out.push_str("Still running:\n");
            for line in &done.left {
                out.push_str("  ");
                out.push_str(line);
                out.push('\n');
            }
        }
        Ok(out)
    }
}
