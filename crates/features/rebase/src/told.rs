use prw_core::log;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_sessions::listed::Listed;
use prw_sessions::once::Once;
use prw_sessions::owner::{Looked, Owner};
use prw_store::checkouts::Refused;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

use crate::rebases::Rebases;

#[derive(Clone, Copy)]
pub(crate) struct Holder<'a> {
    pub rebases: Rebases<'a>,
    pub looked: &'a Looked,
}

impl<'a> Holder<'a> {
    pub(crate) fn of(self, ctx: &Ctx, key: &str) -> Result<Option<Held<'a>>, Failure> {
        let Rebases { state_dir, git, .. } = self.rebases;
        let picture = ctx.picture(key)?;
        let owner = Owner::of(key, picture.ticket.as_ref(), &picture.branch, Some(git));
        let Some(claim) = owner.held_in(self.looked, ctx.conn, state_dir)? else {
            return Ok(None);
        };
        let session = owner.holder_in(self.looked, ctx.conn, state_dir);
        Ok(Some(Held {
            rebases: self.rebases,
            key: key.to_string(),
            picture,
            claim,
            session,
        }))
    }
}

pub(crate) struct Onto {
    pub(crate) base: String,
    pub(crate) stood_on: Option<String>,
}

pub(crate) enum News {
    Conflict { onto: Option<Onto> },
    Behind { since: String, onto: Option<Onto> },
}

pub(crate) enum Telling {
    Now,
    Before,
    NotTold,
}

pub(crate) struct Held<'a> {
    rebases: Rebases<'a>,
    key: String,
    pub picture: Picture,
    claim: String,
    session: Result<Option<Listed>, Failure>,
}

impl Held<'_> {
    pub(crate) fn leave_alone(&self, lane: &impl CtxLane, news: &News) -> Result<Telling, Failure> {
        let key = self.key.clone();
        lane.write(move |ctx| Refused::clear(ctx.conn, &key))?;
        let one = match &self.session {
            Ok(Some(one)) => one,
            Ok(None) => return Ok(Telling::NotTold),
            Err(why) => {
                log::action(&format!(
                    "{}: your session was not told: {}",
                    self.key, why.line
                ));
                return Ok(Telling::NotTold);
            }
        };
        match news {
            News::Conflict { onto } => self.conflict(lane, one, onto.as_ref()),
            News::Behind { .. } if one.waiting => Ok(Telling::NotTold),
            News::Behind { since, onto } => self.behind(lane, one, since, onto.as_ref()),
        }
    }

    pub(crate) fn conflict_id(&self) -> String {
        let tip = self
            .picture
            .tip
            .as_ref()
            .map_or(self.picture.base.as_str(), prw_types::CommitSha::as_str);
        format!("conflict-{tip}")
    }

    pub(crate) fn will_tell(&self, ctx: &Ctx, id: &str, behind: bool) -> bool {
        let Ok(Some(one)) = &self.session else {
            return false;
        };
        if one.socket.is_empty() || (behind && one.waiting) {
            return false;
        }
        Once::at(ctx.conn, &self.key, id).is_none()
    }

    pub(crate) fn log(&self) {
        log::action(&format!("{}: left alone: {}", self.key, self.claim));
    }

    fn how_to_rebase(&self, onto: Option<&Onto>) -> String {
        let base = onto.map_or(self.picture.base.as_str(), |one| one.base.as_str());
        let stood_on = onto.and_then(|one| one.stood_on.as_deref());
        let branch = &self.picture.branch;
        match stood_on {
            Some(old) => format!("Rebase `{branch}` with `git rebase --onto origin/{base} {old}`"),
            None => format!("Rebase `{branch}` onto origin/{base}"),
        }
    }

    fn conflict(
        &self,
        lane: &impl CtxLane,
        one: &Listed,
        onto: Option<&Onto>,
    ) -> Result<Telling, Failure> {
        let picture = &self.picture;
        let tip = picture
            .tip
            .as_ref()
            .map_or(picture.base.as_str(), prw_types::CommitSha::as_str);
        let key = &self.key;
        let (repo, number) = PrKey::parts_of(key);
        let base = &picture.base;
        let rebase = self.how_to_rebase(onto);
        let text = format!(
            "{key} conflicts with {base} at {tip}. Your session holds it, so PR Watch starts no rebase. {rebase}, \
             solve each file, run the tests, `git add` your fixes, then run `ticket-workflow fixes-staged {repo} \
             {number} --folder <your folder>`. PR Watch pushes it with a lease on origin's head."
        );
        let said = format!("told of the conflict with {base} {tip}");
        self.once(lane, one, self.conflict_id(), &text, &said)
    }

    fn behind(
        &self,
        lane: &impl CtxLane,
        one: &Listed,
        since: &str,
        onto: Option<&Onto>,
    ) -> Result<Telling, Failure> {
        let key = &self.key;
        let base = &self.picture.base;
        let rebase = self.how_to_rebase(onto);
        let behind = if self.picture.into_main() {
            "Behind main".to_string()
        } else {
            format!("behind {base}")
        };
        let text = format!(
            "{key} is {behind}: origin/{base} moved on. Your session holds it, so PR Watch does not rebase it. \
             {rebase} and push it."
        );
        let said = format!("told it is {behind}");
        self.once(lane, one, format!("behind-{since}"), &text, &said)
    }

    fn once(
        &self,
        lane: &impl CtxLane,
        one: &Listed,
        id: String,
        text: &str,
        said: &str,
    ) -> Result<Telling, Failure> {
        let key = &self.key;
        if lane.read(|ctx| Once::at(ctx.conn, key, &id).is_some())? {
            return Ok(Telling::Before);
        }
        let sent = Once {
            state_dir: self.rebases.state_dir,
            key,
            ids: &[id],
            one,
            link: self.rebases.claude,
        }
        .send_in(lane, text);
        if !sent {
            return Ok(Telling::NotTold);
        }
        log::action(&format!("{key}: {} {said}", one.name));
        Ok(Telling::Now)
    }
}
