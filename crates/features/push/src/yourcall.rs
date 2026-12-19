use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::table::{TableDef, Who};
use prw_pr::call::READ_FOUND;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::event::PrEvent;
use prw_pr::fact::{Fact, CALLED_FOR};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::checkouts::Checkouts;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;

use crate::world::WorldOf;

pub struct YourCall<'a> {
    pub key: &'a str,
    pub job: &'a str,
    pub word: &'a str,
    pub because: &'a str,
    pub moves: bool,
}

impl YourCall<'_> {
    #[cfg(test)]
    fn target(&self, read: Option<Pr>) -> Option<Pr> {
        Self::target_of(self.moves, read)
    }

    fn target_of(moves: bool, read: Option<Pr>) -> Option<Pr> {
        read.map(|state| if moves { state } else { Pr::YourCall })
    }

    #[cfg(test)]
    fn moved_because(&self, words: &str) -> String {
        Self::moved_because_of(self.because, words)
    }

    fn moved_because_of(because: &str, words: &str) -> String {
        format!("{because}; read before Your call: {words}")
    }

    fn has_a_row(table: &TableDef, from: &str) -> bool {
        PrEvent::between(table, from, Pr::YourCall.id(), Who::App).is_some()
    }

    fn refused_unless_a_row(ctx: &Ctx, pr: &PullRequest) -> Result<(), Failure> {
        if Self::has_a_row(ctx.table()?, pr.id()) {
            return Ok(());
        }
        Err(usage(format!(
            "{} has no way to Your call",
            ctx.word(pr.id())
        )))
    }

    pub fn note_the_fact(ctx: &mut Ctx, key: &str, unsaved: bool) -> Result<(), Failure> {
        let fact = Fact::first(&ctx.picture(key)?);
        let of_github = matches!(fact, Fact::Conflicts | Fact::Behind | Fact::ChecksRed);
        if of_github || fact == Fact::Findings && !unsaved {
            let since = PullRequest::load(ctx, key)?.kept().since;
            fact.note(ctx.conn, CALLED_FOR, key, since)?;
        }
        Ok(())
    }

    pub fn send(
        &self,
        ctx: &mut Ctx,
        git: &dyn Git,
        branches: &dyn GitHost,
    ) -> Result<Answer, Failure> {
        self.send_in(&DirectCtx::on(ctx), git, branches)
    }

    pub fn send_in(
        &self,
        lane: &impl CtxLane,
        git: &dyn Git,
        branches: &dyn GitHost,
    ) -> Result<Answer, Failure> {
        let key = self.key;
        let (since, version, owner, state_dir) = lane.read(|ctx| {
            let pr = PullRequest::load(ctx, key)?;
            let owner = ctx
                .table()?
                .state(pr.id())
                .and_then(|def| def.owner.session());
            Ok::<_, Failure>((pr.kept().since, pr.version(), owner, ctx.state_dir.clone()))
        })??;
        let pr_key: PrKey = key.parse()?;
        let world = WorldOf {
            pr: &pr_key,
            git,
            checkouts: Checkouts::new(&state_dir, git, branches),
        }
        .read_in(lane, owner, since)?;
        let (key_s, job_s, word_s, because_s, moves) = (
            key.to_string(),
            self.job.to_string(),
            self.word.to_string(),
            self.because.to_string(),
            self.moves,
        );
        let (answer, words, then) = lane.write(move |ctx| {
            PullRequest::assert_version(ctx, &key_s, version)?;
            let pr = PullRequest::load(ctx, &key_s)?;
            let found = world.before_your_call(&pr, ctx)?;
            let words = found.words;
            let target = Self::target_of(moves, found.to);
            let (answer, then) = match target {
                Some(Pr::YourCall) => {
                    let because = format!("{because_s}{READ_FOUND}{words}");
                    let answer = if job_s.is_empty() {
                        Self::refused_unless_a_row(ctx, &pr)?;
                        let mut moved = pr.enter(ctx, Pr::YourCall, Who::App, &because)?;
                        PullRequest::take_waiting(ctx, &key_s, &mut moved)?;
                        Self::note_the_fact(ctx, &key_s, world.unsaved > 0)?;
                        moved
                    } else {
                        PullRequest::done_because(ctx, &key_s, &word_s, &job_s, Some(&because))?
                    };
                    (answer, "your call".to_string())
                }
                Some(other) => {
                    let why = Self::moved_because_of(&because_s, &words);
                    let mut answer = pr.enter(ctx, other, Who::App, &why)?;
                    PullRequest::take_waiting(ctx, &key_s, &mut answer)?;
                    (answer, format!("moved to {}", ctx.word(other.id())))
                }
                None => {
                    let mut answer = Answer::new(&key_s, pr.id());
                    answer.why = "its owner session lives".into();
                    (answer, "its owner session lives".to_string())
                }
            };
            Ok::<_, Failure>((answer, words, then))
        })??;
        log::action(&format!("{key}: read before Your call: {words}, {then}"));
        Ok(answer)
    }
}

#[cfg(test)]
#[path = "tests/yourcall.rs"]
mod tests;
