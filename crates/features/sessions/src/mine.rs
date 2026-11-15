//! A session of yours on a PR or a ticket: your own Claude in your folder of the repo, with a first prompt PR Watch hands it. It is
//! no job of PR Watch's: no guard, no hooks, none of PR Watch's marks, and no limit of Settings › Usage holds it. It
//! has a record (kind `mine`) so the PR or ticket knows it, the Sessions sheet lists it and the page's terminal opens it.
use crate::Error;
use std::path::Path;

use prw_core::prkey::PrKey;
use prw_core::session::start::Launch;
use prw_core::session::{env, start, Kind};
use prw_core::statedir::StateDir;
use prw_core::{clock, store};

use crate::end::End;
use crate::options::Job;
use crate::record::{Claim, Record};
use crate::Session;

/// Your sessions opened in one folder with one first prompt.
pub struct Mine<'a> {
    state_dir: &'a StateDir,
    folder: &'a Path,
    prompt: &'a str,
}

impl<'a> Mine<'a> {
    pub fn of(state_dir: &'a StateDir, folder: &'a Path, prompt: &'a str) -> Self {
        Self {
            state_dir,
            folder,
            prompt,
        }
    }

    /// Opens your session on `<repo>#<number>` in the folder with the prompt, or takes the one it had up again; returns
    /// its id.
    pub fn open(&self, pr: &PrKey) -> Result<String, Error> {
        let wanted = Record {
            id: format!(
                "{}-{}-{}",
                pr.repo().to_lowercase(),
                pr.number(),
                Kind::Mine
            ),
            pr: pr.to_string(),
            ..Record::default()
        };
        self.launch(wanted, "")
    }

    /// Opens your session on the ticket `key` (no PR yet) in the folder with the prompt, or takes the one it had up
    /// again; returns its id. A session of PR Watch's on the ticket, or yours, is a refusal. `repo` is the repo it
    /// works in.
    pub fn open_ticket(&self, key: &str, repo: &str) -> Result<String, Error> {
        self.launch(Self::ticket_record(key, repo), key)
    }

    /// The record of your session on a ticket, named as every session is (`Job::name`): `API-4725-orders-mine`.
    fn ticket_record(key: &str, repo: &str) -> Record {
        let job = Job {
            kind: Kind::Mine,
            repo,
            pr: "",
            ticket: key,
            folder: None,
            input: "",
            short: false,
        };
        Record {
            id: job.name(),
            key: key.into(),
            ..Record::default()
        }
    }

    /// Your session as `wanted` names it (its id, PR or key), started in the folder with the prompt; `ticket` labels
    /// the job.
    fn launch(&self, wanted: Record, ticket: &str) -> Result<String, Error> {
        let (state_dir, folder, prompt) = (self.state_dir, self.folder, self.prompt);
        let mut conn = store::open(&state_dir.db())?;
        End::of(state_dir).reap(&mut conn)?;
        let claude = env::claude()?;
        let now = clock::now();
        let pr = wanted.pr.clone();
        let wanted = Record {
            kind: Kind::Mine,
            job: Kind::Mine.word().into(),
            claude: env::new_claude_id()?,
            since: now,
            began: now,
            state: "starting".into(),
            folder: folder.display().to_string(),
            ..wanted
        };
        let (id, resume) = match Record::claim(&mut conn, &wanted, true)? {
            Claim::Has(_) => return Err(Error::MineRuns),
            Claim::Placed(id) => (id, false),
            Claim::Resumed(id) => (id, true),
        };
        let session = Record::get(&conn, &id)?.ok_or_else(|| Error::NotKept(id.clone()))?;
        let mut command = vec![
            claude.display().to_string(),
            if resume { "--resume" } else { "--session-id" }.into(),
            session.claude.clone(),
            "--name".into(),
            id.clone(),
        ];
        command.push(prompt.to_string());
        let setup = start::Setup {
            dir: Some(folder.to_path_buf()),
            env: Vec::new(),
            unset: env::MARKS.map(String::from).to_vec(),
        };
        let label = start::Job {
            job: Kind::Mine.word(),
            ticket,
            pr: &pr,
        };
        match Launch::new(state_dir).start(&id, &label, &setup, &command) {
            Ok(()) => Record::set_state(&mut conn, &id, Session::Working)?,
            Err(why) => {
                Record::set_state(&mut conn, &id, Session::Ended)?;
                return Err(why.into());
            }
        }
        Ok(id)
    }
}

#[cfg(test)]
#[path = "tests/mine.rs"]
mod tests;
