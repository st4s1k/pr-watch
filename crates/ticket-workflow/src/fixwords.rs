use prw_action::action::{Fix, Parsed, Word};
use prw_action::wire::Args;
use prw_cli::waiting::WaitingWord;
use prw_fix::claim::Claim;
use prw_fix::comments::Comments;
use prw_fix::hand::Hand;
use prw_fix::items::{Items, GONE};
use prw_fix::report::Report;
use prw_fix::settled::{Close, Outcome, Place};
use prw_fix::taken;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_push::post::Post;
use prw_push::reword::Reword;
use prw_reviews::SessionWords;
use prw_sessions::record::Record;
use prw_types::failure::{refused, usage, Reply};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::app::App;

pub struct FixWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl FixWords<'_> {
    pub fn run(&self, said: Parsed<Fix>) -> Reply {
        let args = self.args;
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let state_dir = self.app.state_dir();
        let adapters = self.app.adapters();
        let pass_close =
            prw_reviews::Close::of(state_dir, adapters.sessions(), adapters.programs());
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
                Comments::your_call(&mut ctx, state_dir, &pr, id, why, args.flag("--reply"))
            }
            Fix::Change { pr, what } => Hand {
                state_dir,
                sessions: adapters.sessions(),
            }
            .change(
                &mut ctx,
                &pr,
                what,
                args.flag("--why"),
                args.flag("--finding"),
                &std::env::var("PR_WATCH_BACKGROUND").unwrap_or_else(|_| "a terminal".into()),
            ),
            Fix::Claim(pr) => Claim::take(&mut ctx, &pr, adapters.git()),
            Fix::Unclaim(pr) => Claim::give_back(&mut ctx, &pr),
            Fix::NetFailed { pr, step, error } => Report::net_failed(&mut ctx, &pr, step, error),
            Fix::PostReplies(pr) => {
                let post = Post::of(
                    adapters.host_or().map_err(usage)?,
                    adapters.host_or().map_err(usage)?,
                )
                .with_account(adapters.host());
                Report::post_replies(&mut ctx, state_dir, &pr, post)
            }
            Fix::Waiting(pr) => Self::waiting(&ctx, state_dir, &pr.to_string()),
            Fix::Threads(pr) => SessionWords::new(
                state_dir,
                adapters.host_or().map_err(refused)?,
                adapters.host_or().map_err(refused)?,
                adapters.host_or().map_err(refused)?,
                None,
                adapters.programs(),
                &pass_close,
            )
            .threads(
                &mut ctx,
                &self.app.watched(pr.repo())?,
                &pr,
                &std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default(),
            ),
            Fix::Resolve { repo, thread } => {
                let said = SessionWords::new(
                    state_dir,
                    adapters.host_or().map_err(refused)?,
                    adapters.host_or().map_err(refused)?,
                    adapters.host_or().map_err(refused)?,
                    None,
                    adapters.programs(),
                    &pass_close,
                )
                .resolve(&self.app.watched(repo)?, thread)?;
                Picture::thread_resolved(&mut ctx, thread)?;
                Ok(said)
            }
            Fix::Now(doing) => self.now(&mut ctx, doing),
            Fix::Gone(word) => Err(refused(Self::gone(word))),
        }
    }

    fn gone(word: Word) -> String {
        if word == Word::Comment {
            format!("{GONE}, or ticket-workflow your-call <id> <why>")
        } else {
            GONE.to_string()
        }
    }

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
        let outcome = Outcome::parse(outcome)?;
        let message = args.flag("--message-file").map(Reword::read).transpose()?;
        let git = self.app.adapters().git_or().map_err(usage)?;
        let close = Close {
            outcome,
            why,
            reply: args.flag("--reply"),
            message: message.as_deref(),
            place,
            git,
        };
        close.settle(ctx, self.app.state_dir(), pr, ids)
    }

    fn waiting(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Reply {
        WaitingWord::run(
            ctx,
            state_dir,
            key,
            prw_reviews::ReviewPass::of(key)
                .end_waiting(ctx)
                .into_iter()
                .chain(Self::session_waits(ctx, key)),
        )
    }

    fn session_waits(ctx: &Ctx, key: &str) -> Option<String> {
        let session = Record::worker_of_pr(ctx.conn, key).ok().flatten()?;
        let line = &session.line;
        line.for_a_person().then(|| {
            format!(
                "{} waits for {} ({}), open findings are not re-sent",
                session.id, line.waits, line.on
            )
        })
    }

    fn now(&self, ctx: &mut Ctx, doing: Parsed<&str>) -> Reply {
        let session = std::env::var("PR_WATCH_BACKGROUND")
            .map_err(|_| refused("ticket-workflow now is for a session PR Watch started"))?;
        let waits = match (self.args.flag("--waits"), self.args.flag("--on")) {
            (Some(what), Some(who)) => Some((what, who)),
            (None, None) => None,
            _ => return Err(usage("--waits and --on go together")),
        };
        Report::now(ctx, &session, doing?, waits)
    }
}
