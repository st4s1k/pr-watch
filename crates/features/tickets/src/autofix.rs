use crate::Error;
use prw_core::config::Settings;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;

use crate::prs::Pr;
use crate::work::Work;

const NOTE: &str = "ticket-auto";
const TOP: &str = "ticket-auto-top";
const NAMES: [&str; 2] = ["auto_fix", "auto_push"];

pub struct AutoFix<'a> {
    pub state_dir: &'a StateDir,
}

impl AutoFix<'_> {
    fn own(conn: &Db, key: &str) -> Option<bool> {
        match keep::Keep::on(conn)
            .note_get(NOTE, key)
            .ok()
            .flatten()
            .as_deref()
        {
            Some("on") => Some(true),
            Some("off") => Some(false),
            _ => None,
        }
    }

    pub(crate) fn top(&self) -> bool {
        Settings::of(self.state_dir).setting("tickets")["auto_full"] == true
    }

    pub fn chosen(&self, conn: &Db, key: &str) -> bool {
        Self::own(conn, key).unwrap_or_else(|| self.top())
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
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let on = self.top();
        let word = if on { "on" } else { "off" };
        let before = keep::Keep::on(conn).note_get(TOP, "all").ok().flatten();
        if before.as_deref() == Some(word)
            || keep::Keep::on(conn).note_put(TOP, "all", word).is_err()
        {
            return Vec::new();
        }
        let mut lines = Vec::new();
        if before.is_none() {
            return lines;
        }
        for (ticket, prs) in Pr::by_ticket_on(conn, shelf) {
            if Work::of(conn, &ticket).is_none() || Self::own(conn, &ticket).is_some() {
                continue;
            }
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
        lines
    }

    pub fn switches(&self, conn: &mut Db) -> Vec<String> {
        self.switches_on(conn, &prw_pr::pictureshelf::PictureShelf::new())
    }

    pub fn switches_on(
        &self,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let mut lines = self.top_flipped(conn, shelf);
        for (ticket, prs) in Pr::by_ticket_on(conn, shelf) {
            if Work::of(conn, &ticket).is_none() {
                continue;
            }
            let on = self.chosen(conn, &ticket);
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
