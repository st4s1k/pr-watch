//! The server and what its routes share: the token, the folders, the db, the stream's channel and the phone's listener.
//! Each listener has its own `App`: the computer's own address, and the phone's.
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;

use prw_core::laststatus::LastStatus;
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Reply};
use prw_firstrun::login::DeviceLogin;
use prw_loop::Watcher;
use prw_pages::Templates;
use prw_pr::check::Check;
use serde_json::{json, Value};
use tokio::sync::{broadcast, watch};

use crate::address::Address;
use crate::error::{Read, Start};
use crate::once::Once;
use crate::phone::Phone;
use crate::routes::Routes;
use crate::terminal::Terminals;

pub struct Shared {
    pub token: String,
    pub state_dir: StateDir,
    pub pages: PathBuf,
    /// The htmx pages' templates, and their live reload while a folder is read.
    pub templates: Arc<Templates>,
    /// The one connection that writes; readers open their own.
    pub db: Mutex<Connection>,
    pub hub: broadcast::Sender<String>,
    pub phone: Phone,
    /// The page's terminals that are open.
    pub terminals: Terminals,
    pub registry: Arc<Registry>,
    /// The check loop: Check now, the power, the status.
    pub watcher: Arc<Watcher>,
    /// The last status read and when: the band's reads under 10 s reuse it.
    pub last: LastStatus,
    /// Quit: prw serve ends.
    pub quit: watch::Sender<bool>,
    /// The app this serve keeps: its streams, its word before an update.
    pub app: Arc<crate::appwatch::AppWatch>,
    /// The window's GitHub device sign-in, while one runs or after it ended.
    pub sign_in: Mutex<Option<DeviceLogin>>,
}

#[derive(Clone)]
pub struct App {
    pub shared: Arc<Shared>,
    /// A request on the phone's listener.
    pub lan: bool,
    /// This listener ends (Quit, or phone access off).
    pub stop: watch::Receiver<bool>,
}

impl App {
    async fn serve(
        state_dir: &StateDir,
        pages: std::path::PathBuf,
        registry: Arc<Registry>,
        checker: Arc<dyn Check>,
        app: Arc<crate::appwatch::AppWatch>,
        after_listen: Box<dyn FnOnce() + Send>,
    ) -> Result<(), prw_core::wire::Failure> {
        let db = state_dir.db();
        let mut conn = store::open(&db).map_err(usage)?;
        let mut address = Address::of(&mut conn);
        let token = address.token()?;
        let listener = address.bind().await?;
        let port = listener.local_addr().map_err(usage)?.port();
        let kept = state_dir.clone();
        std::panic::set_hook(Box::new(move |info| {
            let said = format!("serve: a task panicked: {info}");
            log::action(&said);
            prw_errors::Report::new("serve", "error", &said).send(&kept);
        }));
        let (hub, _) = broadcast::channel(64);
        let (quit, mut quit_heard) = watch::channel(false);
        let watcher = Watcher::new(state_dir.clone(), registry.clone(), checker);
        let shared = Arc::new(Shared {
            token: token.clone(),
            state_dir: state_dir.clone(),
            pages,
            templates: Arc::new(prw_pages::Templates::new(prw_pages::Source::chosen())),
            db: Mutex::new(conn),
            hub: hub.clone(),
            phone: Phone::default(),
            terminals: Default::default(),
            registry,
            watcher: watcher.clone(),
            last: LastStatus::default(),
            quit,
            app,
            sign_in: Mutex::new(None),
        });
        let local = App {
            shared: shared.clone(),
            lan: false,
            stop: quit_heard.clone(),
        };
        tokio::spawn(watcher.run(quit_heard.clone()));
        tokio::spawn(crate::stream::Events::watch_db(
            shared.clone(),
            quit_heard.clone(),
        ));
        tokio::spawn(crate::sessions::SessionRoutes::tick(
            shared.clone(),
            quit_heard.clone(),
        ));
        tokio::spawn(crate::updatepress::UpdatePress::follow(
            shared.clone(),
            quit_heard.clone(),
        ));
        tokio::spawn(crate::appwatch::follow(shared.clone(), quit_heard.clone()));
        tokio::spawn(crate::phone::follow(
            shared.clone(),
            Routes::router,
            quit_heard.clone(),
        ));
        println!("http://127.0.0.1:{port}/?t={token}");
        let _ = std::io::stdout().flush();
        tokio::task::spawn_blocking(after_listen);
        let service =
            Routes::router(local).into_make_service_with_connect_info::<std::net::SocketAddr>();
        let ended = async move {
            tokio::select! {
                _ = quit_heard.changed() => {}
                _ = Self::interrupted() => {}
            }
        };
        let serving = axum::serve(listener, service).with_graceful_shutdown(ended);
        let quit_again = shared.quit.clone();
        tokio::select! {
            done = serving => done.map_err(|why| usage(format!("serve: {why}")))?,
            _ = Self::interrupted() => { let _ = quit_again.send(true); }
        }
        log::action("serve: stopped");
        Ok(())
    }

