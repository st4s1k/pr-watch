use prw_core::account::Account;
use prw_core::config::Settings;
use prw_core::prreads::PrReads;
use prw_store::{keep, store};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::{clock, settings};
use serde_json::{json, Value};
use std::fmt::Write as _;

use crate::file::ConfigFile;
use crate::workinghours::WorkingHours;
use crate::Error;

pub struct PrSwitches<'a> {
    state_dir: &'a StateDir,
    pr: &'a PrKey,
    reads: Result<&'a dyn PrReads, &'a str>,
    account: Option<&'a dyn Account>,
}

impl<'a> PrSwitches<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        pr: &'a PrKey,
        reads: Result<&'a dyn PrReads, &'a str>,
    ) -> Self {
        Self {
            state_dir,
            pr,
            reads,
            account: None,
        }
    }

    #[must_use]
    pub fn with_account(mut self, account: Option<&'a dyn Account>) -> Self {
        self.account = account;
        self
    }

    fn gate(key: &str, default: bool, settings: &Settings) -> bool {
        settings.setting(key)["on"].as_bool().unwrap_or(default)
    }

    fn refusal(&self, repo: &settings::Repo) -> Option<String> {
        let what = self.pr.shown();
        let seen = match self.reads {
            Ok(reads) => reads
                .view(repo, self.pr.number(), "state,author")
                .map_err(|why| why.to_string()),
            Err(missing) => Err(missing.to_string()),
        };
        let seen = match seen {
            Ok(seen) => seen,
            Err(why) => return Some(format!("{what} not read: {why}")),
        };
        let state = seen["state"].as_str().unwrap_or("");
        if state != "OPEN" {
            return Some(format!(
                "{what} is {}: My PRs' switches are on open PRs only",
                state.to_lowercase()
            ));
        }
        let login = seen["author"]["login"].as_str().unwrap_or("");
        repo.me
            .as_ref()
            .is_none_or(|me| !login.eq_ignore_ascii_case(me.as_str()))
            .then(|| {
                format!(
                    "{what} is not yours (by {login}): My PRs' switches are on your own PRs only"
                )
            })
    }

    fn one(name: &str, on: bool, held: Option<&str>, more: &str, extra: &Value) -> Value {
        let held = held.filter(|_| on);
        let words = format!(
            "{name} {}{more}{}",
            if on { "on" } else { "off" },
            held.map_or(String::new(), |step| format!(
                ", but the {step} step is off"
            ))
        );
        let mut fields =
            json!({"on": on, "held_by": held, "active": on && held.is_none(), "words": words});
        fields
            .as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(extra.as_object().cloned().unwrap_or_default()));
        fields
    }

    pub fn read(&self) -> Result<Value, Error> {
        let (state_dir, pr) = (self.state_dir, self.pr);
        let repo = pr.repo();
        let settings = Settings::of(state_dir);
        let watched = pr
            .repo_name()
            .and_then(|name| settings.repo_with_login(&name, self.account))
            .ok_or_else(|| Error::UnknownRepo(repo.to_string()))?;
        if let Some(why) = self.refusal(&watched) {
            return Err(Error::Refused(why));
        }
        let conn = store::open(&state_dir.db())?;
        let key = pr.to_string();
        let own = |name: &str| {
            keep::Keep::on(&conn)
                .switch(&key, name)
                .ok()
                .flatten()
                .unwrap_or(false)
        };
        let (fix_gate, push_gate) = (
            Self::gate("auto_fix", true, &settings),
            settings.auto_push(),
        );
        let mine = settings.setting("auto_review")["mine"]["on"]
            .as_bool()
            .unwrap_or(true);
        let merge = settings.auto_merge();
        let method = settings.merge_method().word();
        let rebase = settings.auto_rebase();
        let raw = ConfigFile::of(state_dir).read_raw()?.unwrap_or_default();
        let (window, inside) = WorkingHours::of(&raw).now(clock::local_minutes(clock::now()));
        let when = if window == "always" || window == "all day" {
            window.clone()
        } else {
            format!(
                "{window}, {} now",
                if inside { "inside" } else { "outside" }
            )
        };
        Ok(json!({
            "repo": watched.name, "pr": pr.number(),
            "auto_review": Self::one("Private review", mine, None, "", &json!({})),
            "auto_fix": Self::one("Auto-fix", own("auto_fix"), (!fix_gate).then_some("Fix"), "", &json!({})),
            "auto_push": Self::one("Auto-push", own("auto_push"), (!push_gate).then_some("Push").or((!fix_gate).then_some("Fix")), "", &json!({})),
            "auto_merge": Self::one("Auto-merge", merge, None, &if merge { format!(" ({method})") } else { String::new() }, &json!({"method": method})),
            "auto_rebase": Self::one("Auto-rebase", rebase, None, &format!(" (all repos){}", if rebase { format!(" · {when}") } else { String::new() }), &json!({"hours": {"window": window, "inside": inside}})),
        }))
    }

    pub fn lines(shown: &Value) -> String {
        [
            "auto_review",
            "auto_fix",
            "auto_push",
            "auto_merge",
            "auto_rebase",
        ]
        .iter()
        .fold(String::new(), |mut out, key| {
            let _ = writeln!(out, "{}", shown[key]["words"].as_str().unwrap_or(""));
            out
        })
    }
}

#[cfg(test)]
#[path = "tests/prswitches.rs"]
mod tests;
