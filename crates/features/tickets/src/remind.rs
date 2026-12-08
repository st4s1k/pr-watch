use crate::claims::Claims;
use crate::steps::Steps;
use prw_core::config::Settings;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::notify::Notice;
use prw_core::table::Registry;
use prw_pr::autofix::FixOwner;
use prw_sessions::record::Record;
use prw_store::door;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::whole::Whole;
use serde_json::{json, Value};

const KIND: &str = "reminded";
const DEFAULT_HOURS: i64 = 4;
const HOURS: (i64, i64) = (1, 168);
const STALE: i64 = 7 * clock::DAY;
pub struct Remind<'a> {
    pub state_dir: &'a StateDir,
    pub notifier: &'a dyn Notifier,
}

struct Waiting {
    tbl: String,
    key: String,
    state: String,
    word: String,
    since: i64,
    pr: String,
}

pub fn due(since: i64, now: i64, after: i64, reminded: Option<i64>) -> Option<i64> {
    let waited = now - since;
    let late = waited < after * 3600 || waited > after * 3600 + STALE;
    (!late && reminded != Some(since)).then_some(waited / 3600)
}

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
    pub fn hours(&self) -> i64 {
        Settings::of(self.state_dir).setting("tickets")["remind_hours"]
            .as_f64()
            .map_or(DEFAULT_HOURS, |given| {
                Whole::of(given).clamp(HOURS.0, HOURS.1)
            })
    }

    fn reminded(conn: &Connection, tbl: &str, key: &str) -> Option<(i64, i64)> {
        let text = keep::Keep::on(conn)
            .note_get(KIND, &slot(tbl, key))
            .ok()
            .flatten()?;
        let kept: Value = serde_json::from_str(&text).ok()?;
        Some((kept["since"].as_i64()?, kept["at"].as_i64()?))
    }

    pub fn said(conn: &Connection, tbl: &str, key: &str, since: i64) -> String {
        match Self::reminded(conn, tbl, key) {
            Some((stay, at)) if stay == since => {
                let minutes = clock::local_minutes(at);
                format!("reminded {:02}:{:02}", minutes / 60, minutes % 60)
            }
            _ => String::new(),
        }
    }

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
                && Claims::own_task(conn, &one.key).is_some()
                && !Steps::pressed(conn, &one.key);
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
                    key: session.id.to_string(),
                    state: session.state,
                    pr: session.pr,
                });
            }
        }
        waiting
    }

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
            self.notifier.send(
                title,
                &Notice {
                    message: format!("{} waits for you · {} for {waited} h.", one.key, one.word),
                    card,
                    ..Default::default()
                },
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
