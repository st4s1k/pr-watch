use std::sync::Arc;
use std::time::Duration;

use prw_answers::refusal::Refusal;
use prw_answers::sessions::{Screen, ScreenSize, SessionsAnswer};
use prw_chat::chatsweep::Sweep;
use prw_core::log::{self, OrLog};
use prw_core::session::ClientError;
use prw_core::sessions::Sessions;
use prw_sessions::end::End;

use prw_sessions::page::Page;
use prw_sessions::pulse::Reach;
use prw_sessions::record::Record;
use prw_sessions::view::View;
use prw_sessions::waitmarks::WaitMarks;
use prw_sessions::watch::Watched;
use prw_sessions::Standing;
use prw_store::store::Store;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::error::Read;
use crate::lane::RuntimeLane;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

const TICK: Duration = Duration::from_secs(30);

const MOST_KEYS: usize = 65_536;

pub struct SessionRoutes;

impl SessionRoutes {
    fn failed(code: u16, message: &str) -> (u16, Value) {
        (code, json!({"ok": false, "message": message}))
    }

    pub fn list_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        page: usize,
    ) -> Result<SessionsAnswer, Refusal> {
        Self::list_for(state_dir, parts.sessions(), page)
    }

    pub fn list_for(
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        page: usize,
    ) -> Result<SessionsAnswer, Refusal> {
        let sheet = Store::open_read(&state_dir.db())
            .map_err(Read::from)
            .and_then(|conn| Page::sheet(state_dir, sessions, &conn, page).map_err(Read::from))
            .map_err(|why| Refusal::failed(why.to_string()))?;
        serde_json::from_value(sheet).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn screen_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        id: &str,
        since: &str,
    ) -> Result<Screen, Refusal> {
        Self::screen_for(state_dir, parts.sessions(), id, since)
    }

    pub fn screen_for(
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        id: &str,
        since: &str,
    ) -> Result<Screen, Refusal> {
        let Some(watched) = Watched::read(state_dir, sessions, id, since) else {
            return Err(Refusal::not_found("No screen for this session."));
        };
        serde_json::from_value(watched.answer()).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn size_typed(
        parts: &dyn BackendParts,
        id: &str,
        cols: u16,
        rows: u16,
    ) -> Result<ScreenSize, Refusal> {
        Self::size_for(parts.sessions(), id, cols, rows)
    }

    pub fn size_for(
        sessions: &dyn Sessions,
        id: &str,
        cols: u16,
        rows: u16,
    ) -> Result<ScreenSize, Refusal> {
        let sized = Watched::fits(id)
            .then(|| id.parse().ok())
            .flatten()
            .map(|sid| sessions.resize(&sid, cols, rows));
        match sized {
            Some(Ok((cols, rows))) => Ok(ScreenSize { cols, rows }),
            Some(Err(why)) => {
                log::action(&format!("app: session {id} not sized: {why}"));
                match why {
                    ClientError::NotRunning(_) => {
                        Err(Refusal::not_found("No such session is running."))
                    }
                    ClientError::Session { .. }
                    | ClientError::BadAnswer { .. }
                    | ClientError::NotAHost(_)
                    | ClientError::Older(_)
                    | ClientError::NoAnswer(_)
                    | ClientError::NotTakingInput(_) => Err(Refusal::conflict(why.to_string())),
                }
            }
            None => {
                log::action(&format!(
                    "app: session {id:?} not sized: no session has that name"
                ));
                Err(Refusal::not_found("No such session is running."))
            }
        }
    }

    pub fn keys_typed(parts: &dyn BackendParts, id: &str, keys: &str) -> Result<(), Refusal> {
        Self::keys_for(parts.sessions(), id, keys)
    }

    pub fn keys_for(sessions: &dyn Sessions, id: &str, keys: &str) -> Result<(), Refusal> {
        if keys.is_empty() || keys.len() > MOST_KEYS {
            return Err(Refusal::bad_input("keys: the keys typed, as text."));
        }
        let typed = Watched::fits(id)
            .then(|| id.parse().ok())
            .flatten()
            .map(|sid| sessions.press(&sid, keys.as_bytes()));
        match typed {
            Some(Ok(())) => Ok(()),
            Some(Err(ClientError::NotRunning(_))) | None => {
                Err(Refusal::not_found("No such session is running."))
            }
            Some(Err(why)) => Err(Refusal::conflict(why.to_string())),
        }
    }

    pub fn end_session(runtime: &AppRuntime, id: &str) -> (u16, Value) {
        let Some(_flight) = runtime.inflight.try_enter(&format!("session:{id}")) else {
            return Self::failed(409, "It is being ended already.");
        };
        let conn = match runtime.reader() {
            Ok(conn) => conn,
            Err(why) => return Self::failed(500, &why.to_string()),
        };
        let record = match Record::live(&conn) {
            Ok(live) => live.into_iter().find(|one| one.id.as_str() == id),
            Err(why) => return Self::failed(500, &why.to_string()),
        };
        let Some(record) = record else {
            return Self::failed(404, "No such session is running.");
        };
        match Page::job_open(&conn, &record) {
            Ok(false) => {}
            Ok(true) => return Self::failed(409, "Its job is still open: use Stop instead."),
            Err(why) => return Self::failed(500, &why.to_string()),
        }
        drop(conn);
        let parts = &*runtime.parts;
        let ended = End::of(&runtime.state_dir, parts.sessions(), parts.programs())
            .close_in(&RuntimeLane(runtime), &record);
        match ended {
            Ok(true) => (200, json!({"ok": true})),
            Ok(false) => Self::failed(404, "No such session is running."),
            Err(why) => Self::failed(500, &why.to_string()),
        }
    }

    pub fn end_rogue(runtime: &AppRuntime, id: &str) -> (u16, Value) {
        let standing = runtime.reader().and_then(|conn| {
            View::of(runtime.parts.sessions(), &conn)
                .standing(id)
                .map_err(Read::from)
        });
        match standing {
            Err(_) => Self::failed(500, "the sessions cannot be read"),
            Ok(Standing::NotRunning) => Self::failed(404, "No such session is running."),
            Ok(Standing::Ours) => Self::failed(409, "A session of PR Watch is not ended here."),
            Ok(Standing::Rogue) => {
                let Ok(sid) = id.parse() else {
                    return Self::failed(404, "No such session is running.");
                };
                match runtime.parts.sessions().end(&sid) {
                    Ok(()) => (200, json!({"ok": true})),
                    Err(why) => Self::failed(500, &why.to_string()),
                }
            }
        }
    }

    pub async fn tick(runtime: Arc<AppRuntime>, stop: CancellationToken) {
        Self::tick_every(runtime, stop, TICK).await;
    }

    pub(crate) async fn tick_every(
        runtime: Arc<AppRuntime>,
        stop: CancellationToken,
        every: Duration,
    ) {
        loop {
            tokio::select! {
                () = stop.cancelled() => return,
                () = tokio::time::sleep(every) => {}
            }
            let looking = Arc::clone(&runtime);
            if let Err(why) = runtime
                .spawn_beside(move || Self::tick_once(&looking))
                .await
            {
                tracing::debug!(%why, "sessions tick task failed");
            }
        }
    }

    pub(crate) fn tick_once(runtime: &AppRuntime) {
        let lane = RuntimeLane(runtime);
        let parts = &*runtime.parts;
        {
            let _span = tracing::info_span!(target: "spans", "tick.reap").entered();
            End::of(&runtime.state_dir, parts.sessions(), parts.programs())
                .reap_in(&lane)
                .or_log("sessions tick");
        }
        Reach {
            state_dir: &runtime.state_dir,
            sessions: parts.sessions(),
            programs: parts.programs(),
            claude: parts.claude(),
            notifier: parts.notifier(),
        }
        .run(&lane);
        if WaitMarks::live(&runtime.state_dir).has_build_wait() {
            runtime.tell_news();
        }
        let _span = tracing::info_span!(target: "spans", "tick.chats").entered();
        Sweep {
            state_dir: &runtime.state_dir,
            sessions: parts.sessions(),
            programs: parts.programs(),
            claude: parts.claude(),
            notifier: parts.notifier(),
        }
        .run(&lane, clock::now(), |id| {
            runtime.inflight.try_enter(&format!("chat:{id}"))
        });
    }
}
