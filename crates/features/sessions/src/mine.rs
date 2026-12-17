use crate::Error;
use std::path::Path;

use prw_core::programs::Programs;
use prw_core::session::{env, start, Kind};
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_store::store;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::{clock, SessionId};

use crate::end::End;
use crate::options::{Job, Pass};
use crate::record::{Claim, Record};
use crate::Session;

pub struct Mine<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    jira: Option<&'a dyn TicketBoard>,
    folder: &'a Path,
    prompt: &'a str,
    page: Option<&'a Path>,
}

impl<'a> Mine<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        jira: Option<&'a dyn TicketBoard>,
        folder: &'a Path,
        prompt: &'a str,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            jira,
            folder,
            prompt,
            page: None,
        }
    }

    #[must_use]
    pub fn with_page(self, page: &'a Path) -> Self {
        Self {
            page: Some(page),
            ..self
        }
    }

    pub fn open(&self, pr: &PrKey) -> Result<SessionId, Error> {
        let id: SessionId = format!(
            "{}-{}-{}",
            pr.repo().to_lowercase(),
            pr.number(),
            Kind::Mine
        )
        .parse()
        .map_err(|why| Error::Stored(format!("{why}")))?;
        let mut wanted = Record::new(id);
        wanted.pr = pr.to_string();
        self.launch(wanted, "")
    }

    pub fn open_ticket(&self, key: &str, repo: &str) -> Result<SessionId, Error> {
        self.launch(Self::ticket_record(key, repo)?, key)
    }

    fn ticket_record(key: &str, repo: &str) -> Result<Record, Error> {
        let job = Job {
            kind: Kind::Mine,
            repo,
            pr: "",
            ticket: key,
            folder: None,
            input: "",
            short: false,
            pass: Pass::Full,
            model: None,
        };
        let id: SessionId = job
            .name()
            .parse()
            .map_err(|why| Error::Stored(format!("{why}")))?;
        let mut rec = Record::new(id);
        rec.key = crate::sessionkey::SessionKey::parse(key);
        Ok(rec)
    }

    fn launch(&self, wanted: Record, ticket: &str) -> Result<SessionId, Error> {
        let (state_dir, folder, prompt) = (self.state_dir, self.folder, self.prompt);
        let mut conn = store::open(&state_dir.db())?;
        End::of(state_dir, self.sessions, self.programs, self.jira).reap(&mut conn)?;
        let claude = env::claude()?;
        let now = clock::now();
        let pr = wanted.pr.clone();
        let wanted = Record {
            kind: Kind::Mine,
            job: Kind::Mine.word().into(),
            conversation: Some(env::new_claude_id()?),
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
        let session = Record::get(&conn, &id)?.ok_or_else(|| Error::NotKept(id.to_string()))?;
        let resume = resume && session.has_conversation(folder);
        let mut command = vec![
            claude.display().to_string(),
            if resume { "--resume" } else { "--session-id" }.into(),
            session
                .conversation
                .as_ref()
                .map_or("", prw_types::ConversationId::as_str)
                .to_string(),
            "--name".into(),
            id.to_string(),
        ];
        if let Some(page) = self.page {
            command.extend(prw_core::cli::launch::Launch::system_file(page));
        }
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
        match self.sessions.start(&id, &label, &setup, &command) {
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
