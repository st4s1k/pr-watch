use std::path::PathBuf;

use prw_core::git::Git;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_pr::engine::{Ctx, CONFLICT_UNMERGED};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::stopped::Stopped;
use prw_sessions::launch::Started;
use prw_sessions::options::{Job, Pass};
use prw_sessions::{owner::Owner, record::Record, SessionKey};
use prw_store::keep;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::attempt::Attempt;
use crate::rebase::{By, Ran, Rebase};
use crate::rebases::Rebases;
use crate::start::Start;
use crate::turn::Turn;
use crate::Error;

pub struct ConflictJob<'a> {
    pub rebases: Rebases<'a>,
}

struct Looked {
    job: String,
    version: i64,
    picture: Picture,
}

impl<'a> ConflictJob<'a> {
    pub fn of(rebases: Rebases<'a>) -> ConflictJob<'a> {
        ConflictJob { rebases }
    }

    fn job_of(ctx: &Ctx, key: &str) -> Result<(String, i64), Failure> {
        let pr = PullRequest::load(ctx, key)?;
        if pr.is_solving_conflict() {
            Ok((pr.version(), pr.into_kept().job)).map(|(version, job)| (job, version))
        } else {
            Err(refused(format!(
                "no conflict job runs on {key}: it is {}",
                ctx.word(&pr.kept().state)
            )))
        }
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
        let (repo, number) = (key.repo(), key.number());
        format!(
            "PR Watch rebased {key} on {base} and it stopped. These files conflict: {}. Solve each, keeping what both sides \
             meant, run the tests, `git add` them, then run `ticket-workflow conflicts-solved {repo} {number}`. If the code does not \
             say which side wins, run `ticket-workflow conflicts-call {repo} {number} \"<why>\"`.",
            files.join(", ")
        )
    }

    pub fn start(&self, ctx: &mut Ctx, key: &str) -> Result<String, Error> {
        self.start_in(&DirectCtx::on(ctx), key)
    }

    fn looked(&self, ctx: &Ctx, key: &str) -> Result<Result<Looked, String>, Error> {
        let (job, version) = Self::job_of(ctx, key)?;
        let picture = ctx.picture(key)?;
        let git = self.rebases.git;
        if let Some(claim) = Owner::of(key, picture.ticket.as_ref(), &picture.branch, Some(git))
            .held(ctx.conn, self.rebases.state_dir)
        {
            return Err(Error::Held(claim));
        }
        if let Some(session) = Self::live(ctx, key)? {
            return Ok(Err(format!("{} holds it already", session.id)));
        }
        Ok(Ok(Looked {
            job,
            version,
            picture,
        }))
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
        let target = rebase.target_in(
            lane,
            None,
            built_on.as_ref().map(|(k, _)| k.as_str()),
            Some(looked.version),
        )?;
        self.rebases
            .checkouts()
            .clone_fetch(repo, &[target.base.as_str()])?;
        let upstream = format!("refs/remotes/origin/{}", target.base);
        Start::keep_in(
            lane,
            git,
            &folder,
            key,
            picture.head_str(),
            &upstream,
            Some(looked.version),
        )?;
        if Attempt::start(git, &folder, &upstream, target.since.as_deref())? == Attempt::Clean {
            let ran = rebase.ended_in(lane, "conflict", &looked.job, None, Some(looked.version));
            return Ok(Err(match ran? {
                Ran::Done(_, said) => format!("git replayed the resolution: {said}"),
                Ran::Waits(why) | Ran::Skipped(why) => why,
            }));
        }
        Ok(Ok((folder, target.base)))
    }

    pub fn start_in(&self, lane: &impl CtxLane, key: &str) -> Result<String, Error> {
        let (state_dir, git) = (self.rebases.state_dir, self.rebases.git);
        let looked = match lane.read(|ctx| self.looked(ctx, key))?? {
            Ok(looked) => looked,
            Err(said) => return Ok(said),
        };
        let version = looked.version;
        let picture = &looked.picture;
        let (repo, pr) = Rebase::repo_of(state_dir, key, Some(self.rebases.host))?;
        let folder = state_dir.pr_worktree(&pr);
        let (folder, base) = if git.rebasing(&folder) {
            let from = lane.read(|ctx| Start::read(ctx, key))?;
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
        let (own, unmerged) = (
            key.to_string(),
            json!({"head": picture.head_str(), "files": files}).to_string(),
        );
        lane.write(move |ctx| {
            PullRequest::assert_version(ctx, &own, version)?;
            keep::Keep::on(ctx.conn).note_put(CONFLICT_UNMERGED, &own, &unmerged)
        })??;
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
        let mut started = launcher.start(&job)?;
        let of_conflict = |id: &prw_types::SessionId| {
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
        let mine = lane.read(|ctx| ctx.picture(&key).is_ok_and(|picture| picture.mine));
        if !mine.unwrap_or(false) {
            return (false, format!("{toast} is not one of your open PRs"));
        }
        match rebases {
            Ok(rebases) => match ConflictJob::of(rebases).start_in(lane, &key) {
                Ok(said) => (true, format!("{toast}: {said}")),
                Err(why) => (false, format!("{toast}: {why}")),
            },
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
        if let Some(base) = Start::read(ctx, &key).and_then(|from| from.base().map(String::from)) {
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
            .map(|sha| Rebase::short(sha.as_str()).to_string())
            .unwrap_or_default();
        Ok(match ran {
            Ran::Done(_, "solved") => format!("pushed {head}: your job is done\n"),
            Ran::Done(_, "base moved") => {
                "not pushed: the base moved while the conflict was solved; the next check rebases again\n".into()
            }
            Ran::Done(_, "no start head") => {
                "not pushed: this rebase began before PR Watch kept its start head; the next check rebases again\n".into()
            }
            Ran::Waits(why) | Ran::Skipped(why) => format!("not pushed: {why}\n"),
            Ran::Done(..) => {
                "not pushed: someone pushed to the branch meanwhile, PR Watch asks your user\n".into()
            }
        })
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
        Start::clear(ctx, &key)?;
        log::action(&format!("{key}: conflict: your call: {why}"));
        PullRequest::done(ctx, &key, Pr::YourCall.id(), &job)?;
        Ok(format!("{key}: your call: {why}\n"))
    }
}

#[cfg(test)]
#[path = "tests/conflict.rs"]
mod tests;
