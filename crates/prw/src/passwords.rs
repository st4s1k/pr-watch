use prw_core::account::Account;
use prw_core::action::{Parsed, Pass, PassMove};
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::jira::Jira;
use prw_core::jirarest::JiraRest;
use prw_core::prkey::PrKey;
use prw_core::programs::HostPrograms;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::session::sessionhost::SessionHost;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Args, Failure, Reply};
use prw_pr::engine::Ctx;
use prw_reviews::{
    Ask, Beat, ChecksPass, Close, ConflictPass, EndPass, Plan, PrivateReview, SessionWords, Settle,
    ShortPost,
};

use crate::app::App;

pub struct PassWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl PassWords<'_> {
    fn github() -> Result<Github, Failure> {
        Github::find().map_err(|e| refused(e.to_string()))
    }

    fn words<'g>(&'g self, github: &'g Github, close: &'g Close<'g>) -> SessionWords<'g> {
        self.reading(github, None, close)
    }

    fn reading<'g>(
        &'g self,
        github: &'g Github,
        git: Option<&'g GitCli>,
        close: &'g Close<'g>,
    ) -> SessionWords<'g> {
        let git = git.map(|git| git as &dyn Git);
        SessionWords::new(
            self.app.state_dir(),
            github,
            github,
            github,
            git,
            &HostPrograms,
            close,
        )
    }

    fn end<'g>(&'g self, github: &'g Github, close: &'g Close<'g>) -> EndPass<'g> {
        EndPass::new(self.app.state_dir(), github, github, &HostPrograms, close)
    }

    fn short_post<'g>(
        state_dir: &'g StateDir,
        github: Option<&'g Github>,
        close: &'g Close<'g>,
    ) -> ShortPost<'g> {
        ShortPost::of(
            state_dir,
            github.map(|github| github as &dyn Account),
            github.map(|github| github as &dyn PrWrites),
            close,
        )
    }

    pub fn run(&self, said: Parsed<Pass>) -> Reply {
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let host = SessionHost::new(self.app.state_dir());
        let close = Close::of(self.app.state_dir(), &host, &HostPrograms);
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
            Pass::Tidy => Ok(self.words(&Self::github()?, &close).tidy(&mut ctx)),
            Pass::Status { repo, pr } => {
                SessionWords::status(&ctx, &PrKey::said(&repo_of(repo)?.name, pr)?.to_string())
            }
            Pass::Resolve { repo, thread } => self
                .words(&Self::github()?, &close)
                .resolve_own(&repo_of(repo)?, thread),
            Pass::OnPr { repo, pr, step } => {
                let repo: Repo = repo_of(repo)?;
                let pr = PrKey::said(&repo.name, pr)?;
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
        let (args, state_dir) = (self.args, self.app.state_dir());
        match step {
            PassMove::Claim => self.words(&Self::github()?, close).claim_pr(
                ctx,
                repo,
                pr,
                id,
                args.flag("--head"),
                args.has("--full"),
            ),
            PassMove::StartPass => {
                let git = GitCli::find().ok();
                self.reading(&Self::github()?, git.as_ref(), close)
                    .start_pass(ctx, repo, pr, id, args.has("--full"))
            }
            PassMove::Heartbeat => self.words(&Self::github()?, close).heartbeat(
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
            PassMove::Threads => self.words(&Self::github()?, close).threads(repo, pr),
            PassMove::Hide(review) => self.words(&Self::github()?, close).hide(repo, pr, review),
            PassMove::Post(file) => self
                .words(&Self::github()?, close)
                .post(ctx, repo, pr, id, file),
            PassMove::Edit { comment, file } => self
                .words(&Self::github()?, close)
                .edit(ctx, repo, pr, id, comment, file),
            PassMove::Release => self
                .words(&Self::github()?, close)
                .release(ctx, repo, pr, id),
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
                let git = GitCli::find().map_err(refused)?;
                let github = Self::github()?;
                ConflictPass::of(state_dir, &git, &github).start(ctx, repo, pr, id)
            }
            PassMove::ConflictEnd => {
                let github = Github::find().ok();
                let post = Self::short_post(state_dir, github.as_ref(), close);
                ConflictPass::end(ctx, &post, repo, pr, id, args.has("--none"))
            }
            PassMove::ChecksStart => ChecksPass::start(ctx, state_dir, repo, pr, id),
            PassMove::ChecksEnd => {
                let github = Github::find().ok();
                let post = Self::short_post(state_dir, github.as_ref(), close);
                ChecksPass::end(ctx, &post, repo, pr, id, args.has("--none"))
            }
            PassMove::Finish => self
                .end(&Self::github()?, close)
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
        let state_dir = self.app.state_dir();
        let github = Github::find().ok();
        let git = GitCli::find().ok();
        let jira = Jira::open(state_dir).ok();
        let review = PrivateReview::of(
            state_dir,
            github.as_ref().map(|github| github as &dyn PrReads),
            git.as_ref().map(|git| git as &dyn Git),
            jira.as_ref().map(|jira| jira as &dyn JiraRest),
            close,
        );
        let key = pr.to_string();
        if matches!(step, PassMove::SelfStart) {
            return review.start(ctx, &key, id, |conn, ticket, repo| {
                prw_tickets::ForReview { ticket }.start_lines(state_dir, conn, repo)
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
        self.end(&Self::github()?, close).run(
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
