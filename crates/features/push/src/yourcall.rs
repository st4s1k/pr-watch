//! The app's own move of a PR to Your call, after one read of the world: its sessions, its folder and GitHub. When they
//! say another state, the PR goes there; when its owner session lives, it stays and the session's own report decides;
//! else it goes to Your call and the reason ends with what the read found. A move by your press or by a session's own
//! report reads nothing. One line in the actions log says what the read found; the caller logs its own cause.
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;

use crate::world::WorldOf;

/// A PR the app is about to put in Your call: its job, the outcome word of that job and why. The reason's first words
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
                let answer =
                    PullRequest::done_because(ctx, self.key, self.word, self.job, Some(&because))?;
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
