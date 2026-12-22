use std::sync::Arc;

use prw_answers::refusal::Refusal;
use prw_core::cli::provider::Provider;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_sessions::hosted::Hosted;
use prw_sessions::lane::{Direct, Lane};
use prw_store::chat::Chat;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::origin::Origin;
use crate::session::ChatSession;
use crate::Error;

pub struct Api<'a, L: Lane = Direct<'a>> {
    pub(crate) state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    claude: &'a dyn Provider,
    notifier: &'a dyn Notifier,
    pub(crate) lane: L,
    pub(crate) now: i64,
    pub(crate) card: &'a str,
    chips: Option<(Arc<dyn Provider>, Arc<dyn Notifier>)>,
}

impl<'a> Api<'a> {
    pub fn new(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        claude: &'a dyn Provider,
        notifier: &'a dyn Notifier,
        conn: &'a mut Db,
        now: i64,
    ) -> Self {
        Self::over(
            Direct::on(conn),
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            now,
        )
    }
}

impl<'a, L: Lane> Api<'a, L> {
    pub fn over(
        lane: L,
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        claude: &'a dyn Provider,
        notifier: &'a dyn Notifier,
        now: i64,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            lane,
            now,
            card: "",
            chips: None,
        }
    }

    #[must_use]
    pub fn with_card(self, card: &'a str) -> Self {
        Self { card, ..self }
    }

    #[must_use]
    pub fn with_chips(self, provider: Arc<dyn Provider>, notifier: Arc<dyn Notifier>) -> Self {
        Self {
            chips: Some((provider, notifier)),
            ..self
        }
    }

    pub(crate) fn session<'s>(&'s self, chat: &'s Chat) -> ChatSession<'s> {
        ChatSession::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            chat,
        )
        .with_card(self.card)
    }

    pub(crate) fn ask_chips(&self, chat: &Chat, card: &str) {
        let Some((provider, notifier)) = &self.chips else {
            return;
        };
        let claimed = chat.clone();
        if self
            .lane
            .write(move |conn| crate::chips::Chips::claim(conn, &claimed))
            .unwrap_or(false)
        {
            crate::chips::Chips::spawn(
                self.state_dir.clone(),
                chat.id.clone(),
                card.to_string(),
                self.now,
                Arc::clone(provider),
                Arc::clone(notifier),
            );
        }
    }

    pub(crate) fn look_typed<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, Refusal> {
        self.lane
            .read(job)
            .map_err(|why| Refusal::failed(why.to_string()))
    }

    pub(crate) fn change_typed<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        self.lane
            .write(job)
            .map_err(|why| Refusal::failed(why.to_string()))
    }

    pub(crate) fn opened(
        conn: &mut Db,
        args: &Value,
        extra: &str,
        now: i64,
    ) -> Result<(bool, Chat), Error> {
        let known = Chat::find_open(conn, args)?.is_some();
        let chat = Chat::open_record(conn, args, now)?;
        if !extra.is_empty() {
            Origin::keep_first(conn, &chat.id, extra);
        }
        Ok((known, chat))
    }

    pub(crate) fn stopped_and_down(&self, chat: &Chat) -> bool {
        chat.state == "stopped"
            && self
                .look_typed(|conn| ChatSession::live(conn, chat).is_none())
                .unwrap_or(false)
    }

    pub(crate) fn ended_of(&self, id: &str) -> Option<Hosted> {
        self.look_typed(|conn| {
            Chat::get(conn, id).map_or(Ok(None), |chat| self.session(&chat).unfinished(conn))
        })
        .map_err(|refusal| refusal.words)
        .and_then(|read| read.map_err(|why| why.to_string()))
        .unwrap_or_else(|why| {
            log::action(&format!("chat {id}: its host was not ended: {why}"));
            None
        })
    }
}

#[cfg(test)]
#[path = "tests/api.rs"]
mod tests;
