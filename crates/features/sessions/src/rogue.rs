use prw_core::log::{self, OrLog};
use prw_core::sessions::Sessions;
use prw_errors::Report;
use prw_store::check::Round;
use prw_store::keep;
use prw_store::store;
use prw_types::statedir::StateDir;
use prw_types::SessionId;

use crate::view::View;

pub struct Rogue;

impl Rogue {
    const SOURCE: &str = "rogue sessions";
    const SEEN: &str = "rogue-seen";

    pub fn end_leftovers(state_dir: &StateDir, sessions: &dyn Sessions) {
        let conn = match store::open(&state_dir.db()) {
            Ok(conn) => conn,
            Err(why) => {
                log::action(&format!("leftover sessions: records not opened: {why}"));
                return;
            }
        };
        let sheet = match View::of(sessions, &conn).sheet() {
            Ok(sheet) => sheet,
            Err(why) => {
                log::action(&format!("leftover sessions: records not read: {why}"));
                return;
            }
        };
        let leftovers = sheet
            .iter()
            .filter(|one| one["rogue"] == true && one["attached"] != true)
            .filter_map(|one| one["id"].as_str()?.parse::<SessionId>().ok());
        for id in leftovers {
            match sessions.end(&id) {
                Ok(()) => log::action(&format!("{id}: left behind with no live record, ended")),
                Err(why) => log::action(&format!("{id}: left behind and not ended: {why}")),
            }
        }
    }

    pub fn check(round: &mut Round, sessions: &dyn Sessions) {
        let (conn, state_dir) = (&mut *round.conn, round.state_dir);
        let Ok(sheet) = View::of(sessions, conn).sheet() else {
            return;
        };
        let mut found: Vec<String> = sheet
            .iter()
            .filter(|one| one["rogue"] == true)
            .filter_map(|one| one["id"].as_str().map(String::from))
            .collect();
        found.sort();
        let before = keep::Keep::on(conn)
            .note_get(Self::SEEN, "all")
            .ok()
            .flatten()
            .unwrap_or_default();
        keep::Keep::on(conn)
            .note_put(Self::SEEN, "all", &found.join(","))
            .or_log("rogue seen note");
        let shown: Vec<&String> = found
            .iter()
            .filter(|id| before.split(',').any(|seen| seen == id.as_str()))
            .collect();
        if shown.is_empty() {
            prw_errors::Record::recovered(state_dir, Self::SOURCE);
            return;
        }
        let names = shown.iter().map(|id| id.as_str()).collect::<Vec<_>>();
        let plural = if names.len() == 1 { "" } else { "s" };
        let mut error = Report::new(
            Self::SOURCE,
            "warning",
            &format!(
                "{} rogue session{plural}: {}",
                names.len(),
                names.join("; ")
            ),
        );
        error.fix_hint =
            Some("Sessions (beside Activity) shows each as a red row: End it closes it.".into());
        error.send(state_dir);
    }
}

#[cfg(test)]
#[path = "tests/rogue.rs"]
mod tests;
