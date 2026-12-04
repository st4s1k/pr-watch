use std::path::Path;

use prw_core::git;
use prw_core::gitcli::GitCli;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{keep, log, paths};
use prw_sessions::now::Transcript;
use prw_sessions::record::Record;
use prw_usage::units;

use crate::firstpr::FirstPr;
use crate::ticket::Ticket;
use crate::work::Work;

const NOTE: &str = "ticket-base";
const WORKING: [&str; 2] = ["build", "test"];

const NEXT_STEP: &str = "Make your change fit and end your turn: PR Watch tries again at each check. Stage only after it says your folder moved.";

const BETWEEN_TURNS: [&str; 2] = ["stop", "idle"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnBase {
    Stayed,
    Moved { base: String, short: String },
    NotMoved { base: String, why: String },
}

impl OnBase {
    pub fn line(&self) -> Option<String> {
        match self {
            OnBase::Stayed => None,
            OnBase::Moved { base, short } => Some(format!(
                "Your folder moved to origin/{base} at {short}. Your changes are kept."
            )),
            OnBase::NotMoved { base, why } => Some(format!(
                "Your folder was not put on origin/{base}. {}. {NEXT_STEP}",
                Self::reason(why)
            )),
        }
    }
}

impl OnBase {
    fn reason(why: &str) -> String {
        let kept: Vec<&str> = why
            .lines()
            .filter(|line| !line.trim_start().starts_with("Recorded preimage"))
            .collect();
        kept.join(" ").trim().trim_end_matches('.').to_string()
    }

    pub fn put(work: &Work, conn: &mut Connection, key: &str, base: &str, carry: bool) -> OnBase {
        if work.folder.is_empty() {
            return OnBase::Stayed;
        }
        let target = format!("origin/{base}");
        let said = keep::Keep::on(conn).note_get(NOTE, key).ok().flatten();
        let tried = Try {
            folder: Path::new(&work.folder),
            target: &target,
            carry,
        }
        .run();
        let answer = match tried {
            Ok(answer) => answer,
            Err((mark, why)) => {
                if carry && said.as_deref() == Some(&mark) {
                    return OnBase::Stayed;
                }
                let _ = keep::Keep::on(conn).note_put(NOTE, key, &mark);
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

    pub fn start_line(state_dir: &StateDir, conn: &mut Connection, key: &str) -> Option<String> {
        let base = FirstPr::base_named(state_dir, key)?;
        let here = Work::of(conn, key)?;
        Some(OnBase::put(&here, conn, key, &base, false))
            .filter(|answer| matches!(answer, OnBase::NotMoved { .. }))
            .and_then(|answer| answer.line())
    }

    pub fn follow(state_dir: &StateDir, conn: &mut Connection) -> Vec<String> {
        let mut lines = Vec::new();
        let logs = units::all_logs();
        let live: Vec<Record> = Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| {
                one.kind == Kind::Build
                    && BETWEEN_TURNS.iter().any(|word| *word == one.event)
                    && !units::log_in(&logs, &one.claude).is_some_and(|path| {
                        Transcript::at(&path.to_string_lossy()).runs_in_background(one.began)
                    })
            })
            .collect();
        for session in live {
            let step = Ticket::of(conn, paths::ticket_of(&session.key))
                .step_word()
                .unwrap_or_default();
            let (Some(base), Some(here)) = (
                Some(&step)
                    .filter(|step| WORKING.iter().any(|word| word == step))
                    .and_then(|_| FirstPr::base_named(state_dir, &session.key)),
                Work::of(conn, &session.key),
            ) else {
                continue;
            };
            let Some(line) = OnBase::put(&here, conn, &session.key, &base, true).line() else {
                continue;
            };
            let _ = Ticket::tell_session(state_dir, conn, &session, &line);
            lines.push(format!("{}: {line}", session.key));
        }
        lines
    }
}

struct Try<'a> {
    folder: &'a Path,
    target: &'a str,
    carry: bool,
}

type Tried = Result<OnBase, (String, String)>;

impl Try<'_> {
    fn run(&self) -> Tried {
        let git = GitCli::find().map_err(|why| fail(&why.to_string()))?;
        let marked = if self.carry {
            let run = |args: &[&str]| git.run(self.folder, args).map_err(git::said);
            run(&["diff", "--name-only", "--diff-filter=A"]).unwrap_or_default()
        } else {
            String::new()
        };
        let marked: Vec<&str> = marked.lines().filter(|path| !path.is_empty()).collect();
        if !marked.is_empty() {
            let mut args = vec!["rm", "--cached", "--quiet", "--"];
            args.extend(&marked);
            git.run(self.folder, &args)
                .map_err(|said| fail(&git::said(said)))?;
        }
        let tried = self.move_onto(&git);
        if !marked.is_empty() {
            let mut args = vec!["add", "-N", "--"];
            args.extend(&marked);
            let _ = git.run(self.folder, &args);
        }
        tried
    }

    fn move_onto(&self, git: &GitCli) -> Tried {
        let run = |args: &[&str]| git.run(self.folder, args).map_err(git::said);
        let base = self.target.strip_prefix("origin/").unwrap_or(self.target);
        run(&["fetch", "--quiet", "--prune", "origin"])
            .map_err(|said| fail(&format!("The fetch failed. {said}")))?;
        let sha = run(&["rev-parse", "--verify", "--quiet", self.target])
            .map_err(|_| fail(&format!("{base} is not a branch on origin")))?;
        let head = run(&["rev-parse", "HEAD"]).map_err(|said| fail(&said))?;
        if head == sha {
            return Ok(OnBase::Stayed);
        }
        let not_moved = |why: String| Err((sha.clone(), why));
        let dirty = !run(&["status", "--porcelain", "--untracked-files=no"])
            .map_err(|said| fail(&said))?
            .is_empty();
        if dirty && !self.carry {
            return not_moved("It has a change that is not committed".into());
        }
        let on_origin =
            || run(&["branch", "--remotes", "--contains", "HEAD"]).is_ok_and(|out| !out.is_empty());
        if run(&["merge-base", "--is-ancestor", "HEAD", self.target]).is_err() && !on_origin() {
            return not_moved(format!("Its HEAD is not behind {}", self.target));
        }
        let detach = &["checkout", "--quiet", "--detach", self.target];
        if !dirty {
            run(detach).map_err(|said| fail(&said))?;
        } else {
            run(&["stash", "push", "--quiet"]).map_err(|said| fail(&said))?;
            let carried = run(detach).and_then(|_| run(&["stash", "pop", "--quiet", "--index"]));
            if let Err(said) = carried {
                let _ = run(&["checkout", "--quiet", "--force", "--detach", &head]);
                let _ = run(&["stash", "pop", "--quiet", "--index"]);
                return not_moved(format!(
                    "Its change does not fit on {}. {said}",
                    self.target
                ));
            }
        }
        let short = run(&["rev-parse", "--short", &sha]).unwrap_or(sha);
        Ok(OnBase::Moved {
            base: base.into(),
            short,
        })
    }
}

fn fail(why: &str) -> (String, String) {
    (why.to_string(), why.to_string())
}
