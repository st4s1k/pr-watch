//! The words of the fix session: `prw open | ack | settled | your-call | change | claim | unclaim | now | net-failed |
//! post-replies | waiting | threads | resolve` (and the old `not-mine`, `comment` and `change-done`, which only say what
//! replaced them). The call is parsed in prw-core (`Fix`); here they print the answer, one line each; what
//! they do is in prw-fix (`threads` and `resolve` are a review session's, in prw-reviews).

use prw_core::action::{Fix, Parsed, Word};
use prw_core::prkey::PrKey;
use prw_core::wire::{refused, usage, Args, Reply};
use prw_fix::claim::Claim;
use prw_fix::comments::Comments;
use prw_fix::hand::Hand;
use prw_fix::items::{Items, GONE};
use prw_fix::report::Report;
use prw_fix::settled::{Close, Outcome, Place};
use prw_fix::taken;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_push::waiting::Tally;
use prw_reviews::SessionWords;

use crate::app::App;

pub struct FixWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl FixWords<'_> {
    /// Do one word of the fix session. A call in a wrong shape says its line once the db is open, as it always did.
    pub fn run(&self, said: Parsed<Fix>) -> Reply {
        let args = self.args;
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let state_dir = self.app.state_dir();
        let said = said?;
        if let Fix::Ack { pr, .. } | Fix::Settled { pr, .. } | Fix::Claim(pr) = &said {
            taken::Taken(pr).refuse_yours(&ctx)?;
        }
        match said {
            Fix::Open(pr) => Items::open(&ctx, &pr.to_string()),
            Fix::Ack { pr, ids } => Items::ack(&mut ctx, &pr.to_string(), ids),
            Fix::Settled {
                pr,
                ids,
                outcome,
                why,
            } => self.settled(&mut ctx, &pr, ids, outcome, why),
            Fix::YourCall { pr, id, why } => {
                Comments::your_call(&mut ctx, &pr, id, why, args.flag("--reply"))
            }
            Fix::Change { pr, what } => Hand::change(
                &mut ctx,
                state_dir,
                &pr,
                what,
                args.flag("--why"),
                args.flag("--finding"),
            ),
            Fix::Claim(pr) => Claim::take(&mut ctx, &pr),
            Fix::Unclaim(pr) => Claim::give_back(&mut ctx, &pr),
            Fix::NetFailed { pr, step, error } => Report::net_failed(&mut ctx, &pr, step, error),
            Fix::PostReplies(pr) => Report::post_replies(&mut ctx, state_dir, &pr),
            Fix::Waiting(pr) => Self::waiting(&ctx, &pr.to_string()),
            Fix::Threads(pr) => SessionWords::threads(&self.app.watched(pr.repo())?, &pr),
            Fix::Resolve { repo, thread } => {
                SessionWords::resolve(&self.app.watched(repo)?, thread)
            }
            Fix::Now(doing) => self.now(&mut ctx, doing),
            Fix::Gone(word) => Err(refused(Self::gone(word))),
        }
    }

    /// The old words answer one line that names the new word, and do nothing.
    fn gone(word: Word) -> String {
        if word == Word::Comment {
            format!("{}, or prw your-call <id> <why>", GONE)
        } else {
            GONE.to_string()
        }
    }

    /// `prw settled <repo> <pr> <ids> <outcome> ["<why>"] [--reply <text>] [--folder <path> | --diff <file>]`.
    fn settled(&self, ctx: &mut Ctx, pr: &PrKey, ids: &str, outcome: &str, why: &str) -> Reply {
        let args = self.args;
        let place = match (args.flag("--folder"), args.flag("--diff")) {
            (Some(_), Some(_)) => {
                return Err(usage(
                    "say where the fix is with --folder or --diff, not both",
                ))
            }
            (_, Some(file)) => Place::Diff(file),
            (folder, None) => Place::Folder(folder),
        };
        let close = Close {
            outcome: Outcome::parse(outcome)?,
            why,
            reply: args.flag("--reply"),
            place,
        };
        close.settle(ctx, self.app.state_dir(), pr, ids)
    }

    /// `prw waiting <repo> <pr>`: one line for each write the PR still has to post or push, from the owner of each; nothing is written.
    fn waiting(ctx: &Ctx, key: &str) -> Reply {
        PullRequest::load(ctx, key)?;
        let mut lines = Tally::lines(ctx.conn, key)?;
        lines.extend(prw_reviews::ReviewPass::of(key).end_waiting(ctx));
        if lines.is_empty() {
            lines.push("nothing waits".into());
        }
        Ok(lines.join("\n") + "\n")
    }

    /// `prw now <repo> <pr> <text> [--waits <what> --on <who>]`, `prw now <KEY> <text>`, or either with `--clear`. A
    /// call with no text says its usage line last: the session and the two flags are checked first.
    fn now(&self, ctx: &mut Ctx, doing: Parsed<&str>) -> Reply {
        let session = std::env::var("PR_WATCH_BACKGROUND")
            .map_err(|_| refused("prw now is for a session PR Watch started"))?;
        let waits = match (self.args.flag("--waits"), self.args.flag("--on")) {
            (Some(what), Some(who)) => Some((what, who)),
            (None, None) => None,
            _ => return Err(usage("--waits and --on go together")),
        };
        Report::now(ctx, &session, doing?, waits)
    }
}
