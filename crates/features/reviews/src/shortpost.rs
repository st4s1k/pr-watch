use prw_core::account::Account;
use prw_core::log;
use prw_core::prwrites::PrWrites;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PASS};
use prw_store::door;
use prw_store::keep;
use prw_store::pass::PassEvent;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::closes::Close;
use crate::hung::Hung;
use crate::pass::ReviewPass;
use crate::short::{Kind, Left, COMMENT};
use crate::view::View;

pub struct ShortPost<'a> {
    pub(crate) state_dir: &'a StateDir,
    account: Option<&'a dyn Account>,
    writes: Option<&'a dyn PrWrites>,
    close: &'a Close<'a>,
}

impl<'a> ShortPost<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        account: Option<&'a dyn Account>,
        writes: Option<&'a dyn PrWrites>,
        close: &'a Close<'a>,
    ) -> Self {
        Self {
            state_dir,
            account,
            writes,
            close,
        }
    }

    fn posts_as_you(&self, repo: &Repo) -> Option<&'a dyn PrWrites> {
        let account = self.account?;
        let login = prw_errors::Login {
            state_dir: self.state_dir,
            repo,
            account,
        };
        self.writes.filter(|_| login.confirmed())
    }

    pub(crate) fn replace(
        &self,
        kind: &Kind,
        ctx: &mut Ctx,
        repo: &Repo,
        pr: &PrKey,
        body: &str,
    ) -> Result<String, Failure> {
        let Some(writes) = self.posts_as_you(repo) else {
            return Err(refused(
                "not posted: gh does not post as you on this host".to_string(),
            ));
        };
        let key = pr.to_string();
        let at = format!("{}/{key}", kind.key);
        let earlier = keep::Keep::on(ctx.conn)
            .note_get(COMMENT, &at)?
            .map(|raw| Left::read(&raw));
        let run = door::Kept::read(ctx.conn, PASS, &key)?.map_or(0, |kept| kept.since);
        if let Some(left) = earlier.as_ref().filter(|left| left.is_of(run)) {
            let said = format!("{key}: the {} is already posted ({})", kind.noun, left.id);
            return Ok(format!("{said}\n"));
        }
        let id = writes
            .note(repo, pr.number(), body)
            .landed()
            .map_err(|why| refused(format!("not posted: {why}")))?;
        keep::Keep::on(ctx.conn).note_put(
            COMMENT,
            &at,
            &Left {
                id: id.clone(),
                run,
            }
            .text(),
        )?;
        let mut said = format!("{key}: the {} posted as one PR comment ({id})", kind.noun);
        if let Some(old) = earlier {
            match writes.delete_comment(repo, &old.id).landed() {
                Ok(_) => said.push_str(", the earlier one deleted"),
                Err(why) => log::action(&format!(
                    "{key}: the earlier {} comment was not deleted: {why}",
                    kind.noun
                )),
            }
        }
        log::action(&said);
        Ok(format!("{said}\n"))
    }

    pub(crate) fn finish(&self, ctx: &mut Ctx, key: &str, session: &str) -> Result<(), Failure> {
        let pass = ReviewPass::of(key);
        if pass.state(ctx)?.as_deref() != Some("running") {
            return Ok(());
        }
        let head = Hung::ended_head(ctx, key)?;
        pass.advance(ctx, PassEvent::Done, Who::Session(session))?;
        pass.ended_on(ctx, &head)?;
        View::write(ctx, self.state_dir, self.close)
    }
}

#[cfg(test)]
#[path = "tests/shortpost.rs"]
mod tests;
