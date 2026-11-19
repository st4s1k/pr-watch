//! What a session still owes, as the message "Your task still has open items" names it, for any kind and any model. The
//! one list: a fix session's items and the comments that wait for an answer, a plan or a build's ticket step, a review's
//! steps left, the job a conflict or check session was given. None when it owes nothing: its work was reported done, it
//! waits for a person (`prw now --waits`; a wait that names PR Watch is no wait), its ticket's question is asked, its
//! pass is a short one or its end is on its way.
use prw_core::door::{self, Kept};
use prw_core::pass::PRIVATE;
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_core::table::Owner;
use prw_core::{keep, uncounted};
use prw_pr::engine::{PASS, PASS_SESSION, PASS_SHORT, PR, REVIEW_END, REVIEW_MOVES};
use prw_pr::items::ITEM;
use prw_pr::picture::Picture;
use serde_json::Value;

use crate::keepgoing::Nudges;
use crate::record::Record;

/// A review's open items before its first step is on record.
const BEFORE: &str = "start-pass, the review's steps and end-pass";
/// What each of the six steps does, as the message says it.
const WORK: [&str; 6] = [
    "locking",
    "reading the ticket",
    "reading the code",
    "looking for problems",
    "posting comments",
    "posting the verdict",
];

/// What is owed by one session.
pub struct Owed<'a> {
    session: &'a Record,
}

impl<'a> Owed<'a> {
    pub fn of(session: &'a Record) -> Owed<'a> {
        Owed { session }
    }

    /// The items owed as the message says them; none when the session owes nothing.
    pub fn items(&self, conn: &Connection) -> Option<String> {
        let session = self.session;
        if session.line.for_a_person() || session.done_since(conn).unwrap_or(false) {
            return None;
        }
        match session.kind {
            Kind::Review => self.by_review(conn),
            Kind::Plan | Kind::Build => self.by_ticket(conn),
            Kind::Fix => self.by_fix(conn),
            Kind::Conflict | Kind::Check => self.by_job(conn),
            Kind::Chat | Kind::Watch | Kind::Mine => None,
        }
    }

    /// The pass of the session's PR when it is this session's own: its row in the pass table.
    pub fn pass(conn: &Connection, session: &Record) -> Option<Kept> {
        let kept = door::Kept::read(conn, PASS, &session.pr).ok().flatten()?;
        let mine = keep::Keep::on(conn)
            .note_get(PASS_SESSION, &session.pr)
            .ok()
            .flatten()
            .is_some_and(|id| id == session.id);
        mine.then_some(kept)
    }

    /// Awake seconds since a review's pass ended, for a review session whose own pass it was.
    pub fn over_for(conn: &Connection, session: &Record, now: i64) -> Option<i64> {
        if session.kind != Kind::Review {
            return None;
        }
        let kept = Self::pass(conn, session).filter(|kept| kept.state == "ended")?;
        Some(uncounted::awake(kept.since, now))
    }

    /// The PR's picture as kept; none when it is not there or not readable.
    fn picture(conn: &Connection, pr: &str) -> Option<Picture> {
        let facts = keep::Keep::on(conn).picture(PR, pr).ok().flatten()?;
        serde_json::from_str(&facts).ok()
    }

    /// The job PR Watch gave a conflict or check session: owed until its own short pass ends, or, with no pass of its own
    /// (a fix of your own PR's failing check), until `prw done`.
    fn by_job(&self, conn: &Connection) -> Option<String> {
        let ended = Self::pass(conn, self.session).is_some_and(|kept| kept.state != "running");
        (!ended).then(|| "the job PR Watch gave you".into())
    }

    /// A ticket's step leaves open the plan or the build; none while its question waits for an answer or the step waits
    /// for someone else.
    fn by_ticket(&self, conn: &Connection) -> Option<String> {
        let key = &self.session.key;
        let asked = door::Kept::read(conn, "question", key)
            .ok()
            .flatten()
            .is_some_and(|kept| kept.state == "asked");
        let step = door::Kept::read(conn, "step", key).ok().flatten()?;
        Nudges::ticket_items(&step.state)
            .filter(|_| !asked)
            .map(String::from)
    }

    /// The steps of the running pass from the one it is on to the last, then `end-pass` (`self-end` for a private
    /// review, which skips its own steps). None for a short pass, once end-pass is on its way, or when the pass is not
    /// this session's and running.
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

    /// Each owed thing by its id, with its state; none when nothing waits for the fix session.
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