    /// Ctrl-C, or SIGTERM where there is one.
    async fn interrupted() {
        #[cfg(unix)]
        {
            let Ok(mut term) =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            else {
                return std::future::pending().await;
            };
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
    }

    /// Moves to the program's own folder when the current one is gone. A server the old one restarted after an update
    /// inherits the folder of the bundle the update deleted; its own is `<bundle>/Resources/pr-watch`, the parent of the
    /// folder of `bin/prw`. Any other folder stays.
    pub fn settle() {
        if std::env::current_dir().is_ok() {
            return;
        }
        let own: Option<PathBuf> = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.to_path_buf()));
        if let Some(own) = own {
            let _ = std::env::set_current_dir(own);
        }
    }

    /// Run `job` on a thread that may block, and answer with its (status, body).
    pub async fn work(
        self,
        job: impl FnOnce(&Shared) -> (u16, Value) + Send + 'static,
    ) -> Response {
        let shared: Arc<Shared> = self.shared;
        let (code, body) = tokio::task::spawn_blocking(move || job(&shared))
            .await
            .unwrap_or_else(|_| (500, json!({"ok": false, "message": "the read broke"})));
        (
            StatusCode::from_u16(code).unwrap_or(StatusCode::OK),
            Json(body),
        )
            .into_response()
    }

    /// Run `act` on the writing connection, on a thread that may block.
    pub async fn on_db(
        self,
        act: impl FnOnce(&Shared, &mut Connection) -> (u16, Value) + Send + 'static,
    ) -> Response {
        self.work(move |shared| shared.with_db(|conn| act(shared, conn)))
            .await
    }
}

impl Shared {
    /// A connection of its own for a read: the writing one is not held while the cards are put together.
    pub fn reader(&self) -> Result<Connection, Read> {
        Ok(store::open(&self.state_dir.db())?)
    }

    /// Run `work` on the writing connection. A press may hold the lock for seconds: `block_in_place` lets the runtime
    /// move its other tasks off this thread, so the server goes on answering. Threads outside the runtime, and the
    /// blocking pool's, just run it.
    pub fn with_db<T>(&self, work: impl FnOnce(&mut Connection) -> T) -> T {
        tokio::task::block_in_place(|| {
            work(
                &mut self
                    .db
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()),
            )
        })
    }
}

/// `prw serve [--state-dir <dir>] [--page-dir <dir>]`: prints the address the app reads, then serves until Quit.
/// `checker` is the one the check loop asks for each check. `after_listen` runs in the background once the server
/// listens (the old app's clean-up after the first update).
pub fn run(
    state_dir: &StateDir,
    args: &Args,
    registry: Arc<Registry>,
    checker: Arc<dyn Check>,
    after_listen: Box<dyn FnOnce() + Send>,
) -> Reply {
    App::settle();
    let pages = crate::dashboard::Dashboard::find_dir(args.flag("--page-dir")).map_err(usage)?;
    let _lock = match Once::of(state_dir).take(args.has("--restarted"))? {
        Ok(lock) => lock,
        Err(said) => return Ok(said.into()),
    };
    let wanted = prw_core::config::Settings::of(state_dir).setting("session_list") == json!(true);
    if let Some(done) = prw_install::hook::Hook::new(state_dir).sync(wanted) {
        log::action(done);
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|why| usage(Start::NoRuntime(why)))?;
    let app = crate::appwatch::AppWatch::from_args(args);
    runtime.block_on(App::serve(
        state_dir,
        pages,
        registry,
        checker,
        app,
        after_listen,
    ))?;
    runtime.shutdown_timeout(Duration::from_secs(2));
    Ok(String::new())
}
