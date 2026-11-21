//! A state whose limit is a reminder reminds you once: it is the table's own (`Limit::Remind`), so a state says it in its
//! table and nowhere else. They are a ticket's Plan ready, Over, Stopped, Not yours, a question Asked, a PR's Waits for
//! GitHub, Staged, Your call and Merge refused, an item's Your call, a session's Waits for approval, and a PR's Fixing
//! while its Auto-fix is off. At each check the state's stamp decides: it waited the setting's hours
//! (Settings › Tickets › Remind after, `tickets.remind_hours`, 4 by default, 1 to 168), this stay was not reminded
//! yet, and the notice is allowed now (the Notifications switch, the working hours); the stay is then kept as reminded.
//! A state left before the hours never reminds, a later stay is a new one, and a notice held back is tried at the next
//! check. A PR in Quiet waits as long as you like and never reminds. A stay long past its hour is let go, so a state
//! kept for months does not speak. No timer: the stamps are the clock.
use crate::claims::Claims;
use prw_core::config::Settings;
use prw_core::door;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{clock, keep, log, notify};
use prw_pr::autofix::FixOwner;
use prw_sessions::record::Record;
use serde_json::{json, Value};

const KIND: &str = "reminded";
const DEFAULT_HOURS: i64 = 4;
const HOURS: (i64, i64) = (1, 168);
const STALE: i64 = 7 * clock::DAY;
/// The reminders of the waiting states, set by the hours in `state_dir`'s Settings.
pub struct Remind<'a> {
    pub state_dir: &'a StateDir,
}

/// A key whose state reminds: where it is kept and since when.
struct Waiting {
    tbl: String,
    key: String,
    state: String,
    word: String,
    since: i64,
    /// The PR whose card the notice opens, as `repo#number`; none for a key that is no PR's (a step).
    pr: String,
}

/// The whole hours a stay since `since` has waited when its reminder is due at `now` (waited `after` hours, not
/// reminded for this stay, not stale), else none.
pub fn due(since: i64, now: i64, after: i64, reminded: Option<i64>) -> Option<i64> {
    let waited = now - since;
    let late = waited < after * 3600 || waited > after * 3600 + STALE;
    (!late && reminded != Some(since)).then_some(waited / 3600)
}

/// The PR a key of `tbl` is about, as `repo#number`: a PR's own key, an item's before its `/`, else none.
fn pr_of(tbl: &str, key: &str) -> String {
    match tbl {
        "pr" => key,
        "item" => key.split_once('/').map_or(key, |(pr, _)| pr),
        _ => "",
    }
    .to_string()
}

fn slot(tbl: &str, key: &str) -> String {
    format!("{tbl} {key}")
}

fn allowed(settings: &Settings, now: i64) -> bool {
    settings.notifications_on() && settings.working_at(now)
}

impl Remind<'_> {
    /// The hours a state waits before it reminds: the setting, a value that is no number the default, one out of range
    /// the nearest end.
    pub fn hours(&self) -> i64 {
        Settings::of(self.state_dir).setting("tickets")["remind_hours"]
            .as_f64()
            .map_or(DEFAULT_HOURS, |given| {
                (given as i64).clamp(HOURS.0, HOURS.1)
            })
    }

    /// The stay of `tbl`'s `key` that was reminded: its `since`, and when.
    fn reminded(conn: &Connection, tbl: &str, key: &str) -> Option<(i64, i64)> {
        let text = keep::Keep::on(conn)
            .note_get(KIND, &slot(tbl, key))
            .ok()
            .flatten()?;
        let kept: Value = serde_json::from_str(&text).ok()?;
        Some((kept["since"].as_i64()?, kept["at"].as_i64()?))
    }

    /// What the state map says beside a state whose stay was reminded ("reminded 17:05", local time), else "".
    pub fn said(conn: &Connection, tbl: &str, key: &str, since: i64) -> String {
        match Self::reminded(conn, tbl, key) {
            Some((stay, at)) if stay == since => {
                let minutes = clock::local_minutes(at);
                format!("reminded {:02}:{:02}", minutes / 60, minutes % 60)
            }
            _ => String::new(),
        }
    }

    /// Every key whose state reminds, parked ones left out: the table's states that remind, a PR's Fixing while it waits
    /// on you, the sessions that wait for approval, and a finished step whose task is your own.
    fn waiting(reg: &Registry, conn: &Connection, settings: &Settings) -> Vec<Waiting> {
        let fix = FixOwner::of(conn, settings.auto_fix());
        let kind =
            |tbl: &str, state: &str| reg.table(tbl).and_then(|table| table.state(state)).copied();
        let mut waiting = Vec::new();
        for one in door::KeyState::list(conn, reg, None).unwrap_or_default() {
            let Some(since) = clock::parse(&one.since).filter(|_| !one.parked) else {
                continue;
            };
            let reminds = kind(&one.tbl, &one.state)
                .is_some_and(|def| fix.lived(&one.tbl, &one.key, since, def).reminds());
            let own_done = one.tbl == "step"
                && matches!(one.state.as_str(), "moving_jira" | "done")
                && Claims::own_task(conn, &one.key).is_some();
            if reminds || own_done {
                let pr = pr_of(&one.tbl, &one.key);
                waiting.push(Waiting {
                    tbl: one.tbl,
                    key: one.key,
                    state: one.state,
                    word: one.word,
                    since,
                    pr,
                });
            }
        }
        for session in Record::live(conn).unwrap_or_default() {
            if kind("session", &session.state).is_some_and(|def| def.reminds()) {
                waiting.push(Waiting {
                    tbl: "session".into(),
                    word: prw_sessions::Session::state_word(&session.state),
                    since: session.event_at.max(session.began),
                    key: session.id,
                    state: session.state,
                    pr: session.pr,
                });
            }
        }
        waiting
    }

    /// The check's turn: each waiting state whose reminder is due is told once. Returns one line each.
    pub fn run(&self, reg: &Registry, conn: &mut Connection, now: i64) -> Vec<String> {
        let after = self.hours();
        let settings = Settings::of(self.state_dir);
        let title = settings.setting("title");
        let title = title
            .as_str()
            .filter(|title| !title.is_empty())
            .unwrap_or("PR Watch");
        let mut lines = Vec::new();
        for one in Self::waiting(reg, conn, &settings) {
            let since = one.since;
            let stay = Self::reminded(conn, &one.tbl, &one.key).map(|(stay, _)| stay);
            let Some(waited) = due(since, now, after, stay) else {
                continue;
            };
            if !allowed(&settings, now) {
                continue;
            }
            let card = one.pr.replacen('#', "/", 1);
            notify::send(
                title,
                &format!("{} waits for you · {} for {waited} h.", one.key, one.word),
                &card,
            );
            let record = json!({"since": since, "at": now});
            let _ =
                keep::Keep::on(conn).note_put(KIND, &slot(&one.tbl, &one.key), &record.to_string());
            let line = format!(
                "{} {}: reminded in {} after {waited} h",
                one.tbl, one.key, one.state
            );
            log::action(&line);
            lines.push(line);
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/remind.rs"]
mod tests;
