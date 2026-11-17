//! The words of the install: `install`, `uninstall`, `setup` and `ui-kit`. What each does is in prw-install; this file turns
//! words into calls and answers into text or JSON.
use std::path::Path;

use prw_core::open;
use prw_core::wire::{self, refused, usage, Args, Reply};
use prw_install::check::Check;
use prw_install::uninstall::{Ask, Uninstall};
use prw_install::Install;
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

    /// The lines of a run that changes things, with the line that says whether it did.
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

    /// `prw install [--check] [--dry-run] [--skills [--force]] [--ticket-workflow] [--ticket-board | --no-ticket-board]
    /// [--session-list] [--fix <tool>] [--host <host>] [--repo <owner/name>]...`
    pub fn install(&self) -> Reply {
        let (state_dir, args) = (self.app.state_dir(), self.args);
        if let Some(tool) = args.flag("--fix") {
            return Install::fix(tool)
                .map(|line| format!("{line}\n"))
                .map_err(|why| refused(why.to_string()));
        }
        if args.has("--check") {
            let (lines, missing) = Check::new(state_dir).report();
            if missing {
                print!("{lines}");
                return Err(refused(
                    "something PR Watch needs is missing: see the list above",
                ));
            }
            return Ok(lines);
        }
        if args.has("--ticket-board") && args.has("--no-ticket-board") {
            return Err(usage("--ticket-board and --no-ticket-board together"));
        }
        let repos = args.all("--repo");
        let ask = Install {
            dry: args.has("--dry-run"),
            skills: args.has("--skills"),
            force: args.has("--force"),
            ticket_workflow: args.has("--ticket-workflow"),
            ticket_board: args.has("--ticket-board"),
            no_ticket_board: args.has("--no-ticket-board"),
            session_list: args.has("--session-list"),
            host: args.flag("--host").unwrap_or(""),
            repos: &repos,
        };
        let lines = ask.run(state_dir).map_err(|why| refused(why.to_string()))?;
        Ok(Self::finished(lines, ask.dry))
    }

    /// `prw install --switch [--dry-run]`: prw takes over from the old app, once (what it does is in prw-switch).
    pub fn switch(&self) -> Reply {
        let dry = self.args.has("--dry-run");
        let lines = prw_switch::Switch::new(self.app.state_dir(), self.app.registry())
            .run(dry)
            .map_err(|why| refused(why.to_string()))?;
        Ok(Self::finished(lines, dry))
    }

    /// `prw install --old-files [--dry-run]`: the first update after the switch does this by itself; this does it now.
    pub fn old_files(&self) -> Reply {
        let dry = self.args.has("--dry-run");
        let lines = prw_switch::OldFiles::new(self.app.state_dir())
            .run(dry)
            .map_err(|why| refused(why.to_string()))?;
        Ok(Self::finished(lines, dry))
    }

    /// `prw uninstall [--keep] [--dry-run] [--leave-app]`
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
        let done = Uninstall::new(state_dir, &ask)
            .run()
            .map_err(|why| refused(why.to_string()))?;
        if args.json() {
            return Ok(wire::json(json!({"lines": done.lines, "left": done.left})));
        }
        let mut out = Self::bullets(&done.lines);
        if !done.left.is_empty() {
            out.push_str("Still running:\n");
            done.left
                .iter()
                .for_each(|line| out.push_str(&format!("  {line}\n")));
        }
        Ok(out)
    }

    /// `prw setup`: the setup page in your browser.
    pub fn setup(&self) -> Reply {
        let url = prw_serve::Serve::of(self.app.state_dir()).url("/setup")?;
        open::path(Path::new(&url)).map_err(usage)?;
        Ok("the setup page is open in your browser\n".into())
    }

    /// `prw ui-kit [--json]`: the UI kit in a window of the PR Watch app. `--json`: its address, and nothing opens.
    pub fn ui_kit(&self) -> Reply {
        let serve = prw_serve::Serve::of(self.app.state_dir());
        let url = serve.url("/ui-kit")?;
        if self.args.json() {
            return Ok(wire::json(json!({"url": url})));
        }
        serve.ui_kit()?;
        Ok("the UI kit is open in PR Watch\n".into())
    }
}
