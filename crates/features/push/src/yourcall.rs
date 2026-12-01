use prw_core::checkouts::Checkouts;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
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

pub struct YourCall<'a> {
    pub key: &'a str,
    pub job: &'a str,
    pub word: &'a str,
    pub because: &'a str,
    pub moves: bool,
}

impl YourCall<'_> {
    fn target(&self, read: Option<Pr>) -> Option<Pr> {
        read.map(|state| if self.moves { state } else { Pr::YourCall })
    }

    fn moved_because(&self, words: &str) -> String {
        format!("{}; read before Your call: {words}", self.because)
    }

    fn has_a_row(table: &TableDef, from: &str) -> bool {
        PrEvent::between(table, from, Pr::YourCall.id(), Who::App).is_some()
    }

    fn refused_unless_a_row(&self, ctx: &Ctx, pr: &PullRequest) -> Result<(), Failure> {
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

    pub fn send(&self, ctx: &mut Ctx) -> Result<Answer, Failure> {
        let pr = PullRequest::load(ctx, self.key)?;
        let pr_key: PrKey = self.key.parse()?;
        let owner = ctx
            .table()?
            .state(pr.id())
            .and_then(|def| def.owner.session());
        let git = GitCli::find().map_err(usage)?;
        let github = Github::find().map_err(usage)?;
        let world = WorldOf {
            pr: &pr_key,
            git: &git,
            checkouts: Checkouts::new(ctx.state_dir, &git, &github),
        }
        .read(ctx, owner, pr.kept().since);
        let found = world.before_your_call(&pr, ctx)?;
        let words = &found.words;
        let (answer, then) = match self.target(found.to) {
            Some(Pr::YourCall) => {
                let because = format!("{}; the read found: {words}", self.because);
                let answer = if self.job.is_empty() {
                    self.refused_unless_a_row(ctx, &pr)?;
                    let mut moved = pr.enter(ctx, Pr::YourCall, Who::App, &because)?;
                    PullRequest::take_waiting(ctx, self.key, &mut moved)?;
                    Self::note_the_fact(ctx, self.key, world.unsaved > 0)?;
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
