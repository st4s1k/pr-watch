//! A report a private review files (`prw report`) reaches the PR's story's session only, in one line: "<KEY> review of
//! #<n> reported: <its text> (record <id>)". Nothing further up gets it: the story's session passes on what is PR
//! Watch's. A report from any other session (a public review, a session of yours) or a terminal, or from a review of a
//! PR whose story has no session, stays a record only. The send is said in the action log; one that failed is a
//! warning in Errors.
//!
//! Why (the maintainer, 2026-10-16 and 2026-10-19): a review finds issues the story's session must hear, and it is a
//! hierarchy, so the report stops at the story's session.

use prw_core::keep;
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_errors::Report;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::record::{self, Record};
use prw_sessions::tell;

/// The PR of yours that the review session `session` reads.
struct Reviewed {
    ticket: String,
    number: String,
    /// Named in the line: the ticket, else the repo.
    story: String,
}

impl Reviewed {
    fn of(conn: &Connection, session: &str) -> Option<Self> {
        let review: Record = record::get(conn, session).ok()??;
        if review.kind != Kind::Review {
            return None;
        }
        let picture: Picture =
            serde_json::from_str(&keep::picture(conn, PR, &review.pr).ok()??).ok()?;
        let pr: PrKey = review.pr.parse().ok()?;
        picture.mine.then(|| Self {
            story: if picture.ticket.is_empty() {
                pr.repo().to_string()
            } else {
                picture.ticket.clone()
            },
            ticket: picture.ticket,
            number: pr.number().to_string(),
        })
    }
}

/// A review's report, told to the session of its story.
pub struct Reported;

impl Reported {
    fn failed(state_dir: &StateDir, id: &str, session: &str, why: &str) {
        let mut error = Report::new(
            "report",
            "warning",
            &format!("a review's report (record {id}) was not told to {session}: {why}"),
        );
        error.fix_hint = Some("The report stays in Errors; copy it to the session by hand.".into());
        prw_errors::report(state_dir, &error);
    }

    /// The report (record `id`, its `text`) filed by the session `reporter`, told to its story's session when `reporter` is
    /// a private review: the name of the session told, if one was.
    pub fn told(
        state_dir: &StateDir,
        conn: &Connection,
        reporter: &str,
        (id, text): (&str, &str),
    ) -> Option<String> {
        let review = Reviewed::of(conn, reporter)?;
        let session = record::story_of(conn, &review.ticket).ok()??;
        let said = format!(
            "{} review of #{} reported: {} (record {id})",
            review.story,
            review.number,
            text.trim()
        );
        match tell::send(state_dir, &session, &said) {
            Ok(()) => {
                log::action(&format!(
                    "{}: review of #{} reported (record {id}): told {}",
                    review.story, review.number, session.id
                ));
                Some(session.id)
            }
            Err(why) => {
                Self::failed(state_dir, id, &session.id, &why.to_string());
                None
            }
        }
    }
}
