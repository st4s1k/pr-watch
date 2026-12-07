use prw_types::clock;
use serde_json::Value;

use crate::mineentry::truthy;

pub(crate) struct QueueOrder;

impl QueueOrder {
    pub(crate) fn of<'a>(prs: &[&'a Value]) -> Vec<&'a Value> {
        let mut sorted = prs.to_vec();
        if Self::placed(prs) {
            sorted.sort_by_key(|pr| pr["queued"]["order"].as_i64().unwrap_or(i64::MAX));
        } else {
            sorted.sort_by_key(|pr| Self::rank(pr));
        }
        sorted
    }

    pub(crate) fn placed(prs: &[&Value]) -> bool {
        prs.iter().any(|pr| pr["queued"]["order"].is_number())
    }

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
