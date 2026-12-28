use std::time::Duration;

use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PASS};
use prw_sessions::record::Record;
use prw_store::door;
use prw_store::keep::{self, LOOK_COMMENT};
use prw_store::pass::PassEvent;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::closes::Close;
use crate::floor::Floor;
use crate::hung::Hung;
use crate::pass::ReviewPass;
use crate::readback::ReadBack;
use crate::short::{Kind, Left};
use crate::view::View;

pub struct ShortPost<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) host: Option<&'a dyn GitHost>,
    pub(crate) pause: &'a dyn Fn(Duration),
    pub(crate) close: &'a Close<'a>,
}

impl<'a> ShortPost<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        host: Option<&'a dyn GitHost>,
        pause: &'a dyn Fn(Duration),
        close: &'a Close<'a>,
    ) -> Self {
        Self {
            state_dir,
            host,
            pause,
            close,
        }
    }

    fn posts_as_you(&self, repo: &Repo) -> Option<&'a dyn GitHost> {
        let host = self.host?;
        let login = prw_errors::Login {
            state_dir: self.state_dir,
            repo,
            account: host,
        };
        login.confirmed().then_some(host)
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
                "not posted: GitHub token does not post as you on this host".to_string(),
            ));
        };
        let key = pr.to_string();
        let at = kind.slot(&key);
        let earlier = keep::Keep::on(ctx.conn)
            .note_get(LOOK_COMMENT, &at)?
            .map(|raw| Left::read(&raw));
        let run = door::Kept::read(ctx.conn, PASS, &key)?.map_or(0, |kept| kept.since);
        if let Some(left) = earlier.as_ref().filter(|left| left.is_of(run)) {
            let said = format!("{key}: the {} is already posted ({})", kind.noun, left.id);
            return Ok(format!("{said}\n"));
        }
        let id = self.post(writes, repo, pr, earlier.as_ref(), body)?;
        keep::Keep::on(ctx.conn).note_put(
            LOOK_COMMENT,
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

    fn post(
        &self,
        writes: &dyn GitHost,
        repo: &Repo,
        pr: &PrKey,
        earlier: Option<&Left>,
        body: &str,
    ) -> Result<String, Failure> {
        let wrote = writes.note(repo, pr.number(), body);
        let found = || Self::found(writes, repo, pr, earlier, body);
        match ReadBack::settled(wrote, found, self.pause) {
            ReadBack::Landed(id) => Ok(id),
            ReadBack::Missing(why) => Err(refused(format!(
                "not posted: GitHub did not answer ({why}), and nothing of it is on the PR: \
                 posting again is safe"
            ))),
            ReadBack::Unread(why) => Err(refused(format!(
                "GitHub did not answer; check the PR before posting again ({why})"
            ))),
            ReadBack::Failed(why) => Err(refused(format!("not posted: {why}"))),
        }
    }

    fn found(
        writes: &dyn GitHost,
        repo: &Repo,
        pr: &PrKey,
        earlier: Option<&Left>,
        body: &str,
    ) -> Result<Option<String>, crate::Error> {
        let me = repo.me.as_ref().ok_or("GitHub did not say who you are")?;
        let notes = writes.conversation(repo, pr.number())?;
        let after = Floor {
            notes: Some(earlier.and_then(|left| left.id.parse().ok()).unwrap_or(0)),
            ..Floor::default()
        };
        Ok(after.note(&notes, me.as_str(), body))
    }

    pub(crate) fn finish(&self, ctx: &mut Ctx, key: &str, session: &str) -> Result<(), Failure> {
        let pass = ReviewPass::of(key);
        if pass.state(ctx)?.as_deref() != Some("running") {
            return Ok(());
        }
        let head = Hung::ended_head(ctx, key)?;
        pass.advance(ctx, PassEvent::Done, Who::Session(session))?;
        pass.ended_on(ctx, &head)?;
        if !session.is_empty() {
            let began = match session.parse() {
                Ok(id) => Record::get(ctx.conn, &id)
                    .map_err(refused)?
                    .map_or(ctx.now, |record| record.began),
                Err(_) => ctx.now,
            };
            keep::Keep::on(ctx.conn).put_done(key, session, "done", true, ctx.now.max(began))?;
        }
        View::write(ctx, self.state_dir, self.close)
    }
}

#[cfg(test)]
#[path = "tests/shortpost.rs"]
mod tests;
