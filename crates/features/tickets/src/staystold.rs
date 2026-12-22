use std::collections::HashSet;

use prw_core::log::OrLog;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::statedir::TicketWorktree;

const NOTE: &str = "ticket-stays";

pub(crate) struct StaysTold;

impl StaysTold {
    fn name(place: &TicketWorktree) -> String {
        format!("{}/{}", place.key, place.repo)
    }

    pub(crate) fn first(conn: &Db, place: &TicketWorktree, line: String) -> Option<String> {
        let told = Keep::on(conn).note_claim(NOTE, &Self::name(place), &line);
        (!matches!(told, Ok(None))).then_some(line)
    }

    pub(crate) fn forget_gone(conn: &Db, standing: &[TicketWorktree]) {
        let standing: HashSet<String> = standing.iter().map(Self::name).collect();
        let kept = Keep::on(conn).notes(NOTE).unwrap_or_default();
        for (name, _) in kept.iter().filter(|(name, _)| !standing.contains(name)) {
            Keep::on(conn)
                .note_del(NOTE, name)
                .or_log("forget a checkout that stayed");
        }
    }
}
