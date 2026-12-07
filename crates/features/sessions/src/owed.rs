use prw_core::session::Kind;
use prw_core::table::Owner;
use prw_pr::engine::{PASS, PASS_SESSION, PASS_SHORT, PR, REVIEW_END, REVIEW_MOVES};
use prw_pr::items::ITEM;
use prw_pr::picture::Picture;
use prw_store::door::{self, Kept};
use prw_store::keep;
use prw_store::pass::PRIVATE;
use prw_store::store::Connection;
use prw_types::uncounted;
use serde_json::Value;

use crate::keepgoing::Nudges;
use crate::record::Record;

const BEFORE: &str = "start-pass, the review's steps and end-pass";
const WORK: [&str; 6] = [
    "locking",
    "reading the ticket",
    "reading the code",
    "looking for problems",
    "posting comments",
    "posting the verdict",
];

pub struct Owed<'a> {
    session: &'a Record,
}

impl<'a> Owed<'a> {
    pub fn of(session: &'a Record) -> Owed<'a> {
        Owed { session }
    }

    pub fn items(&self, conn: &Connection) -> Option<String> {
        let session = self.session;
        if session.line.for_a_person() || session.done_since(conn).unwrap_or(false) {
            return None;
        }
        match session.kind {
            Kind::Review => self.by_review(conn),
            Kind::Plan | Kind::Build | Kind::Local => self.by_ticket(conn),
            Kind::Fix => self.by_fix(conn),
            Kind::Conflict | Kind::Check => self.by_job(conn),
            Kind::Chat | Kind::Watch | Kind::Mine => None,
        }
    }

    pub fn pass(conn: &Connection, session: &Record) -> Option<Kept> {
        let kept = door::Kept::read(conn, PASS, &session.pr).ok().flatten()?;
        let mine = keep::Keep::on(conn)
            .note_get(PASS_SESSION, &session.pr)
            .ok()
            .flatten()
            .is_some_and(|id| id == session.id.as_str());
        mine.then_some(kept)
    }

    pub fn over_for(conn: &Connection, session: &Record, now: i64) -> Option<i64> {
        if session.kind != Kind::Review {
            return None;
        }
        let kept = Self::pass(conn, session).filter(|kept| kept.state == "ended")?;
        Some(uncounted::awake(kept.since, now))
    }

    fn picture(conn: &Connection, pr: &str) -> Option<Picture> {
        let facts = keep::Keep::on(conn).picture(PR, pr).ok().flatten()?;
        serde_json::from_str(&facts).ok()
    }

    fn by_job(&self, conn: &Connection) -> Option<String> {
        let ended = Self::pass(conn, self.session).is_some_and(|kept| kept.state != "running");
        (!ended).then(|| "the job PR Watch gave you".into())
    }

    fn by_ticket(&self, conn: &Connection) -> Option<String> {
        let key = self.session.key.to_string();
        let asked = door::Kept::read(conn, "question", &key)
            .ok()
            .flatten()
            .is_some_and(|kept| kept.state == "asked");
        let step = door::Kept::read(conn, "step", &key).ok().flatten()?;
        Nudges::ticket_items(self.session.kind, &step.state)
            .filter(|_| !asked)
            .map(String::from)
    }

    fn by_review(&self, conn: &Connection) -> Option<String> {
        let key = &self.session.pr;
        Self::pass(conn, self.session).filter(|kept| kept.state == "running")?;
        let ending = keep::Keep::on(conn)
            .note_get(REVIEW_END, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .is_some_and(|end| matches!(end["state"].as_str(), Some("pending" | "failed")));
        if ending
            || keep::Keep::on(conn)
                .note_get(PASS_SHORT, key)
                .ok()
                .flatten()
                .is_some()
        {
            return None;
        }
        let moves: Vec<(usize, i64)> = keep::Keep::on(conn)
            .note_get(REVIEW_MOVES, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let Some((step, _)) = moves.last() else {
            return Some(BEFORE.into());
        };
        let private = Self::picture(conn, key).is_some_and(|picture| picture.mine);
        let skipped = |number: &usize| private && PRIVATE.iter().any(|(skip, _)| skip == number);
        let mut left: Vec<&str> = (*step..=WORK.len())
            .filter(|number| !skipped(number))
            .map(|number| WORK[number - 1])
            .collect();
        left.push(if private { "self-end" } else { "end-pass" });
        Some(left.join(", "))
    }

    fn by_fix(&self, conn: &Connection) -> Option<String> {
        let pr = &self.session.pr;
        let table = prw_pr::item::table();
        let mut owed = Vec::new();
        for (item, _) in keep::Keep::on(conn).items_of(pr).unwrap_or_default() {
            let kept = door::Kept::read(conn, ITEM, &format!("{pr}/{item}"));
            let state = kept
                .ok()
                .flatten()
                .and_then(|kept| table.state(&kept.state).copied())
                .filter(|state| state.owner == Owner::Session(Kind::Fix));
            if let Some(state) = state {
                owed.push(format!("{item} ({})", state.word));
            }
        }
        let picture = Self::picture(conn, pr);
        let threads = picture.iter().flat_map(|picture| &picture.threads);
        owed.extend(
            threads
                .filter(|thread| thread.open())
                .map(|thread| format!("{} (comment)", thread.id)),
        );
        (!owed.is_empty()).then(|| owed.join(", "))
    }
}

#[cfg(test)]
#[path = "tests/owed.rs"]
mod tests;
