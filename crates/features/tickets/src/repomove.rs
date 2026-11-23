//! A ticket's work moved to another watched repo: a checkout there, the work kept, the session's conversation going on in
//! the new folder. Asked by your yes to "Move to <repo>?" or by the session itself (`prw repo`).

use crate::Error;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_sessions::launch::Launcher;
use prw_sessions::{end::End, options::Job, record::Record};

use crate::ticket::Ticket;
use crate::words::Words;
use crate::work::Work;

/// How a moved session starts again: by this process, or by a helper that outlives the session that called us (the
/// session cannot end its own host and go on).
pub enum Restart {
    Now,
    Detached,
}

impl Restart {
    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    fn run(&self, state_dir: &StateDir, id: &str, text: &str) -> Result<(), Error> {
        match self {
            Restart::Now => {
                let mut conn = prw_core::store::open(&state_dir.db())?;
                let session = Record::get(&conn, id)?
                    .ok_or_else(|| Error::Refused(format!("no session {id} is kept")))?;
                End::of(state_dir).close(&mut conn, &session)?;
                Launcher::of(state_dir)
                    .resume_with(id, text)
                    .map_err(Error::from)
            }
            Restart::Detached => {
                let mut command =
                    std::process::Command::new(std::env::current_exe().map_err(|why| {
                        Error::Io {
                            step: "the prw program is not found",
                            why,
                        }
                    })?);
                command
                    .args(["sessions", "restart", id, text])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                #[cfg(unix)]
                std::os::unix::process::CommandExt::process_group(&mut command, 0);
                command
                    .spawn()
                    .map(|_| ())
                    .map_err(|why| Error::Refused(format!("the move cannot start: {why}")))
            }
        }
    }
}

/// A ticket's work moved to another watched repo.
pub struct RepoMove;

impl RepoMove {
    /// Moves `key`'s work to the watched repo `name`: a checkout there, the work kept, the session's conversation going on
    /// in the new folder. The old folder stays as it is.
    pub fn run(
        state_dir: &StateDir,
        conn: &mut Connection,
        key: &str,
        name: &str,
        how: &Restart,
    ) -> Result<String, Error> {
        Words { session: "", key }.move_check(state_dir, conn, name)?;
        let session = Ticket::of(conn, key)
            .last_session(conn)
            .ok_or_else(|| Error::NoSessionWorks(key.to_string()))?;
        let folder = Work::checkout(state_dir, name, key)?.unwrap_or_default();
        // first: a name that cannot be given stops the move before anything else changes
        let id = Self::renamed(conn, &session, name)?;
        Work {
            repo: name.into(),
            folder: folder.clone(),
            branch: Work::of(conn, key)
                .map(|old| old.branch)
                .unwrap_or_default(),
        }
        .keep(conn, key)?;
        Record::retarget(conn, &id, session.kind, &folder)?;
        let line = Words::moved_line(name);
        how.run(
            state_dir,
            &id,
            &format!("{line} Your folder is now {folder}: go on there."),
        )?;
        Ok(line)
    }

    /// The session renamed for the repo it moves to (`Job::name`): its id, and every record that keys on it.
    fn renamed(conn: &mut Connection, session: &Record, repo: &str) -> Result<String, Error> {
        let pr = session
            .pr
            .parse::<prw_core::prkey::PrKey>()
            .map_or(String::new(), |pr| pr.number().to_string());
        let id = Job {
            kind: session.kind,
            repo,
            pr: &pr,
            ticket: &session.key,
            folder: None,
            input: "",
            short: false,
        }
        .name();
        Record::rename(conn, &session.id, &id)?;
        Ok(id)
    }
}
