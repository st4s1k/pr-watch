use prw_answers::reviewnote::QueuedNote;
use prw_types::clock;

pub(crate) trait Orderable {
    fn queued_note(&self) -> Option<&QueuedNote>;
    fn line_count(&self) -> i64;
}

pub(crate) struct QueueOrder;

impl QueueOrder {
    pub(crate) fn of<'a, T: Orderable>(prs: &[&'a T]) -> Vec<&'a T> {
        let mut sorted = prs.to_vec();
        if Self::placed(prs) {
            sorted.sort_by_key(|pr| pr.queued_note().and_then(|q| q.order).unwrap_or(i64::MAX));
        } else {
            sorted.sort_by_key(|pr| Self::rank(*pr));
        }
        sorted
    }

    pub(crate) fn placed<T: Orderable>(prs: &[&T]) -> bool {
        prs.iter()
            .any(|pr| pr.queued_note().and_then(|q| q.order).is_some())
    }

    fn rank<T: Orderable>(pr: &T) -> (u8, i64, i64) {
        let Some(queued) = pr.queued_note() else {
            return (2, 0, pr.line_count());
        };
        if let Some(place) = queued.place.filter(|place| *place != 0) {
            (0, place, 0)
        } else if let Some(until) = queued
            .quiet_until
            .as_deref()
            .filter(|until| !until.is_empty())
        {
            (1, clock::parse(until).unwrap_or(0), 0)
        } else {
            (2, i64::from(queued.wait.retried), pr.line_count())
        }
    }
}
