use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use prw_answers::updateline::{UpdateApplyAnswer, UpdateCheckAnswer};
use prw_core::git::Git;
use prw_core::here::Here;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::releasefeed::ReleaseFeed;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::apply::Apply;
use crate::appswap::AppSwap;
use crate::auto::Auto;
use crate::look::{self, Cfg, Look};
use crate::rebuild::Rebuild;
use crate::releases::Edition;
use crate::swapops::REAL_OPS;
use crate::system::{System, UpdateSystem};
use crate::whatsnew::WhatsNew;
use crate::How;

pub struct Updates<'a> {
    state_dir: &'a StateDir,
    git: Option<&'a dyn Git>,
    feed: Option<&'a dyn ReleaseFeed>,
    programs: &'a dyn Programs,
    notifier: &'a dyn Notifier,
}

impl<'a> Updates<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        git: Option<&'a dyn Git>,
        feed: Option<&'a dyn ReleaseFeed>,
        programs: &'a dyn Programs,
        notifier: &'a dyn Notifier,
    ) -> Updates<'a> {
        Updates {
            state_dir,
            git,
            feed,
            programs,
            notifier,
        }
    }

    fn look<'b>(&'b self, here: &'b Here) -> Look<'b> {
        Look::of(self.state_dir, here, self.git, self.feed)
    }

    fn apply_with<'b>(&'b self, here: &'b Here, how: How) -> Apply<'b> {
        Apply {
            state_dir: self.state_dir,
            how,
            here,
            git: self.git,
            feed: self.feed,
            programs: self.programs,
            notifier: self.notifier,
            system: System::for_app(here.app.as_deref()),
            ops: &REAL_OPS,
        }
    }

    fn auto_with<'b>(&'b self, here: &'b Here) -> Auto<'b> {
        Auto {
            apply: self.apply_with(here, How::Auto),
        }
    }

    fn rebuild<'b>(&'b self, here: &'b Here) -> Option<Rebuild<'b>> {
        Some(Rebuild {
            state_dir: self.state_dir,
            here,
            git: self.git?,
        })
    }

    pub fn status(&self) -> Value {
        match Here::find() {
            Ok(here) => self.look(&here).status(),
            Err(why) => Look::shown(self.state_dir, &Cfg::of(self.state_dir), Err(why.into())),
        }
    }

    pub fn status_typed(&self) -> prw_answers::updates::UpdateStatus {
        prw_answers::updates::UpdateStatus::from_json(&self.status())
    }

    pub fn failure(&self) -> Option<String> {
        let status = self.status();
        status["error"]
            .as_str()
            .filter(|_| status["checkedAt"].is_string())
            .map(|why| format!("the last look failed: {why}"))
    }

    pub fn look_now_typed(&self) -> UpdateCheckAnswer {
        match Here::find() {
            Ok(here) => self.look(&here).look_now_typed(),
            Err(why) => UpdateCheckAnswer {
                ok: false,
                message: look::cut(&why),
                extra: BTreeMap::from([
                    ("install".into(), json!(false)),
                    ("notNow".into(), Value::Null),
                    ("update".into(), self.status()),
                ]),
            },
        }
    }

    pub fn look_now(&self) -> Value {
        serde_json::to_value(self.look_now_typed()).unwrap_or(Value::Null)
    }

    pub fn apply(&self, how: How) -> Value {
        self.apply_for(how, None)
    }

    pub fn apply_for_typed(&self, how: How, edition: Option<Edition>) -> UpdateApplyAnswer {
        match Here::find() {
            Ok(here) => self.apply_with(&here, how).run_for_typed(edition),
            Err(why) => UpdateApplyAnswer {
                ok: false,
                message: why.to_string(),
                ..UpdateApplyAnswer::default()
            },
        }
    }

    pub fn apply_for(&self, how: How, edition: Option<Edition>) -> Value {
        serde_json::to_value(self.apply_for_typed(how, edition)).unwrap_or(Value::Null)
    }

    pub fn install_plus_typed(&self, how: How) -> UpdateApplyAnswer {
        match Here::find() {
            Ok(here) => self.apply_with(&here, how).install_plus_typed(),
            Err(why) => UpdateApplyAnswer {
                ok: false,
                message: why.to_string(),
                ..UpdateApplyAnswer::default()
            },
        }
    }

    pub fn install_plus(&self, how: How) -> Value {
        serde_json::to_value(self.install_plus_typed(how)).unwrap_or(Value::Null)
    }

    pub fn merge_installed(&self) -> Value {
        Apply::merge_installed(self.state_dir, self.git)
    }

    pub fn auto(&self) -> Value {
        match Here::find() {
            Ok(here) => self.auto_with(&here).run(),
            Err(why) => Auto::unable(&Cfg::of(self.state_dir), &why.into()),
        }
    }

    pub fn tick(&self) -> bool {
        Here::find().is_ok_and(|here| {
            self.auto_with(&here).tick() || self.rebuild(&here).is_some_and(|rebuild| rebuild.run())
        })
    }

    pub fn whats_new_typed(
        ask: &prw_answers::whatsnew::WhatsNewAsk,
        git: Option<&dyn Git>,
    ) -> prw_answers::whatsnew::WhatsNew {
        match Here::find() {
            Ok(here) => WhatsNew::answer_typed(ask, &here, git),
            Err(why) => WhatsNew::refused_typed(why.to_string()),
        }
    }

    pub fn whats_new(query: &HashMap<String, String>, git: Option<&dyn Git>) -> Value {
        match Here::find() {
            Ok(here) => WhatsNew::answer(query, &here, git),
            Err(why) => WhatsNew::refused(why.to_string()),
        }
    }

    pub fn swapped_app() -> bool {
        Here::find().is_ok_and(|here| here.app.is_some())
    }

    pub fn sweep_old(app: &Path) {
        AppSwap::sweep_old(app);
    }

    pub fn releases(&self) -> Value {
        let here = match Here::find() {
            Ok(here) => here,
            Err(why) => return json!({"ok": false, "message": look::cut(&why)}),
        };
        let Some((host, repo)) = here.upstream(self.git) else {
            return json!({"ok": false, "message": look::NO_UPSTREAM});
        };
        let Some(feed) = self.feed else {
            return json!({"ok": false, "message": look::cut(&prw_core::HostError::NoProgram)});
        };
        match crate::releases::Release::list(feed, &host, &repo) {
            Ok(entries) => {
                let tags: Vec<String> = entries
                    .iter()
                    .filter(|entry| crate::releases::Release::full(entry))
                    .filter_map(|entry| entry["tag_name"].as_str().map(String::from))
                    .collect();
                let sorted = prw_types::version::Version::newest_first(tags);
                json!({"ok": true, "releases": sorted})
            }
            Err(why) => json!({"ok": false, "message": look::cut(&why)}),
        }
    }
}

#[cfg(test)]
#[path = "tests/updates.rs"]
mod tests;
