//! The PRs of a ticket PR Watch started get Auto-fix and Auto-push, once: the ticket's Fully automatic choice is the
//! value they are first given. A ticket follows the top Fully automatic switch (`tickets.auto_full`, off by default)
//! until its own choice is set, in Start's dialog or by its card's switch; its own choice wins, on or off. A switch you
//! flipped on a PR is never set again by a check. The card's switch sets both on the ticket's open PRs now and for the
//! ones that come; a flip of the top switch does so for the tickets that follow it.

use crate::Error;
use prw_core::config::Settings;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;

use crate::prs::Pr;
use crate::work::Work;

const NOTE: &str = "ticket-auto";
/// The note that keeps the top switch's value the PRs were last given, so a flip is seen once.
const TOP: &str = "ticket-auto-top";
const NAMES: [&str; 2] = ["auto_fix", "auto_push"];

/// The Fully automatic switches of `state_dir`: the top one and each ticket's own choice.
pub struct AutoFix<'a> {
    pub state_dir: &'a StateDir,
}

impl AutoFix<'_> {
    /// The ticket's own choice, None while it follows the top switch.
    fn own(conn: &Connection, key: &str) -> Option<bool> {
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

    /// The top Fully automatic switch.
    pub(crate) fn top(&self) -> bool {
        Settings::of(self.state_dir).setting("tickets")["auto_full"] == true
    }

    /// The ticket's choice: its own, else the top switch.
    pub fn chosen(&self, conn: &Connection, key: &str) -> bool {
        Self::own(conn, key).unwrap_or_else(|| self.top())
    }

    /// Start's dialog picked `picked` for `key`: kept as the ticket's own choice only when it is unlike the top switch;
    /// like it, the ticket follows the switch.
    pub fn start_choice(
        &self,
        conn: &mut Connection,
        key: &str,
        picked: Option<bool>,
    ) -> Result<(), Error> {
        match picked {
            Some(picked) if picked != self.top() => Self::flip(conn, key, picked).map(|_| ()),
            _ => Ok(()),
        }
    }

    /// The card's Fully automatic switch (or Start's dialog) on `key`: kept for its PRs to come, and set on its open PRs.
    pub fn flip(conn: &mut Connection, key: &str, on: bool) -> Result<String, Error> {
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

    /// The top switch was flipped since the last check: the open PRs of the tickets that follow it follow it.
    fn top_flipped(&self, conn: &mut Connection) -> Vec<String> {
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
        for (ticket, prs) in Pr::by_ticket(conn) {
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

    /// The PRs of a ticket PR Watch started get the ticket's choice, once: a switch you flipped is never set again.
    pub fn switches(&self, conn: &mut Connection) -> Vec<String> {
        let mut lines = self.top_flipped(conn);
        for (ticket, prs) in Pr::by_ticket(conn) {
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
