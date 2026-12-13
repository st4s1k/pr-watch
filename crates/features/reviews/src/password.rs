use prw_action::action::{Parsed, Pass, PassMove};
use prw_action::wire::Args;
use prw_core::cli::pick::Pick;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::programs::Programs;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::Ctx;
use prw_pr::forreview::ForReview;
use prw_sessions::record::Record;
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::checkspass::ChecksPass;
use crate::closes::Close;
use crate::conflictpass::ConflictPass;
use crate::endpass::{Ask, EndPass};
use crate::lockqa::Plan;
use crate::mine::PrivateReview;
use crate::session::{Beat, SessionWords};
use crate::settle::Settle;
use crate::shortpost::ShortPost;

pub struct PassParts<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub host: Result<&'a dyn GitHost, &'a str>,
    pub git: Result<&'a dyn Git, &'a str>,
    pub board: &'a dyn TicketBoard,
}

pub struct PassWord<'a> {
    parts: PassParts<'a>,
    args: &'a Args,
}

impl<'a> PassWord<'a> {
    pub fn of(parts: PassParts<'a>, args: &'a Args) -> Self {
        Self { parts, args }
    }

    fn watched(&self, name: &str) -> Result<Repo, Failure> {
        Settings::of(self.parts.state_dir)
            .repo_called(name)
            .map(|repo| Settings::resolve_login(repo, self.parts.host.ok()))
            .ok_or_else(|| refused(format!("{name} is not a repo prw watches")))
    }

    fn words<'g>(&'g self, close: &'g Close<'g>) -> Result<SessionWords<'g>, Failure> {
        self.reading(None, close)
    }

    fn reading<'g>(
        &'g self,
        git: Option<&'g dyn Git>,
        close: &'g Close<'g>,
    ) -> Result<SessionWords<'g>, Failure> {
        let p = &self.parts;
        let host = p.host.map_err(refused)?;
        Ok(
            SessionWords::new(p.state_dir, host, host, host, git, p.programs, close)
                .with_account(p.host.ok()),
        )
    }

    fn end<'g>(&'g self, close: &'g Close<'g>) -> Result<EndPass<'g>, Failure> {
        let p = &self.parts;
        let host = p.host.map_err(refused)?;
        Ok(EndPass::new(p.state_dir, host, host, p.programs, close).with_account(p.host.ok()))
    }

    fn short_post<'g>(&'g self, close: &'g Close<'g>) -> ShortPost<'g> {
        let p = &self.parts;
        ShortPost::of(p.state_dir, p.host.ok(), p.host.ok(), close)
    }

    pub fn run(&self, ctx: &mut Ctx, said: Parsed<Pass>) -> Reply {
        let p = &self.parts;
        let close = Close::of(p.state_dir, p.sessions, p.programs);
        let session_id = std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default();
        let in_session = || {
            Some(session_id.as_str())
                .filter(|id| !id.is_empty())
                .ok_or_else(|| {
                    usage("this word runs inside a review session (PR_WATCH_BACKGROUND names it)")
                })
        };
        match said? {
            Pass::Tidy => Ok(self.words(&close)?.tidy(ctx)),
            Pass::Status { repo, pr } => SessionWords::status(
                ctx,
                &PrKey::said(self.watched(repo)?.name.as_str(), pr)?.to_string(),
            ),
            Pass::Resolve { repo, thread } => self
                .words(&close)?
                .resolve_own(&self.watched(repo)?, thread),
            Pass::Reply {
                repo,
                pr,
                thread,
                file,
            } => {
                let repo = self.watched(repo)?;
                let pr = PrKey::said(repo.name.as_str(), pr)?;
                self.words(&close)?.reply(&repo, &pr, thread, file)
            }
            Pass::OnPr { repo, pr, step } => {
                let repo: Repo = self.watched(repo)?;
                let pr = PrKey::said(repo.name.as_str(), pr)?;
                let id = in_session()?;
                self.on_pr(ctx, &repo, &pr, step?, id, &close)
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
        let (args, p) = (self.args, &self.parts);
        match step {
            PassMove::Claim => self.words(close)?.claim_pr(
                ctx,
                repo,
                pr,
                id,
                args.flag("--head"),
                args.has("--full"),
            ),
            PassMove::StartPass => {
                self.reading(p.git.ok(), close)?
                    .start_pass(ctx, repo, pr, id, args.has("--full"))
            }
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
            PassMove::Threads => self.words(close)?.threads(ctx, repo, pr, id),
            PassMove::Hide(review) => self.words(close)?.hide(repo, pr, review),
            PassMove::Post(file) => self.words(close)?.post(ctx, repo, pr, id, file),
            PassMove::Edit { comment, file } => {
                self.words(close)?.edit(ctx, repo, pr, id, comment, file)
            }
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
                let git = p.git.map_err(refused)?;
                let branches = p.host.map_err(refused)?;
                ConflictPass::of(p.state_dir, git, branches).start(ctx, repo, pr, id)
            }
            PassMove::ConflictEnd => {
                let post = self.short_post(close);
                ConflictPass::end(ctx, &post, repo, pr, id, args.has("--none"))
            }
            PassMove::ChecksStart => ChecksPass::start(ctx, p.state_dir, repo, pr, id),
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
        let p = &self.parts;
        let review = PrivateReview::of(
            p.state_dir,
            p.host.ok(),
            p.git.ok(),
            p.board.signed_in().then_some(p.board),
            close,
        );
        let key = pr.to_string();
        if matches!(step, PassMove::SelfStart) {
            return review.start(ctx, &key, id, |conn, ticket, repo| {
                let cli = id
                    .parse()
                    .ok()
                    .and_then(|sid| Record::get(conn, &sid).ok().flatten())
                    .map_or_else(
                        || {
                            Pick::for_state(p.state_dir, &Settings::of(p.state_dir), Kind::Review)
                                .cli
                        },
                        |record| record.cli,
                    );
                ForReview { ticket }.start_lines(p.state_dir, conn, repo, cli)
            });
        }
        review.end(
            ctx,
            &key,
            id,
            self.args.flag("--file"),
            |conn, ticket, pr, (verdicts, now)| {
                ForReview { ticket }
                    .ask_architect(conn, pr, verdicts, now)
                    .map_err(|why| why.line)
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
