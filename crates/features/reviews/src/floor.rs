use prw_core::githost::{HostComment, HostReview, ReviewEvent};
use prw_types::footer::Footer;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Floor {
    pub reviews: Option<u64>,
    pub notes: Option<u64>,
}

impl Floor {
    pub(crate) fn kept(
        self,
        reviews: Option<&[HostReview]>,
        notes: Option<&[HostComment]>,
        me: &str,
    ) -> Floor {
        let mine = |by: &Option<String>| Self::mine(by.as_deref(), me);
        Floor {
            reviews: self.reviews.or_else(|| {
                reviews
                    .map(|all| Self::top(all.iter().filter(|one| mine(&one.by)).map(|one| one.id)))
            }),
            notes: self.notes.or_else(|| {
                notes.map(|all| Self::top(all.iter().filter(|one| mine(&one.by)).map(|one| one.id)))
            }),
        }
    }

    fn top(ids: impl Iterator<Item = u64>) -> u64 {
        ids.max().unwrap_or(0)
    }

    pub(crate) fn review(
        &self,
        reviews: &[HostReview],
        me: &str,
        head: &str,
        event: ReviewEvent,
        body: &str,
    ) -> Option<String> {
        let alike = self.alike(reviews, me, head, event, body);
        Self::newest(alike.iter().map(|one| one.id))
    }

    pub(crate) fn alike<'r>(
        &self,
        reviews: &'r [HostReview],
        me: &str,
        head: &str,
        event: ReviewEvent,
        body: &str,
    ) -> Vec<&'r HostReview> {
        let Some(floor) = self.reviews else {
            return Vec::new();
        };
        let sent = Self::sent(body);
        let same = |one: &HostReview| match event {
            ReviewEvent::Approve => one.state == "APPROVED",
            ReviewEvent::Comment | ReviewEvent::RequestChanges => {
                one.state == "COMMENTED" && one.body.trim() == sent
            }
        };
        reviews
            .iter()
            .filter(|one| Self::mine(one.by.as_deref(), me) && one.id > floor)
            .filter(|one| one.commit == head && same(one))
            .collect()
    }

    pub(crate) fn note(&self, notes: &[HostComment], me: &str, body: &str) -> Option<String> {
        let floor = self.notes?;
        let sent = Footer::Short.add(body);
        Self::newest(
            notes
                .iter()
                .filter(|one| Self::mine(one.by.as_deref(), me) && one.id > floor)
                .filter(|one| one.body.trim() == sent.trim())
                .map(|one| one.id),
        )
    }

    fn mine(by: Option<&str>, me: &str) -> bool {
        by.is_some_and(|by| by.eq_ignore_ascii_case(me))
    }

    fn sent(body: &str) -> String {
        if body.is_empty() {
            String::new()
        } else {
            Footer::Short.add(body).trim().to_string()
        }
    }

    fn newest(ids: impl Iterator<Item = u64>) -> Option<String> {
        ids.max().map(|id| id.to_string())
    }
}

#[cfg(test)]
#[path = "tests/floor.rs"]
mod tests;
