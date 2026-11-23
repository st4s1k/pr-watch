//! The order PRs wait for their review in: the order the passes start, which the Queued band and the Review queue list
//! them in. The page works the same out in `lineEntries` of `dashboard/index.html`; the window only draws what is here.
use prw_core::clock;
use serde_json::Value;

use crate::mineentry::truthy;

/// The waiting order of PRs.
pub(crate) struct QueueOrder;

impl QueueOrder {
    /// `prs` in the order their reviews start. When any has a `queued.order` that is your order and all of it counts, a PR
    /// with none last. Otherwise the ones that may start now go first, by their place; then the ones that wait for their
    /// author, soonest first; then the rest, a retry after the others and the smaller first. A tie keeps the order given.
    pub(crate) fn of<'a>(prs: &[&'a Value]) -> Vec<&'a Value> {
        let mut sorted = prs.to_vec();
        if Self::placed(prs) {
            sorted.sort_by_key(|pr| pr["queued"]["order"].as_i64().unwrap_or(i64::MAX));
        } else {
            sorted.sort_by_key(|pr| Self::rank(pr));
        }
        sorted
    }

    /// Any of `prs` has your order: a `queued.order`, which the server gives all of them or none.
    pub(crate) fn placed(prs: &[&Value]) -> bool {
        prs.iter().any(|pr| pr["queued"]["order"].is_number())
    }

    /// Where a PR stands when nobody ordered the queue: `(class, first, second)`, smaller first.
    fn rank(pr: &Value) -> (u8, i64, i64) {
        let queued = &pr["queued"];
        if let Some(place) = queued["place"].as_i64().filter(|place| *place != 0) {
            (0, place, 0)
        } else if let Some(until) = queued["quietUntil"]
            .as_str()
            .filter(|until| !until.is_empty())
        {
            (1, clock::parse(until).unwrap_or(0), 0)
        } else {
            (
                2,
                i64::from(truthy(&queued["retried"])),
                pr["lines"].as_i64().unwrap_or(0),
            )
        }
    }
}
