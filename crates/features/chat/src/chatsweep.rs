use crate::after_push::AfterPush;
use crate::ask::Ask;
use crate::session::ChatSession;
use crate::Error;
use prw_core::cli::provider::Provider;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_sessions::lane::Lane;
use prw_sessions::sender::Sender;
use prw_store::chat::{Chat, ENDED};
use prw_store::store::Db;
use prw_types::statedir::StateDir;

pub struct Sweep<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
}

impl Sweep<'_> {
    pub fn run<G>(&self, lane: &impl Lane, now: i64, try_chat: impl Fn(&str) -> Option<G>) {
        Self::each(
            lane,
            &try_chat,
            |_, chat| chat.state == "started",
            |id| self.one(lane, id, now),
        );
        Self::each(
            lane,
            &try_chat,
            |conn, chat| chat.state != ENDED && !AfterPush::due(conn, chat).is_empty(),
            |id| self.wake(lane, id, now),
        );
        Ask::deliver_queued_in(
            &Sender::new(self.state_dir, self.sessions),
            lane,
            now,
            &try_chat,
        );
        lane.write(move |conn| Ask::late(conn, now))
            .or_log("late chat asks");
    }

    fn each<G>(
        lane: &impl Lane,
        try_chat: &impl Fn(&str) -> Option<G>,
        wanted: impl Fn(&Db, &Chat) -> bool,
        act: impl Fn(&str) -> Result<(), Error>,
    ) {
        let ids = lane.read(|conn| {
            Chat::all(conn).map(|chats| {
                chats
                    .into_iter()
                    .filter(|chat| wanted(conn, chat))
                    .map(|chat| chat.id)
                    .collect::<Vec<_>>()
            })
        });
        let ids = match ids {
            Ok(Ok(ids)) => ids,
            Ok(Err(why)) => {
                log::action(&format!("chat sweep skipped: {why}"));
                return;
            }
            Err(_) => return,
        };
        for id in ids {
            let Some(_flight) = try_chat(&id) else {
                continue;
            };
            if let Err(why) = act(&id) {
                log::action(&format!("chat {id}: {why}"));
            }
        }
    }

    fn one(&self, lane: &impl Lane, id: &str, now: i64) -> Result<(), Error> {
        let fresh = lane.read(|conn| {
            let chat = Chat::get(conn, id).filter(|chat| chat.state == "started")?;
            let found = ChatSession::found(conn, &chat);
            Some((chat, found))
        })?;
        let Some((chat, found)) = fresh else {
            return Ok(());
        };
        let found = match found {
            Ok(found) => found.filter(|record| record.state != "ended"),
            Err(why) => {
                log::action(&format!("chat {id}: its session was not read: {why}"));
                return Ok(());
            }
        };
        let session = self.session(&chat);
        let Some(record) = found else {
            return session.cut_in(lane, now);
        };
        if let Some(why) = ChatSession::quiet_why(&record, chat.last, now) {
            session.idle_in(lane, why, now)
        } else {
            let restarted = session.restart_if_due(lane, now);
            session.hear_again_in(lane);
            restarted
        }
    }

    fn wake(&self, lane: &impl Lane, id: &str, now: i64) -> Result<(), Error> {
        let dues = lane.read(|conn| {
            Chat::get(conn, id)
                .map(|chat| AfterPush::due(conn, &chat))
                .unwrap_or_default()
        })?;
        for due in dues {
            let Some(chat) = lane.read(|conn| Chat::get(conn, id))? else {
                break;
            };
            if let Err(why) = self.session(&chat).wake_in(lane, &due, now) {
                log::action(&format!("chat {id}: {why}"));
            }
        }
        Ok(())
    }

    fn session<'c>(&'c self, chat: &'c Chat) -> ChatSession<'c> {
        ChatSession::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            chat,
        )
    }
}
