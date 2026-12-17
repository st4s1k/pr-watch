use prw_core::config::Settings;
use prw_core::githost::GitHost;
use std::collections::HashSet;

use prw_core::githost::Wrote;
use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::refusal::Refusal;
use prw_pr::request::PullRequest;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;

enum Turn {
    Merged,
    Refused,
    Waits,
}

pub struct Merge<'a> {
    writes: &'a dyn GitHost,
    account: &'a dyn GitHost,
}

impl<'a> Merge<'a> {
    pub(crate) fn of(writes: &'a dyn GitHost, account: &'a dyn GitHost) -> Merge<'a> {
        Merge { writes, account }
    }

    pub fn run(&self, ctx: &mut Ctx, unread: &[String]) -> Result<(), Failure> {
        if !Settings::of(ctx.state_dir).working_at(ctx.now) {
            return Ok(());
        }
        let mut over: HashSet<String> = unread.iter().cloned().collect();
        for key in PullRequest::open_keys(ctx)? {
            let Some(kept) = PullRequest::read(ctx, &key)?
                .filter(PullRequest::is_merging)
                .map(PullRequest::into_kept)
            else {
                continue;
            };
            let pr_key: PrKey = key.parse()?;
            let name = pr_key.repo();
            if over.contains(name) {
                continue;
            }
            let turn = self.one(ctx, &key, &kept.job).unwrap_or_else(|why| {
                log::action(&format!("{key}: {}", why.line));
                Turn::Waits
            });
            if !matches!(turn, Turn::Refused) {
                over.insert(name.to_string());
            }
        }
        Ok(())
    }

    pub fn again(ctx: &mut Ctx, key: &str) -> (bool, String) {
        let toast = key
            .parse::<PrKey>()
            .map_or(key.to_string(), |pr| pr.shown());
        let moved = PullRequest::load(ctx, key).and_then(|pr| {
            if pr.is_merge_refused() {
                pr.merge_again(ctx, Who::You, "Try the merge again")
                    .map(|_| true)
            } else {
                Ok(false)
            }
        });
        match moved {
            Ok(true) => (true, format!("{toast}: tried again at the next check")),
            Ok(false) => (false, format!("{toast}: no refused merge waits for you")),
            Err(why) => (false, format!("{toast}: {}", why.line)),
        }
    }

    fn one(&self, ctx: &mut Ctx, key: &str, job: &str) -> Result<Turn, Failure> {
        let pr_key: PrKey = key.parse()?;
        let (name, number) = (pr_key.repo(), pr_key.number());
        let settings = Settings::of(ctx.state_dir);
        let repo = pr_key
            .repo_name()
            .and_then(|repo| settings.repo_with_login(&repo, Some(self.account)))
            .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
        let login = prw_errors::Login {
            state_dir: ctx.state_dir,
            repo: &repo,
            account: self.account,
        };
        if !login.confirmed() {
            return Ok(Turn::Waits);
        }
        let method = settings.merge_method();
        let picture = ctx.picture(key)?;
        if picture.merge_flags.hold || !picture.ready_to_merge() {
            log::action(&format!("{key}: no longer ready, its merge waits"));
            return Ok(Turn::Waits);
        }
        let Some(ref head) = picture.head else {
            log::action(&format!("{key}: not merged: empty head SHA"));
            return Ok(Turn::Refused);
        };
        match self.writes.merge(&repo, number, method, head) {
            Wrote::Done(_) | Wrote::Already => {
                Refusal::forget(ctx.conn, key)?;
                log::action(&format!("{key}: merged #{number} · {}", method.word()));
                if let Err(why) = self.writes.fold_notes_after_merge(&repo, number) {
                    log::action(&format!("{key}: old notes not hidden: {why}"));
                }
                PullRequest::done(ctx, key, "merged", job)?;
                Ok(Turn::Merged)
            }
            Wrote::Unsure(why) | Wrote::Unreached(why) => {
                Err(refused(format!("not merged, GitHub did not answer: {why}")))
            }
            Wrote::Refused(why) => {
                Refusal::count(ctx.conn, key, head.as_str(), &why.to_string())?;
                log::action(&format!("{key}: not merged: {why}"));
                PullRequest::done(ctx, key, "refused", job)?;
                Ok(Turn::Refused)
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/merge.rs"]
mod tests;
