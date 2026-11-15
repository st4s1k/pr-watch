//! The automatic update (`auto_update`): tried by `tick` between two checks once a look found a new release. The same
//! safe path as the Update button (apply.rs), once per release, also while sessions work
//! (they go on calling the new `prw`), with one notification with what changed, or why it was refused. A fetch or a download that fails is tried again 30 min
//! later, with no notification.

use prw_core::config::Settings;
use prw_core::here::Here;
use prw_core::power::Power;
use prw_core::statedir::StateDir;
use prw_core::{clock, log, notify};
use prw_errors::Report;
use serde_json::{json, Value};

use crate::apply::Apply;
use crate::appswap::AppSwap;
use crate::how::How;
use crate::look::Look;
use crate::notes::Notes;
use crate::quick::Quick;
use crate::saved::Saved;
use crate::time::{self, Window};
use crate::Error;

/// The automatic update of one state folder.
pub struct Auto<'a> {
    pub state_dir: &'a StateDir,
}

impl<'a> Auto<'a> {
    pub fn new(state_dir: &'a StateDir) -> Auto<'a> {
        Auto { state_dir }
    }

    /// The first bullet of the newest release's changelog section, without its Added/Changed/Fixed tag.
    fn first_change() -> String {
        let text = Here::find()
            .map(|here| here.changelog())
            .unwrap_or_default();
        let sections = Notes(&text).sections();
        let Some(newest) = sections.iter().find(|one| one["version"].is_string()) else {
            return String::new();
        };
        let lines = newest["lines"].as_array().into_iter().flatten().chain(
            newest["parts"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|part| part["lines"].as_array().into_iter().flatten()),
        );
        let first = lines.filter_map(Value::as_str).next();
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

    /// One automatic update attempt: `{action: none | deferred | busy | updated | refused, message}`.
    pub fn run(&self) -> Value {
        let state_dir = self.state_dir;
        let look = Look::of(state_dir);
        let cfg = &look.cfg;
        if !cfg.auto {
            return Self::answer("none", "auto_update is off");
        }
        let info = match Here::find()
            .map_err(Error::from)
            .and_then(|here| look.local_state(&here, here.git().ok().as_ref(), None))
        {
            Ok(info) => info,
            Err(why) => {
                return Self::answer(
                    "none",
                    why.to_string().chars().take(200).collect::<String>(),
                )
            }
        };
        if !info["error"].is_null() || info["behind"].as_u64().unwrap_or(0) == 0 {
            return Self::answer("none", info["error"].as_str().unwrap_or("up to date"));
        }
        let release = info["newVersion"].as_str().unwrap_or_default().to_string();
        let kept = Saved(state_dir).read();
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
        let result = Apply::new(state_dir, How::Auto).run();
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
                format!("PR Watch updated to {now}: {}", Self::first_change())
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
            prw_errors::report(state_dir, &report);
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
        let settings = Settings::of(state_dir);
        if !time::after_hours(settings.working_hours(), clock::now()) {
            let title = settings.setting("title");
            notify::send(
                title
                    .as_str()
                    .filter(|t| !t.is_empty())
                    .unwrap_or("PR Watch"),
                &text,
                "",
            );
        }
        Self::answer(if done { "updated" } else { "refused" }, text)
    }

    /// The turn of the loop `prw serve` keeps: the full look when it is due, then the automatic update between checks.
    /// `PRW_UPDATE_TICK=off` takes no turn (the tests' sandbox: a look must not reach the network on its own).
    /// True when the turn swapped the app: the code on disk is no longer the code that runs.
    pub fn tick(&self) -> bool {
        let state_dir = self.state_dir;
        let power = Power::of(state_dir);
        if power.is_off() || std::env::var("PRW_UPDATE_TICK").is_ok_and(|on| on == "off") {
            return false;
        }
        let (look, kept, now) = (Look::of(state_dir), Saved(state_dir).read(), clock::now());
        let cfg = &look.cfg;
        let checked = kept["checkedAt"].as_str().and_then(clock::parse);
        if time::due(cfg.interval, checked, !kept["error"].is_null(), now) {
            look.check(false);
            Quick::mark();
        } else {
            Quick { state_dir }.run(cfg.interval);
        }
        cfg.auto
            && !power.checking(now)
            && self.run()["action"] == "updated"
            && AppSwap::swapped_app()
    }

    /// An automatic update of `release` that does not install now and is tried again after `after` seconds: `autoWait`
    /// (the Update button and its dialog say it), and one actions.log line the first time per release and reason.
    pub fn wait(&self, release: &str, why: &str, after: i64) {
        let state_dir = self.state_dir;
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
