//! The words of a review session: `prw review claim|start-pass|heartbeat|threads|resolve|hide|post|end-pass|release|
//! status|self-start|self-end|settle|conflict-start|conflict-end|checks-start|checks-end|finish|tidy`, and the plan's
//! `ask|answer|searched|limit`. The call is parsed in prw-core (`Pass`). They say what the pass does on GitHub, in
//! the lines the pr-review skill reads; the doing is in prw-reviews.

use prw_core::action::{Parsed, Pass, PassMove};
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::wire::{usage, Args, Reply};
use prw_pr::engine::Ctx;
use prw_reviews::{Ask, Beat, ChecksPass, ConflictPass, EndPass, Plan, SessionWords, Settle};

use crate::app::App;

pub struct PassWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl PassWords<'_> {
    /// Do one word of a review session. A call in a wrong shape says its line once the db is open; a word on a PR says
    /// it after its repo, its PR and its session are checked.
    pub fn run(&self, said: Parsed<Pass>) -> Reply {
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let state_dir = self.app.state_dir();
        let session_id = std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default();
        let in_session = || {
            Some(session_id.as_str())
                .filter(|id| !id.is_empty())
                .ok_or_else(|| {
                    usage("this word runs inside a review session (PR_WATCH_BACKGROUND names it)")
                })
        };
        let repo_of = |name: &str| self.app.watched(name);
        match said? {
            Pass::Tidy => Ok(SessionWords::tidy(&mut ctx, state_dir)),
            Pass::Status { repo, pr } => {
                SessionWords::status(&ctx, &PrKey::said(&repo_of(repo)?.name, pr)?.to_string())
            }
            Pass::Resolve { repo, thread } => SessionWords::resolve_own(&repo_of(repo)?, thread),
            Pass::OnPr { repo, pr, step } => {
                let repo: Repo = repo_of(repo)?;
                let pr = PrKey::said(&repo.name, pr)?;
                let id = in_session()?;
                self.on_pr(&mut ctx, &repo, &pr, step?, id)
            }
        }
    }

    fn on_pr(&self, ctx: &mut Ctx, repo: &Repo, pr: &PrKey, step: PassMove, id: &str) -> Reply {
        let (args, state_dir) = (self.args, self.app.state_dir());
        match step {
            PassMove::Claim => SessionWords::claim_pr(
                ctx,
                state_dir,
                repo,
                pr,
                id,
                args.flag("--head"),
                args.has("--full"),
            ),
            PassMove::StartPass => {
                SessionWords::start_pass(ctx, state_dir, repo, pr, id, args.has("--full"))
            }
            PassMove::Heartbeat => SessionWords::heartbeat(
                ctx,
                state_dir,
                repo,
                pr,
                &Beat {
                    session: id,
                    step: args.flag("--step"),
                    detail: args.flag("--detail"),
                    waiting: args.flag("--waiting"),
                    skips: args.all("--skip"),
                },
            ),
            PassMove::Plan(said) => Plan::command(ctx.conn, &pr.to_string(), said),
            PassMove::Threads => SessionWords::threads(repo, pr),
            PassMove::Hide(review) => SessionWords::hide(repo, pr, review),
            PassMove::Post(file) => SessionWords::post(ctx, repo, pr, id, file),
            PassMove::Release => SessionWords::release(ctx, state_dir, repo, pr, id),
            PassMove::EndPass => self.end_pass(ctx, repo, pr, id),
            PassMove::Settle {
                finding,
                verdict,
                texts,
            } => Settle::verdict(ctx, &pr.to_string(), id, finding, verdict, texts),
            PassMove::SelfStart => prw_reviews::PrivateReview::start(
                ctx,
                state_dir,
                &pr.to_string(),
                id,
                |conn, ticket, repo| {
                    prw_tickets::ForReview { ticket }.start_lines(state_dir, conn, repo)
                },
            ),
            PassMove::SelfEnd => prw_reviews::PrivateReview::end(
                ctx,
                state_dir,
                &pr.to_string(),
                id,
                args.flag("--file"),
                |conn, ticket, pr, (verdicts, now)| {
                    prw_tickets::ForReview { ticket }.ask_architect(conn, pr, verdicts, now)
                },
            ),
            PassMove::ConflictStart => ConflictPass::start(ctx, state_dir, repo, pr, id),
            PassMove::ConflictEnd => {
                ConflictPass::end(ctx, state_dir, repo, pr, id, args.has("--none"))
            }
            PassMove::ChecksStart => ChecksPass::start(ctx, state_dir, repo, pr, id),
            PassMove::ChecksEnd => {
                ChecksPass::end(ctx, state_dir, repo, pr, id, args.has("--none"))
            }
            PassMove::Finish => EndPass::finish(ctx, state_dir, repo, pr).map(|()| String::new()),
        }
    }

    fn end_pass(&self, ctx: &mut Ctx, repo: &Repo, pr: &PrKey, id: &str) -> Reply {
        let args = self.args;
        let no_mark = args.has("--no-mark");
        let verdict = match (args.flag("--verdict"), no_mark) {
            (Some(verdict), _) => verdict,
            (None, true) => "none",
            (None, false) => {
                return Err(usage(
                    "end-pass needs --verdict approve|request|comment|none, or --no-mark",
                ))
            }
        };
        let note = args
            .flag("--note")
            .map(|file| {
                std::fs::read_to_string(file)
                    .map_err(|why| usage(format!("{file} cannot be read: {why}")))
            })
            .transpose()?;
        let head = args
            .flag("--head")
            .ok_or_else(|| usage("end-pass needs --head, the head you read"))?;
        EndPass::run(
            ctx,
            self.app.state_dir(),
            repo,
            pr,
            &Ask {
                session: id,
                head,
                verdict,
                note,
                no_mark,
            },
        )
    }
}
