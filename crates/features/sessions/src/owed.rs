//! What a fix session still owes on its PR, as the keep-going message names it: the items the item table gives the
//! fix session, and the teammates' comments that wait for an answer.
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_core::table::Owner;
use prw_core::{door, keep};
use prw_pr::engine::PR;
use prw_pr::items::ITEM;
use prw_pr::picture::Picture;

/// What is owed on one PR (its key).
pub struct Owed<'a> {
    pr: &'a str,
}

impl<'a> Owed<'a> {
    pub fn of(pr: &'a str) -> Owed<'a> {
        Owed { pr }
    }

    /// Each owed thing by its id, with its state; none when nothing waits for the fix session.
    pub fn by_fix(&self, conn: &Connection) -> Option<String> {
        let pr = self.pr;
        let table = prw_pr::item::table();
        let mut owed = Vec::new();
        for (item, _) in keep::items_of(conn, pr).unwrap_or_default() {
            let kept = door::read(conn, ITEM, &format!("{pr}/{item}"));
            let state = kept
                .ok()
                .flatten()
                .and_then(|kept| table.state(&kept.state).copied())
                .filter(|state| state.owner == Owner::Session(Kind::Fix));
            if let Some(state) = state {
                owed.push(format!("{item} ({})", state.word));
            }
        }
        let picture: Option<Picture> = keep::picture(conn, PR, pr)
            .ok()
            .flatten()
            .and_then(|facts| serde_json::from_str(&facts).ok());
        let threads = picture.iter().flat_map(|picture| &picture.threads);
        owed.extend(
            threads
                .filter(|thread| thread.open())
                .map(|thread| format!("{} (comment)", thread.id)),
        );
        (!owed.is_empty()).then(|| owed.join(", "))
    }
}
