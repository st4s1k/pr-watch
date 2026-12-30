use std::path::Path;

use prw_core::cli::Cli;
use prw_core::git::{said, Git};
use prw_core::log;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::GitError;
use prw_store::store::{params, AsRx, Db};
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::{ConversationId, SessionId};

use super::{Record, COLUMNS};
use crate::launch::Launcher;
use crate::Error;

impl Record {
    pub fn has_conversation(&self, folder: &Path) -> bool {
        let Some(id) = self.conversation.as_ref() else {
            return false;
        };
        if self.cli.provider().info().conversation_binds_folder() {
            if self.folder.is_empty()
                || folder.as_os_str().is_empty()
                || !HostPath::same(Path::new(&self.folder), folder)
                || !Path::new(&self.folder).is_dir()
            {
                return false;
            }
            return self.cli.folder_log(folder, id).is_some();
        }
        self.cli.conversation_log(folder, id).is_some()
    }

    pub(super) fn same_folder(left: &str, right: &str) -> bool {
        match (left.is_empty(), right.is_empty()) {
            (true, true) => true,
            (false, false) => HostPath::same(Path::new(left), Path::new(right)),
            _ => false,
        }
    }

    pub fn conversation_origin_folder(
        conn: &impl AsRx,
        id: &ConversationId,
    ) -> Result<Option<String>, Error> {
        conn.as_rx()
            .query_opt(
                "SELECT folder FROM sessions WHERE claude = ?1 AND folder != '' ORDER BY since ASC, began ASC, rowid ASC LIMIT 1",
                [id],
                |row| row.get(0),
            )
            .map_err(Error::Db)
    }

    pub(crate) fn reusable_from<'a>(
        conn: &impl AsRx,
        conv: &'a ConversationId,
        target: Option<&Path>,
        cli: Cli,
    ) -> Result<Option<&'a ConversationId>, Error> {
        let existing = Self::of_conversation(conn, conv)?;
        if existing.as_ref().is_some_and(|one| one.cli != cli) {
            return Ok(None);
        }
        if !cli.provider().info().conversation_binds_folder() {
            return Ok(Some(conv));
        }
        let Some(target) = target.filter(|dir| !dir.as_os_str().is_empty()) else {
            return Ok(None);
        };
        let Some(prior) = existing.filter(|one| !one.folder.is_empty()) else {
            return Ok(None);
        };
        if !HostPath::same(Path::new(&prior.folder), target) || !target.is_dir() {
            return Ok(None);
        }
        if let Some(origin) = Self::conversation_origin_folder(conn, conv)? {
            if !HostPath::same(Path::new(&origin), target) {
                return Ok(None);
            }
        }
        Ok(cli.folder_log(target, conv).map(|_| conv))
    }

    pub(crate) fn resumable_in(&self, conn: &impl AsRx, folder: &Path) -> Result<bool, Error> {
        if !self.has_conversation(folder) {
            return Ok(false);
        }
        if !self.cli.provider().info().conversation_binds_folder() {
            return Ok(true);
        }
        let Some(conv) = self.conversation.as_ref() else {
            return Ok(false);
        };
        match Self::conversation_origin_folder(conn, conv)? {
            Some(origin) => {
                let origin = Path::new(&origin);
                Ok(HostPath::same(origin, folder) && origin.is_dir())
            }
            None => Ok(true),
        }
    }

    pub(crate) fn prepare_resume(
        &mut self,
        conn: &mut Db,
        folder: &Path,
        requested: bool,
    ) -> Result<bool, Error> {
        let resume = requested && self.resumable_in(conn, folder)?;
        if !resume
            && self.cli.provider().info().conversation_binds_folder()
            && self.conversation.is_some()
        {
            let fresh = self.cli.provider().new_session_id()?;
            Self::replace_conversation(conn, &self.id, fresh.as_ref())?;
            self.conversation = fresh;
        }
        Ok(resume)
    }

    pub fn of_conversation(conn: &impl AsRx, id: &ConversationId) -> Result<Option<Record>, Error> {
        conn.as_rx()
            .query_opt(
                &format!(
                    "SELECT {COLUMNS} FROM sessions WHERE claude = ?1 ORDER BY began DESC LIMIT 1"
                ),
                [id],
                Self::read,
            )
            .map_err(Error::Db)
    }

    pub fn set_conversation(
        conn: &mut Db,
        id: &SessionId,
        conversation: &ConversationId,
    ) -> Result<(), Error> {
        Self::replace_conversation(conn, id, Some(conversation))
    }

    pub fn replace_conversation(
        conn: &mut Db,
        id: &SessionId,
        conversation: Option<&ConversationId>,
    ) -> Result<(), Error> {
        let claude = conversation.map_or("", ConversationId::as_str);
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET claude = ?2 WHERE id = ?1",
                params![id, claude],
            )?;
            Ok(())
        })
    }

    pub fn go_on(
        &self,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
        git: Result<&dyn Git, &GitError>,
        text: &str,
    ) -> Result<SessionId, Error> {
        if !self.folder.is_empty() {
            let fetched = git.map_err(ToString::to_string).and_then(|git| {
                git.fetch(Path::new(&self.folder), &[])
                    .map_err(|failed| GitError::Git(said(failed)).to_string())
            });
            if let Err(why) = fetched {
                log::action(&format!(
                    "{}: origin not fetched before it goes on: {why}",
                    self.id
                ));
            }
        }
        Launcher::resume_only(state_dir, sessions, programs, &self.id, text)
    }
}
