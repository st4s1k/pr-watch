use std::collections::BTreeMap;
use std::future::Future;
use std::io::Write;
use std::panic::Location;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;

use prw_action::wire::Args;
use prw_core::laststatus::LastStatus;
use prw_core::log;
use prw_core::table::Registry;
use prw_firstrun::login::CliLogin;
use prw_loop::Watcher;
use prw_pr::check::Check;
use prw_store::store::{self, Connection};
use prw_types::clock;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use tokio::sync::{broadcast, watch};

use crate::address::Address;
use crate::error::{Read, Start};
use crate::once::Once;
use crate::parts::ServeParts;
use crate::phone::Phone;
use crate::routes::Routes;
use crate::slow::Slow;
use crate::tasks::Tasks;
use crate::terminal::Terminals;
use crate::typer::Typer;

const STOP: Duration = Duration::from_secs(5);
const TYPED: Duration = Duration::from_secs(20);

pub struct Shared {
    pub token: String,
    pub state_dir: StateDir,
    pub db: Mutex<Connection>,
    pub hub: broadcast::Sender<String>,
    pub phone: Phone,
    pub terminals: Terminals,
    pub registry: Arc<Registry>,
    pub parts: Arc<dyn ServeParts>,
    pub watcher: Arc<Watcher>,
    pub last: LastStatus,
    pub quit: watch::Sender<bool>,
    pub app: Arc<crate::appwatch::AppWatch>,
    pub sign_in: Mutex<BTreeMap<String, CliLogin>>,
    pub history_turn: tokio::sync::Mutex<()>,
    pub typer: Typer,
}

#[derive(Clone)]
pub struct App {
    pub shared: Arc<Shared>,
    pub lan: bool,
    pub stop: watch::Receiver<bool>,
}

impl App {
    async fn serve(
        state_dir: &StateDir,
        registry: Arc<Registry>,
        checker: Arc<dyn Check>,
        parts: Arc<dyn ServeParts>,
        app: Arc<crate::appwatch::AppWatch>,
        after_listen: Box<dyn FnOnce() + Send>,
    ) -> Result<(), prw_types::failure::Failure> {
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
        let lookup = Arc::clone(&parts);
        let watcher = Watcher::with_parts(
            state_dir.clone(),
            Arc::clone(&registry),
            checker,
            parts.watcher_clock(),
            parts.watcher_notifier(),
            Arc::new(move || lookup.watcher_account()),
        );
        let shared = Arc::new(Shared {
            token: token.clone(),
            state_dir: state_dir.clone(),
            db: Mutex::new(conn),
            hub: hub.clone(),
            phone: Phone::default(),
            terminals: Terminals::default(),
            registry,
            parts,
            watcher: Arc::clone(&watcher),
            last: LastStatus::default(),
            quit,
            app,
            sign_in: Mutex::new(BTreeMap::new()),
            history_turn: tokio::sync::Mutex::default(),
            typer: Typer::start(),
        });
        let local = App {
            shared: Arc::clone(&shared),
            lan: false,
            stop: quit_heard.clone(),
        };
        let mut tasks = Tasks::new(shared.quit.clone());
        tasks.spawn(watcher.run(quit_heard.clone()));
        tasks.spawn(crate::stream::Events::watch_db(
            Arc::clone(&shared),
            quit_heard.clone(),
        ));
        tasks.spawn(crate::sessions::SessionRoutes::tick(
            Arc::clone(&shared),
            quit_heard.clone(),
        ));
        tasks.spawn(crate::updatepress::UpdatePress::follow(
            Arc::clone(&shared),
            quit_heard.clone(),
        ));
        tasks.spawn(crate::appwatch::follow(
            Arc::clone(&shared),
            quit_heard.clone(),
        ));
        tasks.spawn(crate::phone::follow(
            Arc::clone(&shared),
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
                () = Self::interrupted() => {}
            }
        };
        let serving = axum::serve(listener, service).with_graceful_shutdown(ended);
        let quit_again = shared.quit.clone();
        tokio::select! {
            done = serving => done.map_err(|why| usage(format!("serve: {why}")))?,
            () = Self::interrupted() => { let _ = quit_again.send(true); }
        }
        tasks.stop(STOP).await;
        shared.type_what_is_left();
        log::action("serve: stopped");
        Ok(())
    }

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

    #[track_caller]
    pub fn on_db(
        self,
        act: impl FnOnce(&Shared, &mut Connection) -> (u16, Value) + Send + 'static,
    ) -> impl Future<Output = Response> {
        let at = Location::caller();
        self.work(move |shared| shared.with_db_at(at, |conn| act(shared, conn)))
    }
}

impl Shared {
    fn type_what_is_left(&self) {
        let left = self.typer.left();
        if left > 0 {
            log::action(&format!(
                "serve: stops once {left} chat message(s) are typed"
            ));
        }
        if !tokio::task::block_in_place(|| self.typer.finish(TYPED)) {
            let left = self.typer.left();
            log::action(&format!("serve: {left} chat message(s) were not typed"));
        }
    }

    pub fn reader(&self) -> Result<Connection, Read> {
        Ok(store::open(&self.state_dir.db())?)
    }

    #[track_caller]
    pub fn with_db<T>(&self, work: impl FnOnce(&mut Connection) -> T) -> T {
        self.with_db_at(Location::caller(), work)
    }

    fn with_db_at<T>(
        &self,
        at: &'static Location<'static>,
        work: impl FnOnce(&mut Connection) -> T,
    ) -> T {
        tokio::task::block_in_place(|| {
            let mut db = self
                .db
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let began = clock::begin();
            let done = work(&mut db);
            drop(db);
            let job = format!("DB job at {}:{}", at.file(), at.line());
            Slow::note(&job, Duration::from_secs_f64(clock::elapsed(began)));
            done
        })
    }
}

pub fn run(
    state_dir: &StateDir,
    args: &Args,
    registry: Arc<Registry>,
    checker: Arc<dyn Check>,
    parts: Arc<dyn ServeParts>,
    after_listen: Box<dyn FnOnce() + Send>,
) -> Reply {
    App::settle();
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
        registry,
        checker,
        parts,
        app,
        after_listen,
    ))?;
    runtime.shutdown_timeout(Duration::from_secs(2));
    Ok(String::new())
}
