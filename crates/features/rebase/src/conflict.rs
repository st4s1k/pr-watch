//! Conflicts with main, owned by the conflict session (kind conflict, pr-conflict) when Solve conflicts is on. The
//! rebase stops in the PR's worktree and the session solves the files there; its words end the job: `prw
//! conflicts-solved` (the app continues the rebase and pushes with a lease) and `prw conflicts-call` (your call).
use std::path::PathBuf;

use prw_core::checkouts::Checkouts;
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Failure};
use prw_pr::engine::Ctx;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::stopped::Stopped;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::Job;
use prw_sessions::{owner::Owner, record::Record};

use crate::attempt::Attempt;
use crate::rebase::{Ran, Rebase};
use crate::start::Start;
use crate::unsaved::Worktree;
use crate::Error;

/// The conflict session's job on a PR: its start, its two words and the press that starts it.
pub struct ConflictJob;

impl ConflictJob {
    /// The job the conflict session runs on `key` (its id), or why none runs.
    fn job_of(ctx: &Ctx, key: &str) -> Result<String, Failure> {
        let pr = PullRequest::load(ctx, key)?;
        if pr.is_solving_conflict() {
            Ok(pr.into_kept().job)
        } else {
            Err(refused(format!(
                "no conflict job runs on {key}: it is {}",
                ctx.word(&pr.kept().state)
            )))
        }
    }

    fn place(state_dir: &StateDir, key: &str, folder: Option<&str>) -> Result<PathBuf, Failure> {
        let pr: PrKey = key.parse()?;
        Ok(folder.map_or_else(|| Checkouts::new(state_dir).pr_worktree(&pr), PathBuf::from))
    }

    /// The words the session starts from: where the rebase stopped and what to run.
    fn brief(key: &PrKey, base: &str, files: &[String]) -> String {
        let (repo, number) = (key.repo(), key.number());
        format!(
            "PR Watch rebased {key} on {base} and it stopped. These files conflict: {}. Solve each, keeping what both sides \
             meant, run the tests, `git add` them, then run `prw conflicts-solved {repo} {number}`. If the code does not \
             say which side wins, run `prw conflicts-call {repo} {number} \"<why>\"`.",
            files.join(", ")
        )
    }

