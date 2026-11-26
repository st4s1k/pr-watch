use prw_core::config::Settings;
use prw_core::prwrites::PrWrites;
use std::collections::HashSet;

use prw_core::github::{Github, Wrote};
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::refusal::Refusal;
use prw_pr::request::PullRequest;

enum Turn {
    Merged,
    Refused,
    Waits,
}

pub struct Merge;

impl Merge {
    pub fn run(ctx: &mut Ctx, unread: &[String]) -> Result<(), Failure> {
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
            let turn = Self::one(ctx, &key, &kept.job).unwrap_or_else(|why| {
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

    fn one(ctx: &mut Ctx, key: &str, job: &str) -> Result<Turn, Failure> {
        let picture = ctx.picture(key)?;
        let pr_key: PrKey = key.parse()?;
        let (name, number) = (pr_key.repo(), pr_key.number());
        let settings = Settings::of(ctx.state_dir);
        let repo = settings
            .repo(name)
            .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
        if !(prw_errors::Login {
            state_dir: ctx.state_dir,
            repo: &repo,
        })
        .confirmed()
        {
            return Ok(Turn::Waits);
        }
        let method = settings.merge_method();
        let github = Github::find().map_err(|e| refused(e.to_string()))?;
        match github.merge(&repo, number, method, &picture.head) {
            Wrote::Done(_) | Wrote::Already => {
                Refusal::forget(ctx.conn, key)?;
                log::action(&format!("{key}: merged #{number} · {}", method.word()));
                if let Err(why) = github.fold_notes_after_merge(&repo, number) {
                    log::action(&format!("{key}: old notes not hidden: {why}"));
                }
                PullRequest::done(ctx, key, "merged", job)?;
                Ok(Turn::Merged)
            }
            Wrote::Unsure(why) | Wrote::Unreached(why) => {
                Err(refused(format!("not merged, GitHub did not answer: {why}")))
            }
            Wrote::Refused(why) => {
                Refusal::count(ctx.conn, key, &picture.head, &why.to_string())?;
                log::action(&format!("{key}: not merged: {why}"));
                PullRequest::done(ctx, key, "refused", job)?;
                Ok(Turn::Refused)
            }
        }
    }
}
