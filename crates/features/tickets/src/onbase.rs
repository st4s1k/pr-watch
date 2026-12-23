use std::collections::HashMap;
use std::path::Path;

use prw_core::cli::log::SessionLog;
use prw_core::git::{self, Files, Git};
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::now::Transcript;
use prw_sessions::record::Record;
use prw_sessions::SessionKey;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::CommitSha;

use crate::firstpr::FirstPr;
use crate::heard::Heard;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::work::Work;

const NOTE: &str = "ticket-base";
const HELD: &str = "ticket-base-held";
const WORKING: [&str; 2] = ["build", "test"];

const NEXT_STEP: &str = "Make your change fit and end your turn: PR Watch tries again at each check. Stage only after it says your folder moved.";

const BETWEEN_TURNS: [&str; 2] = ["stop", "idle"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnBase {
    Stayed,
    Moved {
        base: String,
        short: String,
        commits: usize,
        staged: bool,
    },
    NotMoved {
        base: String,
        why: String,
    },
}

impl OnBase {
    pub fn line(&self) -> Option<String> {
        match self {
            OnBase::Stayed => None,
            OnBase::Moved {
                base,
                short,
                commits,
                staged,
            } => Some(format!(
                "Your folder moved to origin/{base} at {short}.{}",
                Self::kept(*commits, *staged)
            )),
            OnBase::NotMoved { base, why } => Some(format!(
                "Your folder was not put on origin/{base}. {}. {NEXT_STEP}",
                Self::reason(why)
            )),
        }
    }
}

impl OnBase {
    fn kept(commits: usize, staged: bool) -> String {
        let what = match commits {
            0 => String::new(),
            1 => "1 commit".to_string(),
            many => format!("{many} commits"),
        };
        match (commits, staged) {
            (0, false) => String::new(),
            (0, true) => " Your staged files are kept.".into(),
            (1, false) => format!(" {what} is kept."),
            (_, false) => format!(" {what} are kept."),
            (_, true) => format!(" {what} and your staged files are kept."),
        }
    }

    fn reason(why: &str) -> String {
        let kept: Vec<&str> = why
            .lines()
            .filter(|line| !line.trim_start().starts_with("Recorded preimage"))
            .collect();
        kept.join(" ").trim().trim_end_matches('.').to_string()
    }

    pub(crate) fn holds_only_a_replaced_base_tip(
        git: &dyn Git,
        folder: &Path,
        target: &str,
    ) -> Result<bool, prw_core::git::Failed> {
        let on_one_line =
            git.is_ancestor(folder, target, "HEAD") || git.is_ancestor(folder, "HEAD", target);
        if on_one_line {
            return Ok(false);
        }
        Ok(git.fork_point(folder, target)? == Some(git.head(folder)?))
    }

    pub fn put(
        work: &Work,
        conn: &mut Db,
        git: Option<&dyn Git>,
        key: &str,
        base: &str,
        carry: bool,
    ) -> OnBase {
        Self::put_in(work, &Direct::on(conn), git, key, base, carry)
    }

    pub fn put_in(
        work: &Work,
        lane: &impl Lane,
        git: Option<&dyn Git>,
        key: &str,
        base: &str,
        carry: bool,
    ) -> OnBase {
        if work.folder.is_empty() {
            return OnBase::Stayed;
        }
        let target = format!("origin/{base}");
        let said = lane
            .read(|conn| keep::Keep::on(conn).note_get(NOTE, key).ok().flatten())
            .ok()
            .flatten();
        let tried = Try {
            folder: Path::new(&work.folder),
            git,
            target: &target,
            carry,
            holds: Holds::Commits { delivered: None },
        }
        .run();
        let answer = match tried {
            Ok(answer) => answer,
            Err(NotMoved { mark, why }) => {
                if carry && said.as_deref() == Some(&mark) {
                    return OnBase::Stayed;
                }
                let own = key.to_string();
                lane.write(move |conn| {
                    keep::Keep::on(conn)
                        .note_put(NOTE, &own, &mark)
                        .or_log("on-base mark");
                })
                .or_log("on-base mark");
                OnBase::NotMoved {
                    base: base.into(),
                    why,
                }
            }
        };
        match &answer {
            OnBase::Moved { short, .. } => log::action(&format!(
                "tickets: {key}: folder moved to {target} at {short}"
            )),
            OnBase::NotMoved { why, .. } => log::action(&format!(
                "tickets: {key}: folder not put on {target}: {why}"
            )),
            OnBase::Stayed => {}
        }
        answer
    }

    pub fn start_line_in(
        state_dir: &StateDir,
        lane: &impl Lane,
        git: Option<&dyn Git>,
        key: &str,
    ) -> Option<String> {
        let base = FirstPr::base_named(state_dir, key)?;
        let here = lane.read(|conn| Work::of(conn, key)).ok().flatten()?;
        Some(OnBase::put_in(&here, lane, git, key, &base, false))
            .filter(|answer| matches!(answer, OnBase::NotMoved { .. }))
            .and_then(|answer| answer.line())
    }

    fn is_ready(one: &Record) -> bool {
        BETWEEN_TURNS.iter().any(|word| *word == one.event)
            && !one
                .conversation
                .as_ref()
                .and_then(|id| SessionLog::of(one.cli, Path::new(&one.folder), id))
                .is_some_and(|log| {
                    Transcript::for_cli(one.cli, &log.path().to_string_lossy())
                        .runs_in_background(one.began)
                })
    }

    fn is_working(conn: &Db, key: &SessionKey) -> Result<bool, Failure> {
        let ticket_key = key
            .ticket()
            .map_or_else(|| key.to_string(), ToString::to_string);
        Ok(Ticket::read(conn, &ticket_key)?
            .step_word()
            .is_some_and(|step| WORKING.iter().any(|word| word == &step)))
    }

    fn hold(conn: &Db, key: &str, line: &str) {
        let keep = keep::Keep::on(conn);
        let next = match keep.note_get(HELD, key).ok().flatten() {
            Some(older) if !older.is_empty() => format!("{older}\n{line}"),
            _ => line.to_string(),
        };
        keep.note_put(HELD, key, &next).or_log("held base note");
    }

    fn already_on_newest_main(
        git: Option<&dyn Git>,
        folder: &Path,
        repo: &str,
        base: &str,
        main_shas: Option<&HashMap<String, CommitSha>>,
    ) -> bool {
        if base != prw_pr::mainred::BRANCH {
            return false;
        }
        let (Some(git), Some(known)) = (git, main_shas.and_then(|map| map.get(repo))) else {
            return false;
        };
        let target = format!("origin/{base}");
        git.resolve(folder, &target).as_ref() == Some(known)
            && git.is_ancestor(folder, &target, "HEAD")
    }

    pub fn follow(
        conn: &mut Db,
        run: &TicketRun<'_>,
        main_shas: Option<&HashMap<String, CommitSha>>,
    ) -> Vec<String> {
        let state_dir = run.state_dir;
        let mut lines = Vec::new();
        let all_live = match Record::live(conn) {
            Ok(records) => records,
            Err(why) => {
                Err::<(), _>(why).or_log("on-base sessions");
                return lines;
            }
        };
        let builds: Vec<Record> = all_live
            .into_iter()
            .filter(|one| one.kind == Kind::Build)
            .collect();
        let ready: Vec<&Record> = builds.iter().filter(|one| Self::is_ready(one)).collect();
        for (key, line) in keep::Keep::on(conn).notes(HELD).unwrap_or_default() {
            if let Some(session) = ready.iter().find(|one| one.key.to_string() == key) {
                match run.tell_session(conn, session, &line) {
                    Ok(Heard::Typed(_)) => keep::Keep::on(conn)
                        .note_del(HELD, &key)
                        .or_log("held base note"),
                    Ok(Heard::Waits(..)) => {}
                    Err(why) => Err::<(), _>(why).or_log("tell session"),
                }
            } else {
                let parsed = SessionKey::parse(&key);
                let alive = builds.iter().any(|one| one.key.to_string() == key);
                if alive {
                    continue;
                }
                match Self::is_working(conn, &parsed) {
                    Ok(true) => {}
                    Ok(false) => keep::Keep::on(conn)
                        .note_del(HELD, &key)
                        .or_log("held base note"),
                    Err(why) => log::action(&format!(
                        "tickets: {key}: the line about its moved folder is kept: its step could not be read: {why}"
                    )),
                }
            }
        }
        for session in ready {
            let key_str = session.key.to_string();
            match Self::is_working(conn, &session.key) {
                Ok(true) => {}
                Ok(false) => continue,
                Err(why) => {
                    log::action(&format!(
                        "tickets: {key_str}: its folder is not moved in this check: its step could not be read: {why}"
                    ));
                    continue;
                }
            }
            let (Some(base), Some(here)) = (
                FirstPr::base_named(state_dir, &key_str),
                Work::of(conn, &key_str),
            ) else {
                continue;
            };
            if Self::already_on_newest_main(
                run.git,
                Path::new(&here.folder),
                &here.repo,
                &base,
                main_shas,
            ) {
                continue;
            }
            let Some(line) = OnBase::put(&here, conn, run.git, &key_str, &base, true).line() else {
                continue;
            };
            match run.tell_session(conn, session, &line) {
                Ok(Heard::Typed(_)) => {}
                Ok(Heard::Waits(..)) => Self::hold(conn, &key_str, &line),
                Err(why) => {
                    Err::<(), _>(why).or_log("tell session");
                    Self::hold(conn, &key_str, &line);
                }
            }
            lines.push(format!("{key_str}: {line}"));
        }
        lines
    }
}

pub(crate) enum Holds {
    Commits { delivered: Option<String> },
    StagedFilesOnly,
}

pub(crate) struct Try<'a> {
    pub(crate) folder: &'a Path,
    pub(crate) git: Option<&'a dyn Git>,
    pub(crate) target: &'a str,
    pub(crate) carry: bool,
    pub(crate) holds: Holds,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NotMoved {
    mark: String,
    pub(crate) why: String,
}

pub(crate) type Tried = Result<OnBase, NotMoved>;

impl Try<'_> {
    pub(crate) fn run(&self) -> Tried {
        let git = self
            .git
            .ok_or_else(|| fail(&prw_core::GitError::NoGit.to_string()))?;
        let marked = if self.carry {
            git.intent_to_add(self.folder).unwrap_or_default()
        } else {
            Vec::new()
        };
        if !marked.is_empty() {
            git.unstage_paths(self.folder, &marked)
                .map_err(|said| fail(&git::said(said)))?;
        }
        let tried = self.move_onto(git);
        if !marked.is_empty() {
            git.add_intent(self.folder, &marked)
                .or_log("git add intent");
        }
        tried
    }

    fn move_onto(&self, git: &dyn Git) -> Tried {
        let base = self.target.strip_prefix("origin/").unwrap_or(self.target);
        git.fetch_prune(self.folder)
            .map_err(|said| fail(&format!("The fetch failed. {}", git::said(said))))?;
        let sha = git
            .resolve(self.folder, self.target)
            .ok_or_else(|| fail(&format!("{base} is not a branch on origin")))?;
        let head = git
            .head(self.folder)
            .map_err(|said| fail(&git::said(said)))?;
        if git.is_ancestor(self.folder, self.target, "HEAD") {
            return Ok(OnBase::Stayed);
        }
        let not_moved = |why: String| {
            Err(NotMoved {
                mark: sha.to_string(),
                why,
            })
        };
        if git.rebasing(self.folder) {
            return not_moved("A rebase is open in it. Finish it or abort it".into());
        }
        let dirty = !git
            .files(self.folder, Files::Tracked)
            .map_err(|said| fail(&git::said(said)))?
            .is_empty();
        if dirty && !self.carry {
            return not_moved("It has a change that is not committed".into());
        }
        let ahead = git
            .cherry_ahead(self.folder, self.target)
            .map_err(|said| fail(&git::said(said)))?;
        let replaced = ahead
            && matches!(self.holds, Holds::Commits { .. })
            && OnBase::holds_only_a_replaced_base_tip(git, self.folder, self.target)
                .map_err(|said| fail(&git::said(said)))?;
        let holds = if replaced {
            &Holds::StagedFilesOnly
        } else {
            &self.holds
        };
        if let Err(why) = self.shift(git, head.as_str(), ahead, dirty, holds) {
            return not_moved(why.to_string());
        }
        let short = git
            .short_sha(self.folder, sha.as_str())
            .unwrap_or_else(|_| sha.short())
            .to_string();
        let commits = git.count(self.folder, self.target, "HEAD").unwrap_or(0) as usize;
        let staged = git
            .files(self.folder, Files::Tracked)
            .is_ok_and(|files| !files.is_empty());
        Ok(OnBase::Moved {
            base: base.into(),
            short,
            commits,
            staged,
        })
    }

    fn shift(
        &self,
        git: &dyn Git,
        head: &str,
        ahead: bool,
        dirty: bool,
        holds: &Holds,
    ) -> Result<(), crate::Error> {
        let target = self.target;
        let aside = if dirty {
            git.set_aside(self.folder, prw_core::git::SetAside::Tracked)
                .map_err(|said| crate::Error::Refused(git::said(said)))?
        } else {
            None
        };
        let moved = match holds {
            Holds::Commits { delivered } if ahead => git
                .rebase_onto(self.folder, target, delivered.clone())
                .map_err(|said| {
                    let stopped = git
                        .short_sha(self.folder, "REBASE_HEAD")
                        .or_else(|_| git.short_sha(self.folder, head))
                        .map(|sha| sha.to_string())
                        .unwrap_or_default();
                    git.rebase_abort(self.folder).or_log("rebase abort");
                    if let Some(aside) = aside.as_ref() {
                        git.bring_back(self.folder, aside, true).or_log("stash pop");
                    }
                    crate::Error::Refused(format!(
                        "Its commit {stopped} does not fit on {target}: {}",
                        git::said(said)
                    ))
                }),
            Holds::Commits { .. } | Holds::StagedFilesOnly => {
                git.detach(self.folder, target).map_err(|said| {
                    if let Some(aside) = aside.as_ref() {
                        git.bring_back(self.folder, aside, true).or_log("stash pop");
                    }
                    crate::Error::Refused(git::said(said))
                })
            }
        };
        moved?;
        let popped = match aside.as_ref() {
            Some(aside) => git.bring_back(self.folder, aside, true),
            None => Ok(()),
        };
        if let Err(said) = popped {
            if let Err(reset_err) = git.reset_hard_to(self.folder, head) {
                let why = format!(
                    "Its change does not fit on {target} ({}), and reset_hard_to failed in {}: {}",
                    git::said(said),
                    self.folder.display(),
                    git::said(reset_err)
                );
                log::action(&format!(
                    "save failed (reset_hard_to) in {}: {why}",
                    self.folder.display()
                ));
                return Err(crate::Error::Refused(why));
            }
            if let Some(aside) = aside.as_ref() {
                git.bring_back(self.folder, aside, true).or_log("stash pop");
            }
            return Err(crate::Error::Refused(format!(
                "Its change does not fit on {target}. {}",
                git::said(said)
            )));
        }
        Ok(())
    }
}

fn fail(why: &str) -> NotMoved {
    NotMoved {
        mark: why.to_string(),
        why: why.to_string(),
    }
}

#[cfg(test)]
#[path = "tests/onbase.rs"]
mod tests;
