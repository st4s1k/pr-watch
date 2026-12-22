use prw_core::config::Settings;
use prw_core::log;
use prw_core::notify::Notice;
use prw_errors::Report;
use prw_store::power::Power;
use prw_types::{clock, uncounted};
use serde_json::{json, Value};

use crate::apply::Apply;
use crate::look::{Cfg, Look};
use crate::notes::Notes;
use crate::quick::Quick;
use crate::saved::Saved;
use crate::time::{self, Window};
use crate::Error;

pub struct Auto<'a> {
    pub apply: Apply<'a>,
}

impl Auto<'_> {
    fn first_change(&self) -> String {
        let text = self.apply.here.changelog();
        let sections = Notes(&text).sections();
        let Some(newest) = sections.iter().find(|one| one["version"].is_string()) else {
            return String::new();
        };
        let mut lines = newest["lines"].as_array().into_iter().flatten().chain(
            newest["parts"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|part| part["lines"].as_array().into_iter().flatten()),
        );
        let first = lines.find_map(Value::as_str);
        let line = first.map_or(newest["title"].as_str().unwrap_or_default(), |line| {
            line.trim_start()
                .trim_start_matches(['-', '*'])
                .trim_start()
        });
        let tagless = line
            .strip_prefix("**")
            .and_then(|rest| rest.split_once("**"))
            .map_or(line, |(_, after)| after);
        tagless.trim().replace('`', "")
    }

    fn answer(action: &str, message: impl Into<String>) -> Value {
        json!({"action": action, "message": message.into()})
    }

    fn off() -> Value {
        Self::answer("none", "auto_update is off")
    }

    fn failed(why: &Error) -> Value {
        Self::answer(
            "none",
            why.to_string().chars().take(200).collect::<String>(),
        )
    }

    pub fn unable(cfg: &Cfg, why: &Error) -> Value {
        if cfg.auto {
            Self::failed(why)
        } else {
            Self::off()
        }
    }

    fn look(&self) -> Look<'_> {
        let apply = &self.apply;
        let mut look = Look::of(apply.state_dir, apply.here, apply.git, apply.feed);
        look.system = apply.system;
        look
    }

    pub fn run(&self) -> Value {
        let state_dir = self.apply.state_dir;
        let look = self.look();
        if !look.cfg.auto {
            return Self::off();
        }
        let Some(kept) = Saved(state_dir).read_or_log() else {
            return Self::answer("deferred", Error::StateUnread.to_string());
        };
        let info = match look.local_state(&kept) {
            Ok(info) => info,
            Err(why) => return Self::failed(&why),
        };
        if let Some(why) = info["error"].as_str() {
            return Self::answer("none", why);
        }
        if info["behind"].as_u64().unwrap_or(0) == 0 {
            return Self::answer("none", Look::nothing_newer(&info, "up to date"));
        }
        let release = info["newVersion"].as_str().unwrap_or_default().to_string();
        let retry_at = (kept["autoRetry"]["release"] == json!(release))
            .then(|| kept["autoRetry"]["at"].as_str().and_then(clock::parse))
            .flatten();
        match time::window(kept["autoTried"] == json!(release), retry_at, clock::now()) {
            Window::Spent => return Self::answer("none", format!("already tried {release}")),
            Window::Waits(left) => {
                return Self::answer(
                    "deferred",
                    format!("{release} is tried again in {} min", left / 60 + 1),
                )
            }
            Window::Open => {}
        }
        if let Some(why) = self.apply.config_problem() {
            self.wait(&release, &why.to_string(), i64::from(time::TURN));
            return Self::answer("deferred", format!("the update waits: {why}"));
        }
        let result = self.apply.run();
        if result["busy"] == true {
            return Self::answer("busy", result["message"].as_str().unwrap_or_default());
        }
        let reason = result["message"]
            .as_str()
            .unwrap_or("refused")
            .replace("not updated: ", "");
        let (text, done) = if result["ok"] == true && result["updated"] == true {
            let now = result["to"].as_str().unwrap_or(&release).to_string();
            (
                format!("PR Watch updated to {now}: {}", self.first_change())
                    .chars()
                    .take(220)
                    .collect::<String>(),
                true,
            )
        } else if result["ok"] == true {
            return Self::answer("none", reason);
        } else if result["retry"] == true {
            self.wait(&release, &reason, time::RETRY);
            Saved(state_dir).remember(
                json!({"autoRetry": {"release": release, "at": clock::stamp(clock::now())}}),
            );
            return Self::answer(
                "deferred",
                format!(
                    "Update not installed yet: {reason}; trying again in {} min",
                    time::RETRY / 60
                ),
            );
        } else {
            log::action(&format!("auto-update refused: {reason}"));
            let mut report = Report::new(
                "updates",
                "warning",
                &format!("Automatic update not installed: {reason}"),
            );
            report.fix_hint =
                Some("Open Update on the dashboard: it says what to fix first.".into());
            report.send(state_dir);
            (
                format!("Update not installed: {reason}")
                    .chars()
                    .take(220)
                    .collect::<String>(),
                false,
            )
        };
        Saved(state_dir).remember(
            json!({"autoTried": release, "notified": release, "autoWait": null,
                "autoResult": {"ok": done, "message": text, "at": clock::stamp(clock::now())}}),
        );
        if Settings::of(state_dir).tells_at(clock::now()) {
            let notice = Notice {
                message: text.clone(),
                ..Default::default()
            };
            self.apply.notifier.send("PR Watch", &notice);
        }
        Self::answer(if done { "updated" } else { "refused" }, text)
    }

    pub fn tick(&self) -> bool {
        let apply = &self.apply;
        let state_dir = apply.state_dir;
        let power = Power::of(state_dir);
        if power.is_off() || std::env::var("PRW_UPDATE_TICK").is_ok_and(|on| on == "off") {
            return false;
        }
        if uncounted::is_paused() {
            return false;
        }
        let Some(kept) = Saved(state_dir).read_or_log() else {
            return false;
        };
        let (look, now) = (self.look(), clock::now());
        let cfg = &look.cfg;
        let checked = kept["checkedAt"].as_str().and_then(clock::parse);
        if time::due(cfg.interval, checked, !kept["error"].is_null(), now) {
            look.check(false);
            Quick::mark();
        } else {
            Quick {
                state_dir,
                here: apply.here,
                git: apply.git,
                feed: apply.feed,
            }
            .run(cfg.interval);
        }
        cfg.auto
            && !power.checking(now)
            && self.run()["action"] == "updated"
            && apply.here.app.is_some()
    }

    pub fn wait(&self, release: &str, why: &str, after: i64) {
        let state_dir = self.apply.state_dir;
        let saved = Saved(state_dir).read();
        let before = &saved["autoWait"];
        if (before["release"].as_str(), before["why"].as_str()) != (Some(release), Some(why)) {
            log::action(&format!("auto-update of {release} not now: {why}"));
        }
        let now = clock::now();
        Saved(state_dir).remember(
            json!({"autoResult": null, "autoWait": {"release": release, "why": why, "at": clock::stamp(now),
                "next": clock::stamp(now + after)}}),
        );
    }
}

#[cfg(test)]
#[path = "tests/auto.rs"]
mod tests;