    /// Start the conflict session of `key`: the rebase is tried in its worktree first (git replays what `rerere` knows,
    /// and a clean one is pushed at once); a stopped one is the session's to solve. Says what it did.
    pub fn start(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<String, Error> {
        let job = Self::job_of(ctx, key)?;
        let picture = ctx.picture(key)?;
        if let Some(claim) =
            Owner::of(key, &picture.ticket, &picture.branch).held(ctx.conn, state_dir)
        {
            return Err(Error::Held(claim));
        }
        let (repo, git, pr) = Rebase::tools(state_dir, key)?;
        let mut folder = Checkouts::new(state_dir).pr_worktree(&pr);
        if !git.rebasing(&folder) {
            folder = Worktree { state_dir, pr: &pr }.ensure(ctx, &repo, &picture)?;
            Checkouts::new(state_dir).clone_fetch(&git, &repo, &[&picture.base])?;
            let upstream = format!("refs/remotes/origin/{}", picture.base);
            Start::keep_now(ctx, &git, &folder, key, &picture.head, &upstream)?;
            if Attempt::start(&git, &folder, &upstream, None)? == Attempt::Clean {
                let rebase = Rebase {
                    state_dir,
                    repo: &repo,
                    git: &git,
                    pr: &pr,
                    folder: &folder,
                    picture: &picture,
                };
                let ran = rebase.ended(ctx, "conflict", &job, None);
                return match ran? {
                    Ran::Done(_, said) => Ok(format!("git replayed the resolution: {said}")),
                    Ran::Waits(why) | Ran::Skipped(why) => Ok(why),
                };
            }
        }
        let files = Stopped(&folder).unmerged(&git)?;
        let number_text = pr.number().to_string();
        let text = Self::brief(&pr, &picture.base, &files);
        let job = Job {
            kind: Kind::Conflict,
            repo: &repo.name,
            pr: &number_text,
            ticket: &picture.ticket,
            folder: Some(folder),
            input: &text,
            short: false,
        };
        let tree = Worktree { state_dir, pr: &pr };
        let mut started = Launcher::of(state_dir).start(&job)?;
        let of_conflict = |ctx: &Ctx, id: &str| {
            let found = Record::get(ctx.conn, id).ok().flatten();
            found.is_some_and(|session| session.kind == Kind::Conflict)
        };
        if let Started::Has(holder) = &started {
            if !of_conflict(ctx, holder) && tree.made_way(ctx, holder)? {
                started = Launcher::of(state_dir).start(&job)?;
            }
        }
        match started {
            Started::Started(id) => Ok(format!("the conflict session {id} started")),
            Started::Has(id) if of_conflict(ctx, &id) => Ok(format!("{id} holds it already")),
            Started::Has(id) => Err(Error::HeldBy {
                id,
                key: key.into(),
            }),
        }
    }

    /// Solve on a conflict's row: a PR of yours in Conflicts with main gets its conflict session now, though the switch
    /// that starts it by itself is off. `(ok, message)` in the toast's words.
    pub fn press(ctx: &mut Ctx, state_dir: &StateDir, pr: &PrKey) -> (bool, String) {
        let (key, toast) = (pr.to_string(), pr.shown());
        if !ctx.picture(&key).is_ok_and(|picture| picture.mine) {
            return (false, format!("{toast} is not one of your open PRs"));
        }
        match Self::start(ctx, state_dir, &key) {
            Ok(said) => (true, format!("{toast}: {said}")),
            Err(why) => (false, format!("{toast}: {why}")),
        }
    }

    /// `prw conflicts-solved <repo> <pr>`: the session solved and staged the files. The app continues the rebase and
    /// pushes with a lease. One line: pushed, the files still in conflict, or why nothing was pushed.
    pub fn solved(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        folder: Option<&str>,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        let job = Self::job_of(ctx, &key)?;
        let folder = Self::place(state_dir, &key, folder)?;
        let (repo, git, _) = Rebase::tools(state_dir, &key)?;
        if !git.rebasing(&folder) {
            return Err(refused(format!(
                "no rebase is stopped in {}: nothing to continue",
                folder.display()
            )));
        }
        if let Attempt::Stopped(files) =
            Attempt::carry_on(&git, &folder).map_err(|why| usage(why.to_string()))?
        {
            return Ok(format!(
                "conflicts in {}: solve them, `git add` each, then run this again\n",
                files.join(", ")
            ));
        }
        // The base may have moved while the session worked: ask GitHub again before the push.
        if let Some(base) = Start::read(ctx, &key).and_then(|from| {
            from.upstream
                .strip_prefix("refs/remotes/origin/")
                .map(String::from)
        }) {
            Checkouts::new(state_dir)
                .clone_fetch(&git, &repo, &[&base])
                .map_err(usage)?;
        }
        let picture = ctx.picture(&key)?;
        let ran = Rebase {
            state_dir,
            repo: &repo,
            git: &git,
            pr,
            folder: &folder,
            picture: &picture,
        }
        .ended(ctx, "conflict", &job, None)?;
        let head = git
            .run(&folder, &["rev-parse", "--short", "HEAD"])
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

    /// `prw conflicts-call <repo> <pr> <why>`: not the session's to settle. The stopped rebase is given up and the PR is
    /// your call.
    pub fn call(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        why: &str,
        folder: Option<&str>,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        let job = Self::job_of(ctx, &key)?;
        let folder = Self::place(state_dir, &key, folder)?;
        let (_, git, _) = Rebase::tools(state_dir, &key)?;
        if git.rebasing(&folder) {
            let _ = git.run(&folder, &["rebase", "--abort"]);
        }
        prw_sessions::called::Called { pr: &key, why }.keep(ctx)?;
        Start::clear(ctx, &key)?;
        log::action(&format!("{key}: conflict: your call: {why}"));
        PullRequest::done(ctx, &key, Pr::YourCall.id(), &job)?;
        Ok(format!("{key}: your call: {why}\n"))
    }
}
