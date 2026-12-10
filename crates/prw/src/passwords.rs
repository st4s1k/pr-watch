use prw_action::action::{Parsed, Pass, PassMove};
use prw_action::wire::Args;
use prw_core::git::Git;
use prw_pr::engine::Ctx;
use prw_reviews::{
    Ask, Beat, ChecksPass, Close, ConflictPass, EndPass, Plan, PrivateReview, SessionWords, Settle,
    ShortPost,
};
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

use crate::app::App;

pub struct PassWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl PassWords<'_> {
    fn words<'g>(&'g self, close: &'g Close<'g>) -> Result<SessionWords<'g>, Failure> {
        self.reading(None, close)
    }

    fn reading<'g>(
        &'g self,
        git: Option<&'g dyn Git>,
        close: &'g Close<'g>,
    ) -> Result<SessionWords<'g>, Failure> {
        let adapters = self.app.adapters();
        Ok(SessionWords::new(
            self.app.state_dir(),
            adapters.host_or().map_err(refused)?,
            adapters.host_or().map_err(refused)?,
            adapters.host_or().map_err(refused)?,
            git,
            adapters.programs(),
            close,
        )
        .with_account(adapters.host()))
    }

    fn end<'g>(&'g self, close: &'g Close<'g>) -> Result<EndPass<'g>, Failure> {
        let adapters = self.app.adapters();
        Ok(EndPass::new(
            self.app.state_dir(),
            adapters.host_or().map_err(refused)?,
            adapters.host_or().map_err(refused)?,
            adapters.programs(),
            close,
        )
        .with_account(adapters.host()))
    }

    fn short_post<'g>(&'g self, close: &'g Close<'g>) -> ShortPost<'g> {
        let adapters = self.app.adapters();
        ShortPost::of(
            self.app.state_dir(),
            adapters.host(),
            adapters.host(),
            close,
        )
    }

    pub fn run(&self, said: Parsed<Pass>) -> Reply {
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let adapters = self.app.adapters();
        let close = Close::of(
            self.app.state_dir(),
            adapters.sessions(),
            adapters.programs(),
        );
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
            Pass::Tidy => Ok(self.words(&close)?.tidy(&mut ctx)),
            Pass::Status { repo, pr } => SessionWords::status(
                &ctx,
                &PrKey::said(repo_of(repo)?.name.as_str(), pr)?.to_string(),
            ),
            Pass::Resolve { repo, thread } => {
                self.words(&close)?.resolve_own(&repo_of(repo)?, thread)
            }
            Pass::OnPr { repo, pr, step } => {
                let repo: Repo = repo_of(repo)?;
                let pr = PrKey::said(repo.name.as_str(), pr)?;
                let id = in_session()?;
                self.on_pr(&mut ctx, &repo, &pr, step?, id, &close)
            }
        }
    }

    fn on_pr(
        &self,
        ctx: &mut Ctx,
        repo: &Repo,
        pr: &PrKey,
        step: PassMove,
        id: &str,
        close: &Close,
    ) -> Reply {
        let (args, state_dir, adapters) = (self.args, self.app.state_dir(), self.app.adapters());
        match step {
            PassMove::Claim => self.words(close)?.claim_pr(
                ctx,
                repo,
                pr,
                id,
                args.flag("--head"),
                args.has("--full"),
            ),
            PassMove::StartPass => self.reading(adapters.git(), close)?.start_pass(
                ctx,
                repo,
                pr,
                id,
                args.has("--full"),
            ),
            PassMove::Heartbeat => self.words(close)?.heartbeat(
                ctx,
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
            PassMove::Threads => self.words(close)?.threads(repo, pr),
            PassMove::Hide(review) => self.words(close)?.hide(repo, pr, review),
            PassMove::Post(file) => self.words(close)?.post(ctx, repo, pr, id, file),
            PassMove::Edit { comment, file } => {
                self.words(close)?.edit(ctx, repo, pr, id, comment, file)
            }
            PassMove::Reply { thread, file } => self.words(close)?.reply(repo, pr, thread, file),
            PassMove::Release => self.words(close)?.release(ctx, repo, pr, id),
            PassMove::EndPass => self.end_pass(ctx, repo, pr, id, close),
            PassMove::Settle {
                finding,
                verdict,
                texts,
            } => Settle::verdict(ctx, &pr.to_string(), id, finding, verdict, texts),
            step @ (PassMove::SelfStart | PassMove::SelfEnd) => {
                self.private(ctx, pr, id, &step, close)
            }
            PassMove::ConflictStart => {
                let git = adapters.git_or().map_err(refused)?;
                let branches = adapters.host_or().map_err(refused)?;
                ConflictPass::of(state_dir, git, branches).start(ctx, repo, pr, id)
            }
            PassMove::ConflictEnd => {
                let post = self.short_post(close);
                ConflictPass::end(ctx, &post, repo, pr, id, args.has("--none"))
            }
            PassMove::ChecksStart => ChecksPass::start(ctx, state_dir, repo, pr, id),
            PassMove::ChecksEnd => {
                let post = self.short_post(close);
                ChecksPass::end(ctx, &post, repo, pr, id, args.has("--none"))
            }
            PassMove::Finish => self
                .end(close)?
                .finish(ctx, repo, pr)
                .map(|()| String::new()),
        }
    }

    fn private(
        &self,
        ctx: &mut Ctx,
        pr: &PrKey,
        id: &str,
        step: &PassMove,
        close: &Close,
    ) -> Reply {
        let (state_dir, adapters) = (self.app.state_dir(), self.app.adapters());
        let board = adapters.board();
        let review = PrivateReview::of(
            state_dir,
            adapters.host(),
            adapters.git(),
            board.signed_in().then_some(board),
            close,
        );
        let key = pr.to_string();
        if matches!(step, PassMove::SelfStart) {
            return review.start(ctx, &key, id, |conn, ticket, repo| {
                let cli = id
                    .parse()
                    .ok()
                    .and_then(|sid| prw_sessions::record::Record::get(conn, &sid).ok().flatten())
                    .map_or_else(
                        || {
                            prw_core::cli::pick::Pick::for_state(
                                state_dir,
                                &prw_core::config::Settings::of(state_dir),
                                prw_core::session::Kind::Review,
                            )
                            .cli
                        },
                        |record| record.cli,
                    );
                prw_tickets::ForReview { ticket }.start_lines(state_dir, conn, repo, cli)
            });
        }
        review.end(
            ctx,
            &key,
            id,
            self.args.flag("--file"),
            |conn, ticket, pr, (verdicts, now)| {
                prw_tickets::ForReview { ticket }.ask_architect(conn, pr, verdicts, now)
            },
        )
    }

    fn end_pass(&self, ctx: &mut Ctx, repo: &Repo, pr: &PrKey, id: &str, close: &Close) -> Reply {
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
        self.end(close)?.run(
            ctx,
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
