use prw_core::action::{Parsed, Pass, PassMove};
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::prkey::PrKey;
use prw_core::programs::HostPrograms;
use prw_core::settings::Repo;
use prw_core::wire::{refused, usage, Args, Failure, Reply};
use prw_pr::engine::Ctx;
use prw_reviews::{Ask, Beat, ChecksPass, ConflictPass, EndPass, Plan, SessionWords, Settle};

use crate::app::App;

pub struct PassWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl PassWords<'_> {
    fn github() -> Result<Github, Failure> {
        Github::find().map_err(|e| refused(e.to_string()))
    }

    fn words<'g>(&'g self, github: &'g Github) -> SessionWords<'g> {
        self.reading(github, None)
    }

    fn reading<'g>(&'g self, github: &'g Github, git: Option<&'g GitCli>) -> SessionWords<'g> {
        let git = git.map(|git| git as &dyn Git);
        SessionWords::new(
            self.app.state_dir(),
            github,
            github,
            github,
            git,
            &HostPrograms,
        )
    }

    fn end<'g>(&'g self, github: &'g Github) -> EndPass<'g> {
        EndPass::new(self.app.state_dir(), github, github, &HostPrograms)
    }

    pub fn run(&self, said: Parsed<Pass>) -> Reply {
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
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
            Pass::Tidy => Ok(self.words(&Self::github()?).tidy(&mut ctx)),
            Pass::Status { repo, pr } => {
                SessionWords::status(&ctx, &PrKey::said(&repo_of(repo)?.name, pr)?.to_string())
            }
            Pass::Resolve { repo, thread } => self
                .words(&Self::github()?)
                .resolve_own(&repo_of(repo)?, thread),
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
            PassMove::Claim => self.words(&Self::github()?).claim_pr(
                ctx,
                repo,
                pr,
                id,
                args.flag("--head"),
                args.has("--full"),
            ),
            PassMove::StartPass => {
                let git = GitCli::find().ok();
                self.reading(&Self::github()?, git.as_ref()).start_pass(
                    ctx,
                    repo,
                    pr,
                    id,
                    args.has("--full"),
                )
            }
            PassMove::Heartbeat => self.words(&Self::github()?).heartbeat(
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
            PassMove::Threads => self.words(&Self::github()?).threads(repo, pr),
            PassMove::Hide(review) => self.words(&Self::github()?).hide(repo, pr, review),
            PassMove::Post(file) => self.words(&Self::github()?).post(ctx, repo, pr, id, file),
            PassMove::Edit { comment, file } => self
                .words(&Self::github()?)
                .edit(ctx, repo, pr, id, comment, file),
            PassMove::Release => self.words(&Self::github()?).release(ctx, repo, pr, id),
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
            PassMove::ConflictStart => {
                let git = GitCli::find().map_err(refused)?;
                let github = Self::github()?;
                ConflictPass::of(state_dir, &git, &github).start(ctx, repo, pr, id)
            }
            PassMove::ConflictEnd => {
                ConflictPass::end(ctx, state_dir, repo, pr, id, args.has("--none"))
            }
            PassMove::ChecksStart => ChecksPass::start(ctx, state_dir, repo, pr, id),
            PassMove::ChecksEnd => {
                ChecksPass::end(ctx, state_dir, repo, pr, id, args.has("--none"))
            }
            PassMove::Finish => self
                .end(&Self::github()?)
                .finish(ctx, repo, pr)
                .map(|()| String::new()),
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
        self.end(&Self::github()?).run(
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
