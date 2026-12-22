use crate::claims::Claims;
use crate::flow::TABLE;
use crate::steps::Steps;
use crate::ticketrun::TicketRun;
use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::notify::Notice;
use prw_core::table::Owner;
use prw_pr::autofix::FixOwner;
use prw_pr::pictureshelf::PictureShelf;
use prw_sessions::record::Record;
use prw_store::door;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::whole::Whole;
use serde_json::{json, Value};

const KIND: &str = "reminded";
const DEFAULT_HOURS: i64 = 4;
const HOURS: (i64, i64) = (1, 168);
const STALE: i64 = 7 * clock::DAY;
pub struct Remind<'a> {
    pub run: &'a TicketRun<'a>,
}

struct Waiting {
    tbl: String,
    key: String,
    state: String,
    word: String,
    waits_for: Owner,
    stay: i64,
    since: i64,
    pr: String,
}

impl Waiting {
    fn of_row(
        reg: &Registry,
        conn: &Db,
        fix: &FixOwner<'_>,
        row: door::StateRow,
    ) -> Option<Waiting> {
        let def = *reg.table(&row.tbl)?.state(&row.state)?;
        let step = row.tbl == TABLE;
        let (waits_for, word, since) = if row.parked {
            let at = if row.parked_at == 0 {
                row.since
            } else {
                row.parked_at
            };
            (step && !def.end).then_some((Owner::You, "Parked", at))?
        } else {
            let own_done = step
                && matches!(row.state.as_str(), "moving_jira" | "done")
                && Claims::own_task(conn, &row.key).is_some()
                && !Steps::pressed(conn, &row.key);
            let lived = fix.lived(&row.tbl, &row.key, row.since, def);
            (lived.reminds() || own_done).then_some((
                Self::waits_for(lived.owner),
                def.word,
                row.since,
            ))?
        };
        Some(Waiting {
            pr: pr_of(&row.tbl, &row.key),
            tbl: row.tbl,
            key: row.key,
            state: row.state,
            word: word.to_string(),
            waits_for,
            stay: row.since,
            since,
        })
    }

    fn waits_for(owner: Owner) -> Owner {
        match owner {
            Owner::Github | Owner::Teammates => owner,
            Owner::You | Owner::App | Owner::Session(_) | Owner::Itself | Owner::Nobody => {
                Owner::You
            }
        }
    }

    fn message(&self, waited: i64) -> String {
        format!(
            "{} waits for {} · {} for {waited} h.",
            self.key,
            self.waits_for.name(),
            self.word
        )
    }

    fn on_teammates_pr(&self, conn: &Db, shelf: &PictureShelf) -> Result<bool, Failure> {
        let pr = pr_of(&self.tbl, &self.key);
        if pr.is_empty() {
            return Ok(false);
        }
        Ok(shelf.get(conn, &pr)?.is_some_and(|facts| !facts.mine))
    }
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

impl Remind<'_> {
    pub fn hours(&self) -> i64 {
        Settings::of(self.run.state_dir).setting("tickets")["remind_hours"]
            .as_f64()
            .map_or(DEFAULT_HOURS, |given| {
                Whole::of(given).clamp(HOURS.0, HOURS.1)
            })
    }

    fn reminded(conn: &Db, tbl: &str, key: &str) -> Option<(i64, i64)> {
        let text = keep::Keep::on(conn)
            .note_get(KIND, &slot(tbl, key))
            .ok()
            .flatten()?;
        let kept: Value = serde_json::from_str(&text).ok()?;
        Some((kept["since"].as_i64()?, kept["at"].as_i64()?))
    }

    pub fn said(conn: &Db, tbl: &str, key: &str, since: i64) -> String {
        match Self::reminded(conn, tbl, key) {
            Some((stay, at)) if stay == since => format!("reminded {}", clock::local_time(at)),
            _ => String::new(),
        }
    }

    fn waiting(reg: &Registry, conn: &Db, settings: &Settings) -> Result<Vec<Waiting>, Failure> {
        let fix = FixOwner::of(conn, settings.auto_fix());
        let mut waiting: Vec<Waiting> = door::StateRow::list(conn)?
            .into_iter()
            .filter_map(|row| Waiting::of_row(reg, conn, &fix, row))
            .collect();
        let sessions = reg.table("session");
        for session in Record::live(conn).unwrap_or_default() {
            let def = sessions.and_then(|table| table.state(&session.state));
            if let Some(def) = def.filter(|def| def.reminds()) {
                let since = session.event_at.max(session.began);
                waiting.push(Waiting {
                    tbl: "session".into(),
                    word: prw_sessions::Session::state_word(&session.state),
                    waits_for: Waiting::waits_for(def.owner),
                    stay: since,
                    since,
                    key: session.id.to_string(),
                    state: session.state,
                    pr: session.pr,
                });
            }
        }
        Ok(waiting)
    }

    pub fn run(
        &self,
        reg: &Registry,
        conn: &mut Db,
        shelf: &PictureShelf,
        now: i64,
    ) -> Vec<String> {
        let after = self.hours();
        let settings = Settings::of(self.run.state_dir);
        let mut lines = Vec::new();
        let waiting = match Self::waiting(reg, conn, &settings) {
            Ok(waiting) => waiting,
            Err(why) => {
                log::action(&format!(
                    "remind: the states could not be read, no reminder in this check: {why}"
                ));
                return lines;
            }
        };
        for one in waiting {
            let told = Self::reminded(conn, &one.tbl, &one.key)
                .filter(|(stay, _)| *stay == one.stay)
                .map(|_| one.since);
            let Some(waited) = due(one.since, now, after, told) else {
                continue;
            };
            if !settings.tells_at(now) {
                continue;
            }
            match one.on_teammates_pr(conn, shelf) {
                Ok(false) => {}
                Ok(true) => continue,
                Err(why) => {
                    log::action(&format!(
                        "{} {}: no reminder in this check, its PR could not be read: {why}",
                        one.tbl, one.key
                    ));
                    continue;
                }
            }
            let card = one.pr.replacen('#', "/", 1);
            self.run.notifier.send(
                "PR Watch",
                &Notice {
                    message: one.message(waited),
                    card,
                    ..Default::default()
                },
            );
            let record = json!({"since": one.stay, "at": now});
            keep::Keep::on(conn)
                .note_put(KIND, &slot(&one.tbl, &one.key), &record.to_string())
                .or_log("remind note");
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
