//! The app's own move of a PR to Your call, after one read of the world: its sessions, its folder and GitHub. When they
//! say another state, the PR goes there; when its owner session lives, it stays and the session's own report decides;
//! else it goes to Your call and the reason ends with what the read found. A move by your press or by a session's own
//! report reads nothing. One line in the actions log says what the read found; the caller logs its own cause.
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::table::{TableDef, Who};
use prw_core::wire::{usage, Failure};
use prw_pr::engine::{Answer, Ctx};
use prw_pr::event::PrEvent;
use prw_pr::fact::{Fact, CALLED_FOR};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;

use crate::world::WorldOf;

/// A PR the app is about to put in Your call: its job, the outcome word of that job and why. With no job (the watch's
/// move, a key no job holds) the PR goes through the door as the app's own move, refused when the table has no row
/// for it. The reason's first words
/// stay first, since the cards match its start.
pub struct YourCall<'a> {
    pub key: &'a str,
    pub job: &'a str,
    pub word: &'a str,
    pub because: &'a str,
    /// Whether the read may send the PR to another state. A refused push says what git did, and another state
    /// would push into the same refusal again, so it stays in Your call with the read's words added.
    pub moves: bool,
}

impl YourCall<'_> {
    /// The state the read sends the PR to: another state only when the caller lets it move.
    fn target(&self, read: Option<Pr>) -> Option<Pr> {
        read.map(|state| if self.moves { state } else { Pr::YourCall })
    }

    /// Why a PR moved to another state: the caller's cause first, then what the read found.
    fn moved_because(&self, words: &str) -> String {
        format!("{}; read before Your call: {words}", self.because)
    }

    /// Whether the table lets the app move a PR from `from` to Your call.
    fn has_a_row(table: &TableDef, from: &str) -> bool {
        PrEvent::between(table, from, Pr::YourCall.id(), Who::App).is_some()
    }

    /// A move with no job goes through the door as the app's own, and the door parks a move the table has no row for.
    /// So a state with no row to Your call for the app refuses it here, and the PR stays where it is.
    fn refused_unless_a_row(&self, ctx: &Ctx, pr: &PullRequest) -> Result<(), Failure> {
        if Self::has_a_row(ctx.table()?, pr.id()) {
            return Ok(());
        }
        Err(usage(format!(
            "{} has no way to Your call",
            ctx.word(pr.id())
        )))
    }

    /// Keeps the fact the app's own read sent the PR to Your call for, when it is one GitHub's answer can take back
    /// (a conflict, Behind main, a red check): the card then leaves once two checks show it gone.
    pub fn note_the_fact(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let fact = Fact::first(&ctx.picture(key)?);
        if matches!(fact, Fact::Conflicts | Fact::Behind | Fact::ChecksRed) {
            let since = PullRequest::load(ctx, key)?.kept().since;
            fact.note(ctx.conn, CALLED_FOR, key, since)?;
        }
        Ok(())
    }

    pub fn send(&self, ctx: &mut Ctx) -> Result<Answer, Failure> {
        let pr = PullRequest::load(ctx, self.key)?;
        let pr_key: PrKey = self.key.parse()?;
        let owner = ctx
            .table()?
            .state(pr.id())
            .and_then(|def| def.owner.session());
        let world = WorldOf(&pr_key).read(ctx, owner, pr.kept().since);
        let found = world.before_your_call(&pr, ctx)?;
        let words = &found.words;
        let (answer, then) = match self.target(found.to) {
            Some(Pr::YourCall) => {
                let because = format!("{}; the read found: {words}", self.because);
                let answer = if self.job.is_empty() {
                    self.refused_unless_a_row(ctx, &pr)?;
                    let mut moved = pr.enter(ctx, Pr::YourCall, Who::App, &because)?;
                    PullRequest::take_waiting(ctx, self.key, &mut moved)?;
                    Self::note_the_fact(ctx, self.key)?;
                    moved
                } else {
                    PullRequest::done_because(ctx, self.key, self.word, self.job, Some(&because))?
                };
                (answer, "your call".to_string())
            }
            Some(other) => {
                let why = self.moved_because(words);
                let mut answer = pr.enter(ctx, other, Who::App, &why)?;
                PullRequest::take_waiting(ctx, self.key, &mut answer)?;
                (answer, format!("moved to {}", ctx.word(other.id())))
            }
            None => {
                let mut answer = Answer::new(self.key, pr.id());
                answer.why = "its owner session lives".into();
                (answer, "its owner session lives".to_string())
            }
        };
        log::action(&format!(
            "{}: read before Your call: {words}, {then}",
            self.key
        ));
        Ok(answer)
    }
}

#[cfg(test)]
#[path = "tests/yourcall.rs"]
mod tests;
