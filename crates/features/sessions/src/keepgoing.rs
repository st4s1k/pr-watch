use prw_core::claude;
use prw_core::session::Kind;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

use crate::options::Job;

pub const LIMIT: u32 = 2;
pub const IDLE: i64 = 2 * 60;

pub const STANDING: &str = "A standing instruction from the user, the person you are working for. It is about how your turns end. A message \
with no tool call in it ends your turn, and the work stops there until you are asked to continue. The user has \
seen you end turns in four ways while work they asked for was still owed, and does not want any of them. One: a \
long summary of what was done that closes by announcing the next step and has no tool call, so the next thing \
never starts. Two: an offer to carry on with something unless the user would prefer otherwise, which stops to \
wait for an answer the user was not going to give. Three: a list of decisions for the user when, by your own \
account, none of them blocks the rest of the work. Four: deciding that this is a good place to report, because \
the turn has been long or a milestone is done. Status notes are welcome, and so are your recommendations on open \
decisions, but put them in the same message as your next tool call and carry on with whatever does not depend on \
the user's answer. If you notice yourself inviting the user to redirect you or offering to wait, delete it and do \
the next thing. The stops the user does want are the ones where nothing can move without them, or where the \
thing blocking you is deliberately protected from you. This does not override the need for confirmation on \
risky or destructive actions.";

pub struct Nudges<'a> {
    pub note: &'a str,
    pub key: &'a str,
}

impl Nudges<'_> {
    pub fn sent(&self, conn: &Db, began: i64) -> (u32, i64) {
        self.sent_checked(conn, began).unwrap_or((0, 0))
    }

    pub fn sent_checked(&self, conn: &Db, began: i64) -> Result<(u32, i64), Failure> {
        let kept = keep::Keep::on(conn).note_get(self.note, self.key)?;
        let mut parts = kept.as_deref().unwrap_or("").split(':');
        let mut number = || parts.next().and_then(|text| text.parse::<i64>().ok());
        Ok(match (number(), number(), number()) {
            (Some(was), Some(count), Some(at)) if was == began => {
                (u32::try_from(count).unwrap_or(LIMIT), at)
            }
            _ => (0, 0),
        })
    }

    pub fn ticket_items(kind: Kind, step: &str) -> Option<&'static str> {
        match step {
            "read" => Some("reading the ticket, the plan in plan.md, then the step planned"),
            "plan" => Some("the plan in plan.md, then the step planned"),
            "build" if kind != Kind::Plan => {
                Some("the change, a test per criterion, the tests, the PR")
            }
            "test" if kind != Kind::Plan => Some("the tests, then the PR"),
            _ => None,
        }
    }

    pub fn message(items: &str) -> String {
        format!("Your task still has open items: {items}. Continue with them. If one is blocked, say what is blocking it.")
    }

    pub fn opus_named(model: &str) -> bool {
        model.to_lowercase().contains("opus")
    }

    pub fn opus(named: &str) -> bool {
        if !named.is_empty() {
            return Nudges::opus_named(named);
        }
        let own = std::env::var("ANTHROPIC_MODEL")
            .ok()
            .filter(|model| !model.is_empty())
            .or_else(|| {
                let kept = claude::read_settings(&claude::settings_path()?).ok()?;
                kept["model"].as_str().map(String::from)
            })
            .unwrap_or_default();
        own.is_empty() || Nudges::opus_named(&own)
    }

    pub fn stands(job: &Job, model: &str) -> bool {
        !job.short
            && matches!(job.kind, Kind::Review | Kind::Plan | Kind::Build)
            && Nudges::opus(model)
    }
}

#[cfg(test)]
#[path = "tests/keepgoing.rs"]
mod tests;
