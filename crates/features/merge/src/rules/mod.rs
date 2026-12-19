pub mod ask;
pub mod checks;
pub mod merge;

use prw_core::table::{TableDef, Who};
use prw_pr::engine::PR;
use prw_pr::event::PrEvent;
use prw_pr::jobs::Job;
use prw_pr::pr::Pr;
use prw_store::decision::{Change, Decision, Move};

pub(crate) fn retry_move(
    key: &str,
    from: Pr,
    to: Pr,
    fallback: PrEvent,
    why: &str,
    version: i64,
    table: &TableDef,
) -> Decision<()> {
    let event = PrEvent::between(table, from.id(), to.id(), Who::You).unwrap_or(fallback);
    Decision {
        changes: vec![Change::Move(Move {
            tbl: PR,
            key: key.into(),
            event: event.as_str(),
            by: Who::You,
            why: why.into(),
            job_kind: Job::kind_in(to),
            read: version,
        })],
        actions: Vec::new(),
    }
}
