use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_errors::Report;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_sessions::wait::Wait;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

const UNTOLD: &str = "report-untold";
const UNREAD: &str = "report-unread";

struct Reviewed {
    ticket: Option<prw_types::TicketKey>,
    number: prw_types::PrNumber,
    story: String,
}

impl Reviewed {
    fn of(conn: &Db, session: &str) -> Result<Option<Self>, prw_sessions::Error> {
        let Ok(sid) = session.parse() else {
            return Ok(None);
        };
        let Some(review) = Record::get(conn, &sid)?.filter(|review| review.kind == Kind::Review)
        else {
            return Ok(None);
        };
        let Some(facts) = keep::Keep::on(conn).picture(PR, &review.pr)? else {
            return Ok(None);
        };
        Ok(Self::on(&review.pr, &facts))
    }

    fn on(key: &str, facts: &str) -> Option<Self> {
        let picture: Picture = serde_json::from_str(facts).ok()?;
        let pr: PrKey = key.parse().ok()?;
        picture.mine.then(|| Self {
            story: picture
                .ticket
                .as_ref()
                .map_or_else(|| pr.repo().to_string(), ToString::to_string),
            ticket: picture.ticket,
            number: pr.number(),
        })
    }
}

pub struct Reported<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
}

impl<'a> Reported<'a> {
    pub fn of(state_dir: &'a StateDir, sessions: &'a dyn Sessions) -> Self {
        Self {
            state_dir,
            sessions,
        }
    }

    fn failed(&self, id: &str, session: &str, why: &str) {
        let mut error = Report::new(
            "report",
            "warning",
            &format!("a review's report (record {id}) was not told to {session}: {why}"),
        );
        error.fix_hint = Some("The report stays in Errors; copy it to the session by hand.".into());
        error.send(self.state_dir);
    }

    pub fn waits(conn: &Db, id: &str) -> Option<Wait> {
        let held = keep::Keep::on(conn).note_get(UNTOLD, id).ok().flatten()?;
        match Self::hearer(conn, &held) {
            Ok(session) => session?.waits(),
            Err(_) => Some(Wait::Unread),
        }
    }

    fn hearer(conn: &Db, held: &str) -> Result<Option<Record>, prw_sessions::Error> {
        let Some(ticket) = held
            .split_once('\n')
            .and_then(|(ticket, _)| ticket.parse().ok())
        else {
            return Ok(None);
        };
        Ok(Record::story_of(conn, &ticket)?.filter(|session| session.state != "ended"))
    }

    pub fn sweep(&self, conn: &Db) {
        for (id, unread) in keep::Keep::on(conn).notes(UNREAD).unwrap_or_default() {
            let (reporter, text) = unread.split_once('\n').unwrap_or((&unread, ""));
            if self.tell(conn, reporter, &id, text).is_ok() {
                keep::Keep::on(conn)
                    .note_del(UNREAD, &id)
                    .or_log("unread report note");
            }
        }
        for (id, held) in keep::Keep::on(conn).notes(UNTOLD).unwrap_or_default() {
            let (_, said) = held.split_once('\n').unwrap_or(("", &held));
            let done = match Self::hearer(conn, &held) {
                Err(why) => {
                    log::action(&format!("report {id} waits, no session read: {why}"));
                    false
                }
                Ok(None) => true,
                Ok(Some(session)) => {
                    match Sender::new(self.state_dir, self.sessions).send(&session, said) {
                        Ok(Sent::NotNow(_)) => false,
                        Ok(Sent::Typed) => {
                            log::action(&format!("{}: report {id} told", session.id));
                            true
                        }
                        Err(why) => {
                            self.failed(&id, session.id.as_str(), &why.to_string());
                            true
                        }
                    }
                }
            };
            if done {
                keep::Keep::on(conn)
                    .note_del(UNTOLD, &id)
                    .or_log("untold report note");
            }
        }
    }

    pub fn told(&self, conn: &Db, reporter: &str, id: &str, text: &str) -> Option<String> {
        self.tell(conn, reporter, id, text).unwrap_or_else(|why| {
            log::action(&format!(
                "report {id} waits, its review or its story's session was not read: {why}"
            ));
            keep::Keep::on(conn)
                .note_put(UNREAD, id, &format!("{reporter}\n{text}"))
                .or_log("unread report note");
            None
        })
    }

    fn keep_untold(conn: &Db, id: &str, ticket: &prw_types::TicketKey, said: &str) {
        let held = format!("{ticket}\n{said}");
        keep::Keep::on(conn)
            .note_put(UNTOLD, id, &held)
            .or_log("untold report note");
    }

    fn tell(
        &self,
        conn: &Db,
        reporter: &str,
        id: &str,
        text: &str,
    ) -> Result<Option<String>, prw_sessions::Error> {
        let Some(review) = Reviewed::of(conn, reporter)? else {
            return Ok(None);
        };
        let Some(ticket) = review.ticket.as_ref() else {
            return Ok(None);
        };
        let Some(session) = Record::story_of(conn, ticket)? else {
            return Ok(None);
        };
        let said = format!(
            "{} review of #{} reported: {} (record {id})",
            review.story,
            review.number,
            text.trim()
        );
        Ok(
            match Sender::new(self.state_dir, self.sessions).send(&session, &said) {
                Ok(Sent::NotNow(_)) => {
                    Self::keep_untold(conn, id, ticket, &said);
                    None
                }
                Ok(Sent::Typed) => {
                    log::action(&format!(
                        "{}: review of #{} reported (record {id}): told {}",
                        review.story, review.number, session.id
                    ));
                    Some(session.id.to_string())
                }
                Err(why) if why.permission_denied() => {
                    Self::keep_untold(conn, id, ticket, &said);
                    log::action(&format!(
                        "{}: review of #{} reported (record {id}): kept for PR Watch ({why})",
                        review.story, review.number
                    ));
                    None
                }
                Err(why) => {
                    self.failed(id, session.id.as_str(), &why.to_string());
                    None
                }
            },
        )
    }
}

#[cfg(test)]
#[path = "tests/reported.rs"]
mod tests;
