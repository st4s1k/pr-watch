use std::collections::HashMap;

use prw_core::branches::Branches;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::here::Here;
use prw_core::notify::HostNotifier;
use prw_core::programs::HostPrograms;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

use crate::apply::Apply;
use crate::auto::Auto;
use crate::look::{self, Cfg, Look};
use crate::rebuild::Rebuild;
use crate::whatsnew::WhatsNew;
use crate::{Error, How};

struct Found {
    here: Here,
    git: Option<GitCli>,
    github: Option<Github>,
}

impl Found {
    fn git_cli() -> Option<GitCli> {
        GitCli::find().ok()
    }

    fn as_git(git: Option<&GitCli>) -> Option<&dyn Git> {
        git.map(|git| git as &dyn Git)
    }

    fn tools() -> Result<Found, Error> {
        Ok(Found {
            here: Here::find()?,
            git: Found::git_cli(),
            github: Github::find().ok(),
        })
    }

    fn git(&self) -> Option<&dyn Git> {
        Found::as_git(self.git.as_ref())
    }

    fn branches(&self) -> Option<&dyn Branches> {
        self.github.as_ref().map(|github| github as &dyn Branches)
    }

    fn look<'a>(&'a self, state_dir: &'a StateDir) -> Look<'a> {
        Look::of(state_dir, &self.here, self.git(), self.branches())
    }

    fn apply<'a>(&'a self, state_dir: &'a StateDir, how: How) -> Apply<'a> {
        Apply {
            state_dir,
            how,
            here: &self.here,
            git: self.git(),
            branches: self.branches(),
            programs: &HostPrograms,
            notifier: &HostNotifier,
        }
    }

    fn auto<'a>(&'a self, state_dir: &'a StateDir) -> Auto<'a> {
        Auto {
            apply: self.apply(state_dir, How::Auto),
        }
    }

    fn rebuild<'a>(&'a self, state_dir: &'a StateDir) -> Option<Rebuild<'a>> {
        Some(Rebuild {
            state_dir,
            here: &self.here,
            git: self.git()?,
        })
    }
}

pub struct Updates<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Updates<'a> {
    pub fn of(state_dir: &'a StateDir) -> Updates<'a> {
        Updates { state_dir }
    }

    pub fn status(&self) -> Value {
        match Found::tools() {
            Ok(found) => found.look(self.state_dir).status(),
            Err(why) => Look::shown(self.state_dir, &Cfg::of(self.state_dir), Err(why)),
        }
    }

    pub fn failure(&self) -> Option<String> {
        let status = self.status();
        status["error"]
            .as_str()
            .filter(|_| status["checkedAt"].is_string())
            .map(|why| format!("the last look failed: {why}"))
    }

    pub fn look_now(&self) -> Value {
        match Found::tools() {
            Ok(found) => found.look(self.state_dir).look_now(),
            Err(why) => {
                json!({"ok": false, "message": look::cut(&why), "install": false, "notNow": null, "update": self.status()})
            }
        }
    }

    pub fn apply(&self, how: How) -> Value {
        match Found::tools() {
            Ok(found) => found.apply(self.state_dir, how).run(),
            Err(why) => Apply::failed(why.to_string()),
        }
    }

    pub fn merge_installed(&self) -> Value {
        let git = Found::git_cli();
        Apply::merge_installed(self.state_dir, Found::as_git(git.as_ref()))
    }

    pub fn auto(&self) -> Value {
        match Found::tools() {
            Ok(found) => found.auto(self.state_dir).run(),
            Err(why) => Auto::unable(&Cfg::of(self.state_dir), &why),
        }
    }

    pub fn tick(&self) -> bool {
        Found::tools().is_ok_and(|found| {
            found.auto(self.state_dir).tick()
                || found
                    .rebuild(self.state_dir)
                    .is_some_and(|rebuild| rebuild.run())
        })
    }

    pub fn whats_new(query: &HashMap<String, String>) -> Value {
        match Found::tools() {
            Ok(found) => WhatsNew::answer(query, &found.here, found.git()),
            Err(why) => WhatsNew::refused(why.to_string()),
        }
    }

    pub fn swapped_app() -> bool {
        Here::find().is_ok_and(|here| here.app.is_some())
    }
}

#[cfg(test)]
#[path = "tests/updates.rs"]
mod tests;
