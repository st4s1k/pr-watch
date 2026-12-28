use std::path::{Path, PathBuf};

use prw_core::git::{said, Git};
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::presses::{self, SolveRefusal};
use prw_pr::readat::ReadAt;
use prw_pr::request::PullRequest;
use prw_push::stopped::Stopped;
use prw_sessions::launch::Started;
use prw_sessions::options::{Job, Pass};
use prw_sessions::{owner::Owner, record::Record, SessionKey};
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use prw_types::SessionId;

use crate::attempt::Attempt;
use crate::rebase::{By, Ran, Rebase};
use crate::rebases::Rebases;
use crate::result::Last;
use crate::retarget::Under;
use crate::rules::conflict::ConflictRule;
use crate::start::Start;
use crate::turn::{Turn, TAKEN};
use crate::Error;

pub struct ConflictJob<'a> {
    pub rebases: Rebases<'a>,
}

struct Looked {
    job: String,
    version: i64,
    picture: Picture,
    live: Option<SessionId>,
}

impl<'a> ConflictJob<'a> {
    pub fn of(rebases: Rebases<'a>) -> ConflictJob<'a> {
        ConflictJob { rebases }
    }

    fn job_of(ctx: &Ctx, key: &str) -> Result<(String, i64), Failure> {
        let pr = PullRequest::load(ctx, key)?;
        let version = pr.version();
        let word = ctx.word(&pr.kept().state);
        let solving = pr.is_solving_conflict();
        let job = ConflictRule::check_job(key, solving, pr.into_kept().job, &word)?;
        Ok((job, version))
    }

    pub(crate) fn live(ctx: &Ctx, key: &str) -> Result<Option<Record>, Failure> {
        let holding = Record::holding(ctx.conn, key, &SessionKey::Empty, Kind::Conflict)
            .map_err(|why| usage(why.to_string()))?;
        Ok(holding
            .into_iter()
            .find(|session| session.kind == Kind::Conflict && session.pr == key))
    }

    fn place(state_dir: &StateDir, key: &str, folder: Option<&str>) -> Result<PathBuf, Failure> {
        let pr: PrKey = key.parse()?;
        Ok(folder.map_or_else(|| state_dir.pr_worktree(&pr), PathBuf::from))
    }

    fn brief(key: &PrKey, base: &str, files: &[String]) -> String {
        ConflictRule::brief(key, base, files)
    }

    pub fn start(&self, ctx: &mut Ctx, key: &str) -> Result<String, Error> {
        self.start_in(&DirectCtx::on(ctx), key)
    }

    fn looked(&self, ctx: &Ctx, key: &str) -> Result<Looked, Error> {
        let (job, version) = Self::job_of(ctx, key)?;
        let picture = ctx.picture(key)?;
        let git = self.rebases.git;
        if let Some(claim) = Owner::of(key, picture.ticket.as_ref(), &picture.branch, Some(git))
            .held(ctx.conn, self.rebases.state_dir)?
        {
            return Err(Error::Held(claim));
        }
        let live = Self::live(ctx, key)?.map(|session| session.id);
        Ok(Looked {
            job,
            version,
            picture,
            live,
        })
    }

    pub(crate) fn goes_on(&self, lane: &impl CtxLane, picture: &Picture) -> Result<bool, Failure> {
        let (live, solving) = lane.read(|ctx| {
            let live = Self::live(ctx, &picture.key)?.is_some();
            let solving = PullRequest::load(ctx, &picture.key)?.is_solving_conflict();
            Ok::<_, Failure>((live, solving))
        })??;
        if live || !solving {
            return Ok(live);
        }
        self.unpushed(lane, picture)
            .map(|start| start.is_some())
            .map_err(|why| usage(Self::not_pushed(&picture.key, &why).to_string()))
    }

    pub(crate) fn unpushed(
        &self,
        lane: &impl CtxLane,
        picture: &Picture,
    ) -> Result<Option<Start>, Error> {
        let git = self.rebases.git;
        let Some(start) = lane.read(|ctx| Start::read(ctx, &picture.key))?? else {
            return Ok(None);
        };
        let Some(solved) = &start.solved else {
            return Ok(None);
        };
        let folder = Self::place(self.rebases.state_dir, &picture.key, None)?;
        let checked_out = folder
            .join(".git")
            .try_exists()
            .map_err(|why| Error::Git(format!("{}: {why}", folder.display())))?;
        let unpushed = checked_out
            && start.head == picture.head_str()
            && !Attempt::open(git, &folder)?
            && git.head(&folder).map_err(|why| Error::Git(said(why)))? == *solved
            && lane.read(|ctx| Last::due(ctx, picture))??
            && self.base_stands(&start, picture, &folder);
        Ok(unpushed.then_some(start))
    }

    fn base_stands(&self, start: &Start, picture: &Picture, folder: &Path) -> bool {
        let base = picture.base.as_str();
        start.base() == Some(base)
            && !matches!(Under::base_gone(self.rebases.git, folder, base), Ok(true))
    }

    fn push_solved_in(
        &self,
        lane: &impl CtxLane,
        looked: &Looked,
    ) -> Result<Option<String>, Error> {
        let (state_dir, picture) = (self.rebases.state_dir, &looked.picture);
        if self.unpushed(lane, picture)?.is_none() {
            return Ok(None);
        }
        let Some(_turn) = Turn::take(state_dir, &picture.key, By::Check)? else {
            return Ok(Some(TAKEN.into()));
        };
        let Some(start) = self.unpushed(lane, picture)? else {
            return Ok(None);
        };
        let (repo, pr) = Rebase::repo_of(state_dir, &picture.key, Some(self.rebases.host))?;
        if let Some(base) = start.base() {
            self.rebases.checkouts().clone_fetch(&repo, &[base])?;
        }
        let ran = Rebase {
            rebases: self.rebases,
            repo: &repo,
            pr: &pr,
            folder: &state_dir.pr_worktree(&pr),
            picture,
        }
        .ended_in(lane, "conflict", &looked.job, None, Some(looked.version))?;
        Ok(Some(Self::told(ran, ConflictRule::still_to_push_message)))
    }

    pub(crate) fn not_pushed(key: &str, why: &Error) -> Error {
        let why = why.to_string();
        let reason = why.strip_prefix(&format!("{key}: ")).unwrap_or(&why);
        Error::NotPushed(reason.into())
    }

    fn told(ran: Ran, message: fn(&str) -> String) -> String {
        match ran {
            Ran::Done(_, said) => message(said),
            Ran::Waits(why) | Ran::Skipped(why) => why,
        }
    }

    fn fresh_in(
        &self,
        lane: &impl CtxLane,
        looked: &Looked,
        repo: &Repo,
        pr: &PrKey,
    ) -> Result<Result<(PathBuf, String), String>, Error> {
        let git = self.rebases.git;
        let (key, picture) = (looked.picture.key.as_str(), &looked.picture);
        let folder = self.rebases.worktree(pr).ensure_in(lane, repo, picture)?;
        let rebase = Rebase {
            rebases: self.rebases,
            repo,
            pr,
            folder: &folder,
            picture,
        };
        let built_on = lane.read(|ctx| Rebase::base_of(ctx, picture))??;
        let target = match rebase.target_in(
            lane,
            None,
            built_on.as_ref().map(|(_, below)| below),
            Some(looked.version),
        )? {
            Ok(target) => target,
            Err(skip) => {
                self.rebases.skipped_in(lane, picture, &skip)?;
                return Ok(Err(skip.text));
            }
        };
        Start::keep_in(
            lane,
            git,
            &folder,
            key,
            picture.head_str(),
            &target.upstream,
            Some(looked.version),
        )?;
        if Attempt::start(git, &folder, &target.upstream, target.since.as_deref())?
            == Attempt::Clean
        {
            let ran = rebase.ended_in(lane, "conflict", &looked.job, None, Some(looked.version));
            return Ok(Err(Self::told(ran?, ConflictRule::replayed_message)));
        }
        Ok(Ok((folder, target.base)))
    }

    pub fn start_in(&self, lane: &impl CtxLane, key: &str) -> Result<String, Error> {
        self.start_as_in(lane, key, false)
    }

    pub fn start_as_in(
        &self,
        lane: &impl CtxLane,
        key: &str,
        by_hand: bool,
    ) -> Result<String, Error> {
        let (state_dir, git) = (self.rebases.state_dir, self.rebases.git);
        let looked = lane.read(|ctx| self.looked(ctx, key))??;
        if let Some(said) = self
            .push_solved_in(lane, &looked)
            .map_err(|why| Self::not_pushed(key, &why))?
        {
            return Ok(said);
        }
        if let Some(id) = &looked.live {
            return Ok(format!("{id} holds it already"));
        }
        let version = looked.version;
        let picture = &looked.picture;
        let (repo, pr) = Rebase::repo_of(state_dir, key, Some(self.rebases.host))?;
        let folder = state_dir.pr_worktree(&pr);
        let (folder, base) = if git.rebasing(&folder) {
            let from = lane.read(|ctx| Start::read(ctx, key))??;
            let base = from
                .and_then(|from| from.base().map(String::from))
                .unwrap_or_else(|| picture.base.clone());
            (folder, base)
        } else {
            match self.fresh_in(lane, &looked, &repo, &pr)? {
                Ok(found) => found,
                Err(said) => return Ok(said),
            }
        };
        let files = Stopped::at(&folder, git).unmerged()?;
        if let Some(read) = ReadAt::of(picture.head.clone(), version, files.as_slice()) {
            let decision = ConflictRule::unmerged_decision(&read, key);
            let own = key.to_string();
            lane.write(move |ctx| {
                PullRequest::assert_version(ctx, &own, version)?;
                Shell {
                    reg: ctx.reg,
                    now: ctx.now,
                }
                .apply_changes(ctx.conn, &decision.changes)
                .map(|_| ())
                .map_err(ShellError::into_failure)
            })??;
        }
        let number_text = pr.number().to_string();
        let text = Self::brief(&pr, &base, &files);
        let job = Job {
            kind: Kind::Conflict,
            repo: repo.name.as_str(),
            pr: &number_text,
            ticket: picture
                .ticket
                .as_ref()
                .map_or("", prw_types::TicketKey::as_str),
            folder: Some(folder),
            input: &text,
            short: false,
            pass: Pass::Full,
            model: None,
        };
        let tree = self.rebases.worktree(&pr);
        let launcher = self.rebases.launcher();
        let launcher = if by_hand {
            launcher.by_hand()
        } else {
            launcher
        };
        let mut started = launcher.start(&job)?;
        let of_conflict = |id: &SessionId| {
            let found = lane.read(|ctx| Record::get(ctx.conn, id).ok().flatten());
            found
                .ok()
                .flatten()
                .is_some_and(|session| session.kind == Kind::Conflict)
        };
        if let Started::Has(holder) = &started {
            if !of_conflict(holder)
                && tree.made_way_in(lane, holder, self.rebases.sessions, self.rebases.programs)?
            {
                started = launcher.start(&job)?;
            }
        }
        match started {
            Started::Started(id) => Ok(format!("the conflict session {id} started")),
            Started::Has(id) if of_conflict(&id) => Ok(format!("{id} holds it already")),
            Started::Has(id) => Err(Error::HeldBy {
                id: id.to_string(),
                key: key.into(),
            }),
        }
    }

    pub fn press_in(
        lane: &impl CtxLane,
        rebases: Result<Rebases<'_>, &str>,
        pr: &PrKey,
    ) -> (bool, String) {
        let (key, toast) = (pr.to_string(), pr.shown());
        let refused = lane.read(|ctx| {
            let state = match PullRequest::read(ctx, &key) {
                Ok(Some(pr)) => pr.state(),
                Ok(None) => return Some(format!("{toast} is not one of your open PRs")),
                Err(why) => return Some(format!("{toast}: {}", why.line)),
            };
            let picture = match ctx.picture(&key) {
                Ok(picture) => picture,
                Err(why) => return Some(format!("{toast}: {}", why.line)),
            };
            match presses::solve(state, &picture) {
                Ok(()) => None,
                Err(SolveRefusal::NotYours) => Some(format!("{toast} is not one of your open PRs")),
                Err(SolveRefusal::Fork) => Some(format!(
                    "{toast}: its branch lives in a fork: solve it there"
                )),
                Err(SolveRefusal::WrongState) => Some(format!(
                    "{toast}: no conflict job runs on {key}: it is {}",
                    ctx.word(state.id())
                )),
            }
        });
        match refused {
            Ok(Some(why)) => return (false, why),
            Err(why) => return (false, format!("{toast}: {}", why.line)),
            Ok(None) => {}
        }
        match rebases {
            Ok(rebases) => {
                let own = key.clone();
                let left = lane.write(move |ctx| {
                    if let Some(pr) =
                        PullRequest::read(ctx, &own)?.filter(PullRequest::is_waiting_for_gate)
                    {
                        pr.enter(
                            ctx,
                            Pr::ConflictsWithMain,
                            prw_core::table::Who::You,
                            "Solve conflicts",
                        )?;
                    }
                    Ok::<_, Failure>(())
                });
                if let Err(why) = left.and_then(|res| res) {
                    return (false, format!("{toast}: {}", why.line));
                }
                match ConflictJob::of(rebases).start_as_in(lane, &key, true) {
                    Ok(said) => (true, format!("{toast}: {said}")),
                    Err(why) => (false, format!("{toast}: {why}")),
                }
            }
            Err(why) => (false, format!("{toast}: {why}")),
        }
    }

    pub fn solved(
        &self,
        ctx: &mut Ctx,
        pr: &PrKey,
        folder: Option<&str>,
    ) -> Result<String, Failure> {
        let (state_dir, git) = (self.rebases.state_dir, self.rebases.git);
        let key = pr.to_string();
        let _turn = Turn::take(state_dir, &key, By::Press)?;
        let (job, _) = Self::job_of(ctx, &key)?;
        let folder = Self::place(state_dir, &key, folder)?;
        let (repo, _) = Rebase::repo_of(state_dir, &key, Some(self.rebases.host))?;
        if !git.rebasing(&folder) {
            return Err(refused(format!(
                "no rebase is stopped in {}: nothing to continue",
                folder.display()
            )));
        }
        if let Attempt::Stopped(files) =
            Attempt::carry_on(git, &folder).map_err(|why| usage(why.to_string()))?
        {
            return Ok(format!(
                "conflicts in {}: solve them, `git add` each, then run this again\n",
                files.join(", ")
            ));
        }
        let start = Start::read(ctx, &key).unwrap_or_else(|why| {
            log::action(&format!(
                "{key}: its base is not fetched because its start head could not be read: {why}"
            ));
            None
        });
        if let Some(start) = &start {
            git.head(&folder)
                .map_err(|why| usage(said(why)))
                .and_then(|head| start.keep_solved(ctx, &key, &head))
                .or_log("solved conflict note");
        }
        if let Some(base) = start.and_then(|from| from.base().map(String::from)) {
            self.rebases
                .checkouts()
                .clone_fetch(&repo, &[&base])
                .map_err(usage)?;
        }
        let picture = ctx.picture(&key)?;
        let ran = Rebase {
            rebases: self.rebases,
            repo: &repo,
            pr,
            folder: &folder,
            picture: &picture,
        }
        .ended(ctx, "conflict", &job, None)?;
        let head = git
            .head(&folder)
            .map(|sha| sha.to_string())
            .unwrap_or_default();
        Ok(ConflictRule::solved_message(&ran, &head))
    }

    pub fn call(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        git: &dyn Git,
        pr: &PrKey,
        why: &str,
        folder: Option<&str>,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        let (job, _) = Self::job_of(ctx, &key)?;
        let folder = Self::place(state_dir, &key, folder)?;
        Rebase::repo_of(state_dir, &key, None)?;
        if git.rebasing(&folder) {
            git.rebase_abort(&folder).or_log("rebase abort");
        }
        prw_sessions::called::Called { pr: &key, why }.keep(ctx)?;
        let decision = ConflictRule::decide_call(&key);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        log::action(&format!("{key}: conflict: your call: {why}"));
        PullRequest::done(ctx, &key, Pr::YourCall.id(), &job)?;
        Ok(format!("{key}: your call: {why}\n"))
    }
}

#[cfg(test)]
#[path = "tests/conflict.rs"]
mod tests;
