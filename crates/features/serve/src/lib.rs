//! `prw serve`: the page as it is, its token, the event stream and the phone's listener. The addresses of the cards
//! are in prw-cards; what this crate serves is the page and what the page keeps.
mod action;
mod address;
mod app;
mod asked;
mod cards;
mod chatroutes;
mod dataversion;
mod errorslice;
mod exportpress;
mod files;
mod firstrun;
mod fixpress;
mod folder;
mod guard;
mod header;
mod installpress;
mod instructroutes;
mod logacts;
mod mergepress;
mod once;
mod page;
mod phone;
mod quit;
mod rebasepress;
mod reports;
mod restart;
mod reviewpress;
mod routes;
mod running;
mod runs;
mod sessions;
mod settingspress;
mod slices;
mod stream;
mod terminal;
mod tickets;
mod updatepress;
mod usagepress;

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Reply};
use prw_core::{log, store};
use tokio::sync::{broadcast, watch};

use app::{App, Shared};
use prw_loop::Watcher;
use prw_pr::check::Check;

pub use quit::Serve;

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
    folder::settle();
    let pages = page::find_dir(args.flag("--page-dir")).map_err(usage)?;
    let _lock = match once::Once::of(state_dir).take(args.has("--restarted"))? {
        Ok(lock) => lock,
        Err(said) => return Ok(said.into()),
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|why| usage(format!("no runtime: {why}")))?;
    runtime.block_on(serve(state_dir, pages, registry, checker, after_listen))?;
    runtime.shutdown_timeout(Duration::from_secs(2));
    Ok(String::new())
}

async fn serve(
    state_dir: &StateDir,
    pages: std::path::PathBuf,
    registry: Arc<Registry>,
    checker: Arc<dyn Check>,
    after_listen: Box<dyn FnOnce() + Send>,
) -> Result<(), prw_core::wire::Failure> {
    let db = state_dir.db();
    let mut conn = store::open(&db).map_err(usage)?;
    let mut address = address::Address::of(&mut conn);
    let token = address.token()?;
    let listener = address.bind().await?;
    let port = listener
        .local_addr()
        .map_err(|why| usage(why.to_string()))?
        .port();
    let kept = state_dir.clone();
    std::panic::set_hook(Box::new(move |info| {
        let said = format!("serve: a task panicked: {info}");
        log::action(&said);
        prw_errors::report(&kept, &prw_errors::Report::new("serve", "error", &said));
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
        phone: phone::Phone::default(),
        terminals: Default::default(),
        registry,
        watcher: watcher.clone(),
        quit,
    });
    let local = App {
        shared: shared.clone(),
        lan: false,
        stop: quit_heard.clone(),
    };
    tokio::spawn(watcher.run(quit_heard.clone()));
    tokio::spawn(stream::watch_db(shared.clone(), quit_heard.clone()));
    tokio::spawn(sessions::tick(shared.clone(), quit_heard.clone()));
    tokio::spawn(updatepress::follow(shared.clone(), quit_heard.clone()));
    tokio::spawn(phone::follow(
        shared.clone(),
        routes::router,
        quit_heard.clone(),
    ));
    println!("http://127.0.0.1:{port}/?t={token}");
    let _ = std::io::stdout().flush();
    tokio::task::spawn_blocking(after_listen);
    let service =
        routes::router(local).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let ended = async move {
        tokio::select! {
            _ = quit_heard.changed() => {}
            _ = interrupted() => {}
        }
    };
    let serving = axum::serve(listener, service).with_graceful_shutdown(ended);
    let quit_again = shared.quit.clone();
    tokio::select! {
        done = serving => done.map_err(|why| usage(format!("serve: {why}")))?,
        _ = interrupted() => { let _ = quit_again.send(true); }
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
