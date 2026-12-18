use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use prw_core::log::{self, OrLog};
use prw_core::session::ClientError;
use prw_sessions::end::End;
use prw_sessions::lane::Lane;
use prw_sessions::page::Page;
use prw_sessions::pulse::Reach;
use prw_sessions::record::Record;
use prw_sessions::view::View;
use prw_sessions::watch::Watched;
use prw_store::store::{Db, Store};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::error::Read;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

const TICK: Duration = Duration::from_secs(30);

const MOST_KEYS: usize = 65_536;

pub struct SessionRoutes;

impl SessionRoutes {
    fn failed(code: u16, message: &str) -> (u16, Value) {
        (code, json!({"ok": false, "message": message}))
    }

    pub fn list(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let page = ask
            .get("page")
            .and_then(|page| page.parse().ok())
            .unwrap_or(1);
        let read = Store::open_read(&state_dir.db())
            .map_err(Read::from)
            .and_then(|conn| {
                Page::sheet(state_dir, parts.sessions(), &conn, page).map_err(Read::from)
            });
        match read {
            Ok(sheet) => (200, sheet),
            Err(why) => Self::failed(500, &why.to_string()),
        }
    }

    pub fn screen(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let id = ask.get("id").cloned().unwrap_or_default();
        let since = ask.get("since").cloned().unwrap_or_default();
        match Watched::read(state_dir, parts.sessions(), &id, &since) {
            Some(watched) => (200, watched.answer()),
            None => Self::failed(404, "No screen for this session."),
        }
    }

    pub fn size(parts: &dyn BackendParts, ask: &Value) -> (u16, Value) {
        let id = ask["id"].as_str().unwrap_or_default().to_string();
        let part = |name: &str| ask[name].as_u64().and_then(|n| u16::try_from(n).ok());
        let (Some(cols), Some(rows)) = (part("cols"), part("rows")) else {
            return Self::failed(400, "The size needs cols and rows.");
        };
        let sized = Watched::fits(&id)
            .then(|| id.parse().ok())
            .flatten()
            .map(|sid| parts.sessions().resize(&sid, cols, rows));
        match sized {
            Some(Ok((cols, rows))) => (
                200,
                json!({"ok": true, "was": {"cols": cols, "rows": rows}}),
            ),
            Some(Err(why)) => {
                log::action(&format!("app: session {id} not sized: {why}"));
                match why {
                    ClientError::NotRunning(_) => Self::failed(404, "No such session is running."),
                    ClientError::Session { .. }
                    | ClientError::BadAnswer { .. }
                    | ClientError::NotAHost(_)
                    | ClientError::Older(_)
                    | ClientError::NoAnswer(_) => Self::failed(409, &why.to_string()),
                }
            }
            None => {
                log::action(&format!(
                    "app: session {id:?} not sized: no session has that name"
                ));
                Self::failed(404, "No such session is running.")
            }
        }
    }

    pub fn keys(parts: &dyn BackendParts, ask: &Value) -> (u16, Value) {
        let id = ask["id"].as_str().unwrap_or_default().to_string();
        let Some(keys) = ask["keys"]
            .as_str()
            .filter(|keys| !keys.is_empty() && keys.len() <= MOST_KEYS)
            .map(str::to_string)
        else {
            return Self::failed(400, "keys: the keys typed, as text.");
        };
        let typed = Watched::fits(&id)
            .then(|| id.parse().ok())
            .flatten()
            .map(|sid| parts.sessions().press(&sid, keys.as_bytes()));
        match typed {
            Some(Ok(())) => (200, json!({"ok": true})),
            Some(Err(ClientError::NotRunning(_))) | None => {
                Self::failed(404, "No such session is running.")
            }
            Some(Err(why)) => Self::failed(409, &why.to_string()),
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
        if Page::job_open(&conn, &record) {
            return Self::failed(409, "Its job is still open: use Stop instead.");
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
        let sheet = runtime.reader().and_then(|conn| {
            View::of(runtime.parts.sessions(), &conn)
                .sheet()
                .map_err(Read::from)
        });
        let Ok(sheet) = sheet else {
            return Self::failed(500, "the sessions cannot be read");
        };
        match sheet
            .iter()
            .find(|one| one["id"] == id && one["live"] == true)
        {
            None => Self::failed(404, "No such session is running."),
            Some(one) if one["rogue"] != true => {
                Self::failed(409, "A session of PR Watch is not ended here.")
            }
            Some(_) => {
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
            let _ = tokio::task::spawn_blocking(move || Self::tick_once(&looking)).await;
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
    }
}

pub(crate) struct RuntimeLane<'a>(pub(crate) &'a AppRuntime);

impl Lane for RuntimeLane<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, prw_sessions::Error> {
        let conn = self
            .0
            .reader()
            .map_err(|why| prw_sessions::Error::Stored(why.to_string()))?;
        Ok(job(&conn))
    }

    #[track_caller]
    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, prw_sessions::Error> {
        self.0
            .write_blocking_quiet(job)
            .map_err(|why| prw_sessions::Error::Stored(why.to_string()))
    }
}
