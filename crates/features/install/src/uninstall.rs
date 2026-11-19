//! `prw uninstall`: nothing of PR Watch keeps working. The review sessions end, the skill links, the waiting-PRs hook
//! and the permission rule go out of Claude's files, and without `--keep` your settings, the state folder and the logs
//! go too. It ends by saying what still runs. The caller stops `prw serve` (the CLI before, the route after it
//! answered): this module only looks at what is left.
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use std::fs;

use crate::hook::Hook;
use crate::rules::Rules;
use crate::skills::{Skills, Which};
use crate::Error;

pub struct Ask {
    /// Keep config.json, the state folder and the logs.
    pub keep: bool,
    pub dry: bool,
    /// The app runs this uninstall and quits by itself.
    pub leave_app: bool,
}

pub struct Outcome {
    pub lines: Vec<String>,
    /// What still runs, each with why.
    pub left: Vec<String>,
}

/// One uninstall of a state folder.
pub struct Uninstall<'a> {
    pub state_dir: &'a StateDir,
    pub ask: &'a Ask,
}

impl<'a> Uninstall<'a> {
    pub fn new(state_dir: &'a StateDir, ask: &'a Ask) -> Uninstall<'a> {
        Uninstall { state_dir, ask }
    }

    fn live(&self) -> Vec<String> {
        Client::new(self.state_dir)
            .list()
            .iter()
            .filter_map(|session| session["id"].as_str().map(String::from))
            .collect()
    }

    pub fn run(&self) -> Result<Outcome, Error> {
        let (state_dir, ask) = (self.state_dir, self.ask);
        let mut lines = Vec::new();
        let sessions = self.live();
        for id in &sessions {
            if ask.dry {
                lines.push(format!("would end the session {id}"));
            } else if let Err(why) = Client::new(state_dir).end(id) {
                lines.push(format!("the session {id} did not end: {why}"));
            } else {
                lines.push(format!("ended the session {id}"));
            }
        }
        lines.extend(Skills::new(state_dir).remove_links(ask.dry, Which::All));
        lines.push(match Hook::new(state_dir).change(true, ask.dry) {
            Ok(done) => format!("waiting-PRs hook: {}", done.status),
            Err(why) => format!("the waiting-PRs hook was not removed: {why}"),
        });
        lines.push(match Rules::new(state_dir).remove(ask.dry) {
            Ok(0) => "permission rule: absent".into(),
            Ok(taken) => format!(
                "permission rule: {} removed",
                if ask.dry {
                    format!("would be ({taken})")
                } else {
                    taken.to_string()
                }
            ),
            Err(why) => format!("the permission rule was not removed: {why}"),
        });
        let left: Vec<String> = if ask.dry {
            Vec::new()
        } else {
            self.live()
                .into_iter()
                .map(|id| format!("session {id}: it did not end"))
                .collect()
        };
        if !ask.keep {
            lines.push(self.purge()?);
        }
        lines.push(self.closing());
        Ok(Outcome { lines, left })
    }

    /// config.json with its copy, the state folder and the logs.
    fn purge(&self) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let home = prw_core::computer::Computer::user_dir();
        if state_dir.as_os_str().is_empty()
            || state_dir.parent().is_none()
            || home.as_deref() == Some(state_dir)
        {
            return Err(Error::NotPurging(state_dir.to_path_buf()));
        }
        if self.ask.dry {
            return Ok(format!(
                "would remove {} and everything in it",
                state_dir.display()
            ));
        }
        for file in [
            state_dir.config(),
            state_dir.config().with_extension("json.bak"),
        ] {
            let _ = fs::remove_file(file);
        }
        fs::remove_dir_all(state_dir)
            .map(|()| {
                format!(
                    "removed {}: your settings, the state and the logs",
                    state_dir.display()
                )
            })
            .map_err(|why| Error::NotRemoved {
                path: state_dir.to_path_buf(),
                why,
            })
    }

    fn closing(&self) -> String {
        let ask = self.ask;
        if ask.dry {
            return "Dry run: nothing was removed.".into();
        }
        let what = if ask.keep {
            "the skill links, the waiting-PRs hook and the permission rule"
        } else {
            "the skill links, the waiting-PRs hook, the permission rule, your settings, the state folder and the logs"
        };
        let app = if ask.leave_app {
            " The app moves itself to the Trash and quits."
        } else {
            " To remove the app itself, drag it from Applications to the Trash."
        };
        format!("Removed {what}.{app}")
    }
}
