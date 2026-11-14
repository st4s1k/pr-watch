//! A state that waits for you reminds you once: a ticket's Plan ready, Stopped, Not yours and Asks you, a PR's Waits for
//! GitHub, Your call, Held and Merge refused, and its Fixing while its Auto-fix is off. At each check the state's stamp decides: it waited the setting's hours
//! (Settings › Tickets › Remind after, `tickets.remind_hours`, 4 by default, 1 to 168), this stay was not reminded
//! yet, and the notice is allowed now (the Notifications switch, the working hours); the stay is then kept as reminded.
//! A state left before the hours never reminds, a later stay is a new one, and a notice held back is tried at the next
//! check. A teammate's PR you moved to Quiet by hand (Held) never reminds. A stay long past its hour is let go, so a state kept for months does not speak. No timer: the stamps are the
//! clock.
use crate::claims;
use prw_core::config::Settings;
use prw_core::door;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{clock, keep, log, notify};
use prw_pr::picture::Picture;
use serde_json::{json, Value};

const KIND: &str = "reminded";
const DEFAULT_HOURS: i64 = 4;
const HOURS: (i64, i64) = (1, 168);
const STALE: i64 = 7 * clock::DAY;
/// The reminders of the waiting states, set by the hours in `state_dir`'s Settings.
pub struct Remind<'a> {
    pub state_dir: &'a StateDir,
}

/// Per table, the states that wait for you.
const WAITS: [(&str, &[&str]); 3] = [
    ("step", &["plan_ready", "stopped", "not_yours"]),
    ("question", &["asked"]),
    (
        "pr",
        &["waits_for_github", "your_call", "held", "merge_refused"],
    ),
];

/// The whole hours a stay since `since` has waited when its reminder is due at `now` (waited `after` hours, not
/// reminded for this stay, not stale), else none.
pub fn due(since: i64, now: i64, after: i64, reminded: Option<i64>) -> Option<i64> {
    let waited = now - since;
    let late = waited < after * 3600 || waited > after * 3600 + STALE;
    (!late && reminded != Some(since)).then_some(waited / 3600)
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
        let text = keep::note_get(conn, KIND, &slot(tbl, key)).ok().flatten()?;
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

    /// The check's turn: each waiting state whose reminder is due is told once. Returns one line each.
    pub fn run(&self, reg: &Registry, conn: &mut Connection, now: i64) -> Vec<String> {
        let after = self.hours();
        let settings = Settings::of(self.state_dir);
        let title = settings.setting("title");
        let title = title
            .as_str()
            .filter(|title| !title.is_empty())
            .unwrap_or("PR Watch");
        let kept = door::list(conn, reg, None).unwrap_or_default();
        let mut lines = Vec::new();
        for one in kept {
            let waits = WAITS
                .iter()
                .any(|(tbl, states)| *tbl == one.tbl && states.contains(&one.state.as_str()))
                || (one.tbl == "pr"
                    && prw_pr::autofix::waits_on(
                        conn,
                        settings.auto_fix(),
                        (&one.key, &one.state, clock::parse(&one.since).unwrap_or(0)),
                    )
                    .is_some());
            let own_done = one.tbl == "step"
                && one.state == "done"
                && claims::own_task(conn, &one.key).is_some();
            let waits = waits || own_done;
            let by_hand =
                one.tbl == "pr" && one.state == "held" && !Picture::is_mine_at(conn, &one.key);
            let Some(since) = clock::parse(&one.since).filter(|_| waits && !one.parked && !by_hand)
            else {
                continue;
            };
            let stay = Self::reminded(conn, &one.tbl, &one.key).map(|(stay, _)| stay);
            let Some(waited) = due(since, now, after, stay) else {
                continue;
            };
            if !allowed(&settings, now) {
                continue;
            }
            let card = if one.tbl == "pr" {
                one.key.replacen('#', "/", 1)
            } else {
                String::new()
            };
            notify::send(
                title,
                &format!("{} waits for you · {} for {waited} h.", one.key, one.word),
                &card,
            );
            let record = json!({"since": since, "at": now});
            let _ = keep::note_put(conn, KIND, &slot(&one.tbl, &one.key), &record.to_string());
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
