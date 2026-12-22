use std::collections::HashMap;

use crate::Error;
use prw_core::config::Settings;
use prw_core::log;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::prs::Pr;
use crate::unread::Unread;
use crate::work::Work;

const NOTE: &str = "ticket-auto";
const TOP: &str = "ticket-auto-top";
const NAMES: [&str; 2] = ["auto_fix", "auto_push"];

pub struct AutoFix<'a> {
    pub state_dir: &'a StateDir,
}

impl AutoFix<'_> {
    fn own(conn: &Db, key: &str) -> Result<Option<bool>, Failure> {
        let kept = keep::Keep::on(conn).note_get(NOTE, key)?;
        Ok(match kept.as_deref() {
            Some("on") => Some(true),
            Some("off") => Some(false),
            _ => None,
        })
    }

    pub(crate) fn top(&self) -> bool {
        Settings::of(self.state_dir).setting("tickets")["auto_full"] == true
    }

    pub fn chosen(&self, conn: &Db, key: &str) -> Result<bool, Failure> {
        Ok(Self::own(conn, key)?.unwrap_or_else(|| self.top()))
    }

    pub fn start_choice(
        &self,
        conn: &mut Db,
        key: &str,
        picked: Option<bool>,
    ) -> Result<(), Error> {
        match picked {
            Some(picked) if picked != self.top() => Self::flip(conn, key, picked).map(|_| ()),
            _ => Ok(()),
        }
    }

    pub fn flip(conn: &mut Db, key: &str, on: bool) -> Result<String, Error> {
        if Work::of(conn, key).is_none() {
            return Err(Error::Refused(format!(
                "no session of PR Watch's is on {key}"
            )));
        }
        keep::Keep::on(conn).note_put(NOTE, key, if on { "on" } else { "off" })?;
        let open: Vec<String> = Pr::by_ticket(conn)
            .get(key)
            .into_iter()
            .flatten()
            .filter(|pr| pr.open())
            .map(Pr::key)
            .collect();
        for pr in &open {
            for name in NAMES {
                keep::Keep::on(conn).put_switch(pr, name, on)?;
            }
        }
        Ok(format!(
            "{key}: Fully automatic {}; {} open PR(s) follow",
            if on { "on" } else { "off" },
            open.len()
        ))
    }

    fn top_flipped(
        &self,
        conn: &mut Db,
        by_ticket: &HashMap<String, Vec<Pr>>,
    ) -> Result<Vec<String>, Failure> {
        let on = self.top();
        let word = if on { "on" } else { "off" };
        let before = keep::Keep::on(conn).note_get(TOP, "all")?;
        if before.as_deref() == Some(word) {
            return Ok(Vec::new());
        }
        let mut followers = Vec::new();
        if before.is_some() {
            for (ticket, prs) in by_ticket {
                if Work::of(conn, ticket).is_none() {
                    continue;
                }
                let own = Self::own(conn, ticket).map_err(|why| Failure {
                    line: format!("the choice of {ticket} could not be read: {why}"),
                    ..why
                })?;
                if own.is_none() {
                    followers.push((ticket, prs));
                }
            }
        }
        keep::Keep::on(conn).note_put(TOP, "all", word)?;
        let mut lines = Vec::new();
        for (ticket, prs) in followers {
            for pr in prs.iter().filter(|pr| pr.open()) {
                for name in NAMES {
                    if keep::Keep::on(conn).put_switch(&pr.key(), name, on).is_ok() {
                        lines.push(format!(
                            "{ticket}: {} {name} {word}, as the top switch",
                            pr.key()
                        ));
                    }
                }
            }
        }
        Ok(lines)
    }

    pub fn switches(&self, conn: &mut Db) -> Vec<String> {
        self.switches_on(conn, &prw_pr::pictureshelf::PictureShelf::new())
    }

    pub fn switches_on(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let Some(by_ticket) = Unread::or_waits(
            Pr::by_ticket_checked_on(conn, shelf).map_err(Unread::PullRequests),
            "setting Auto-fix and Auto-push of your tickets' PRs",
        ) else {
            return Vec::new();
        };
        let mut lines = self.top_flipped(conn, &by_ticket).unwrap_or_else(|why| {
            log::action(&format!(
                "tickets: the top Fully automatic switch waits: {why}"
            ));
            Vec::new()
        });
        for (ticket, prs) in &by_ticket {
            if Work::of(conn, ticket).is_none() {
                continue;
            }
            let on = match self.chosen(conn, ticket) {
                Ok(on) => on,
                Err(why) => {
                    lines.push(format!(
                        "{ticket}: no Auto-fix or Auto-push set: its Fully automatic choice could not be read: {why}"
                    ));
                    continue;
                }
            };
            for pr in prs.iter().filter(|pr| pr.open()) {
                for name in NAMES {
                    let unset = matches!(keep::Keep::on(conn).switch(&pr.key(), name), Ok(None));
                    if unset && keep::Keep::on(conn).put_switch(&pr.key(), name, on).is_ok() {
                        lines.push(format!(
                            "{ticket}: {} {name} {}, as PR Watch started it",
                            pr.key(),
                            if on { "on" } else { "off" }
                        ));
                    }
                }
            }
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/autofix.rs"]
mod tests;
