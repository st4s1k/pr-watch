use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::sync_channel;
use std::sync::Arc;
use std::time::Duration;

#[cfg(target_os = "macos")]
use crate::notifier::{Notifier, Posted};
use prw_action::action::{Action, Word};
use prw_action::wire::{finish, Args};
use prw_adapters::session::launch::Launch;
use prw_backend::AppRuntime;
use prw_cli::adapters::Adapters;
use prw_cli::front::Front;
use prw_cli::settings::SharedSettings;
use prw_core::here::Here;
use prw_core::log::{self, Logs, OrLog, DASHBOARD};
use prw_core::oldapp::OldApp;
use prw_core::open::{OpenAs, Target};
use prw_core::patience::Patience;
use prw_core::process::Failed;
use prw_core::processlist::ProcessList;
use prw_core::spans::Spans;
use prw_core::OpenError;
use prw_sessions::rogue::Rogue;
use prw_store::applock::{AppLock, RESTART_WAIT};
use prw_store::asks::{Ask, Asks};
use prw_store::store::Store;
use prw_store::Role;
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::statedir::{StateDir, StateDirError};
use prw_types::window;
use prw_window::appstart::AppStart;
#[cfg(target_os = "macos")]
use prw_window::awake::Awake;
use prw_window::banner::Banner;
use prw_window::icon::AppIcon;
#[cfg(target_os = "macos")]
use prw_window::processactivity::ProcessActivity;
use prw_window::refusal::Refusal;
use prw_window::window::Window;
use serde_json::json;

use crate::appshell::AppAround;
use crate::backend::BackendPrw;
use crate::parts::AppParts;

pub struct Runner;

impl Runner {
    pub fn tool_bin(dir: &Path, name: &str, exe_suffix: &str) -> PathBuf {
        dir.join("bin").join(format!("{name}{exe_suffix}"))
    }

    pub fn main() -> ExitCode {
        prw_adapters::handles::Handles::uninherit_std();
        prw_types::binary::Binary::set("pr-watch-app");
        Adapters::init_notices();
        let mut args = std::env::args_os();
        let program = args.next();
        let raw = Self::as_the_app(
            program.as_deref(),
            args.map(|arg| arg.to_string_lossy().into_owned()).collect(),
        );
        if let Some(code) = Front::early(&raw) {
            return code;
        }
        finish(Self::run(&raw))
    }

    pub fn as_the_app(program: Option<&std::ffi::OsStr>, raw: Vec<String>) -> Vec<String> {
        let own = program
            .and_then(|program| Path::new(program).file_stem())
            .is_some_and(|name| {
                #[cfg(feature = "plus")]
                {
                    name == "PR Watch" || name == "PR Watch Plus" || name == "pr-watch-app"
                }
                #[cfg(not(feature = "plus"))]
                {
                    name == "PR Watch" || name == "pr-watch-app"
                }
            });
        if !own
            || raw.first().is_some_and(|first| {
                Word::parse(first).is_some()
                    || matches!(
                        first.as_str(),
                        "--help" | "-h" | "help" | "--version" | "-V" | "version"
                    )
            })
        {
            return raw;
        }
        ["window".to_string(), "--app".to_string()]
            .into_iter()
            .chain(raw.into_iter().filter(|arg| !arg.starts_with("-psn_")))
            .collect()
    }

    const USAGE: &'static str = "usage: pr-watch-app [window [--app] [--relaunched shown|hidden] | window notify <json> | window icon <path> [--size <n>]]";

    fn started_version() -> String {
        prw_core::started::Started::current(Adapters::running_version)
    }

    pub(crate) fn run(raw: &[String]) -> Reply {
        if let Some(first) = raw.first().map(String::as_str) {
            if matches!(first, "--help" | "-h" | "help") {
                return Ok(format!("{}\n", Self::USAGE));
            }
            if matches!(first, "--version" | "-V" | "version") && raw.len() == 1 {
                return Ok(format!("pr-watch-app {}\n", Adapters::running_version()));
            }
        }
        let args = Args::parse(raw)?;
        let words = args.words();
        match Action::parse(&words, &args) {
            Some(Action::WindowNotify(json)) => Self::notify(json),
            Some(Action::WindowIcon { path, size }) => Self::icon(path, size),
            Some(Action::Window { relaunched, .. }) if args.has("--after-pid") => {
                Self::relaunch_after(&args, relaunched)
            }
            Some(Action::Window { relaunched, .. }) => {
                let state_dir = Self::state_dir_for_window(args.state_dir(), Window::refuse)?;
                #[cfg(target_os = "macos")]
                let _awake = Awake::hold(&ProcessActivity);
                Self::open(&state_dir, relaunched)
            }
            Some(Action::GitCredential(verb)) => {
                let state_dir = args.state_dir()?;
                let adapters = Adapters::new(&state_dir);
                Ok(SharedSettings {
                    state_dir: &state_dir,
                    adapters: &adapters,
                    args: &args,
                }
                .git_credential(verb))
            }
            _ => Err(usage(Self::USAGE)),
        }
    }

    fn relaunch_after(args: &Args, window: Option<window::Window>) -> Reply {
        let pid = args
            .flag("--after-pid")
            .and_then(|text| text.parse::<u32>().ok())
            .ok_or_else(|| usage("--after-pid needs the old app's process id"))?;
        let program = std::env::current_exe().map_err(|why| usage(why.to_string()))?;
        let bundle = prw_core::open::bundle_of(&program)
            .ok_or_else(|| usage("the app's folder is not found"))?;
        let state_dir = Self::state_dir_for_window(args.state_dir(), Window::refuse)?;
        prw_core::started::Started::keep(Adapters::running_version);
        prw_errors::Report::release_from(Self::started_version);
        let window = window.unwrap_or(window::Window::Shown);
        Self::relaunch(
            &state_dir,
            OldApp::wait(pid),
            || ProcessList::read().map(|all| all.has_app_beside(&program, std::process::id())),
            |open_as| Target(&bundle).relaunch(window, open_as, &state_dir),
            || AppLock::is_running(&state_dir),
            std::thread::sleep,
        )
    }

    fn relaunch(
        state_dir: &StateDir,
        old: OldApp,
        has_other_copy: impl FnOnce() -> Result<bool, Failed>,
        open: impl FnMut(OpenAs) -> Result<(), OpenError>,
        is_running: impl FnMut() -> Result<bool, Failure>,
        pause: impl FnMut(Duration),
    ) -> Reply {
        Self::bring_back(
            &Logs::new(state_dir),
            old,
            has_other_copy,
            open,
            is_running,
            pause,
        )
        .map(|()| String::new())
        .map_err(|why| {
            AppAround::relaunch_failed(state_dir, &why);
            refused(why)
        })
    }

    fn bring_back(
        logs: &Logs,
        old: OldApp,
        has_other_copy: impl FnOnce() -> Result<bool, Failed>,
        mut open: impl FnMut(OpenAs) -> Result<(), OpenError>,
        mut is_running: impl FnMut() -> Result<bool, Failure>,
        mut pause: impl FnMut(Duration),
    ) -> Result<(), OpenError> {
        if old == OldApp::StillRunning {
            logs.line(
                DASHBOARD,
                "relaunch: the old app is still running, the new one opens beside it",
            );
            return open(OpenAs::NewInstance);
        }
        let reason = if let Some(beside) = Self::may_wake_another(has_other_copy()) {
            if matches!(is_running(), Ok(true)) {
                return Ok(());
            }
            beside
        } else {
            open(OpenAs::SameApp)?;
            if Self::came_back(&mut is_running, &mut pause)? {
                return Ok(());
            }
            "PR Watch did not come back".to_string()
        };
        logs.line(
            DASHBOARD,
            &format!("relaunch: {reason}, it opens as a new instance"),
        );
        open(OpenAs::NewInstance)?;
        if Self::came_back(&mut is_running, &mut pause)? {
            Ok(())
        } else {
            Err(OpenError::NotBack)
        }
    }

    fn may_wake_another(other_copy: Result<bool, Failed>) -> Option<String> {
        match other_copy {
            Ok(false) => None,
            Ok(true) => Some("another copy of PR Watch runs".to_string()),
            Err(why) => Some(format!(
                "cannot tell whether another copy of PR Watch runs ({why})"
            )),
        }
    }

    fn came_back(
        is_running: &mut impl FnMut() -> Result<bool, Failure>,
        pause: &mut impl FnMut(Duration),
    ) -> Result<bool, OpenError> {
        let mut was_read = false;
        let mut unread = None;
        let back = Patience::RESTART.until(
            || match is_running() {
                Ok(running) => {
                    was_read = true;
                    running
                }
                Err(why) => {
                    unread = Some(why);
                    false
                }
            },
            pause,
        );
        match unread {
            Some(why) if !was_read => Err(OpenError::LockUnread(why.line)),
            _ => Ok(back),
        }
    }

    pub fn notify(json: &str) -> Reply {
        let banner = Banner::parse(json)
            .map_err(|why| usage(format!("the notification is not read: {why}")))?;
        Self::post(&banner)
    }

    #[cfg(target_os = "macos")]
    fn post(banner: &Banner) -> Reply {
        match Notifier::post(banner) {
            Posted::Done => Ok(String::new()),
            other => Err(refused(other.said())),
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn post(_banner: &Banner) -> Reply {
        Err(usage("notifications are posted by the Mac app only"))
    }

    pub fn icon(path: &str, size: Option<u32>) -> Reply {
        let dest = Path::new(path);
        let bytes = AppIcon::encode_file(dest, size)
            .map_err(|failed| usage(format!("the app icon could not be written: {failed}")))?;
        if let Some(dir) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)
                .map_err(|failed| usage(format!("the app icon could not be written: {failed}")))?;
        }
        std::fs::write(dest, bytes)
            .map_err(|failed| usage(format!("the app icon could not be written: {failed}")))?;
        Ok(String::new())
    }

    fn sweep_session_leftovers(state_dir: &StateDir) {
        let launch = Launch::new(state_dir);
        launch.sweep_launchd_files();
        let copies = launch.sweep_host_copies();
        if copies > 0 {
            log::action(&format!("old session host copies deleted: {copies}"));
        }
    }

    fn install_panic_hook(state_dir: StateDir) {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let said = format!("app: panicked: {info}");
            log::action(&said);
            prw_errors::Report::new("app", "error", &said).send(&state_dir);
            previous(info);
        }));
    }

    pub fn enqueue_show_window(state_dir: &StateDir) -> Result<(), Failure> {
        let db = Store::open_cli(state_dir, Role::App).map_err(usage)?;
        Asks::on(&db).enqueue(Ask::ShowWindow, &json!({}), &clock::stamp(clock::now()))?;
        Ok(())
    }

    pub(crate) fn acquire_lock(
        state_dir: &StateDir,
        relaunched: Option<window::Window>,
        wait: Duration,
    ) -> Result<Option<AppLock>, Failure> {
        if let Some(lock) = AppLock::acquire_with_wait(state_dir, relaunched.map(|_| wait))? {
            return Ok(Some(lock));
        }
        match relaunched {
            Some(window::Window::Hidden) => Ok(None),
            Some(window::Window::Shown) => Err(usage(
                "another PR Watch app holds this state folder and did not stop",
            )),
            None => {
                Self::enqueue_show_window(state_dir)?;
                Ok(None)
            }
        }
    }

    pub fn leave_tokio(tokio: Arc<tokio::runtime::Runtime>, stuck: bool) {
        if stuck {
            std::mem::forget(tokio);
        }
    }

    pub(crate) fn state_dir_for_window(
        found: Result<StateDir, StateDirError>,
        refuse: impl FnOnce(Refusal) -> eframe::Result,
    ) -> Result<StateDir, Failure> {
        Ok(Self::or_refuse(found, Refusal::no_settings, refuse)?)
    }

    pub(crate) fn or_refuse<T, E>(
        started: Result<T, E>,
        refusal: impl FnOnce(&E) -> Refusal,
        refuse: impl FnOnce(Refusal) -> eframe::Result,
    ) -> Result<T, E> {
        started.inspect_err(|why| {
            if let Err(failed) = refuse(refusal(why)) {
                log::action(&format!(
                    "app: the window with the reason did not open: {failed}"
                ));
            }
        })
    }

    fn no_database(why: &Failure) -> Refusal {
        Refusal::no_database(&why.line)
    }

    fn open_records(state_dir: &StateDir) {
        Spans::over_budget_to(prw_errors::Report::over_budget);
        prw_core::log::save_failed_to(prw_errors::Report::save_failed);
        Logs::new(state_dir).init();
        prw_types::uncounted::keep_in(state_dir.sleep_spans()).or_log("read of the sleep spans");
    }

    fn open(state_dir: &StateDir, relaunched: Option<window::Window>) -> Reply {
        prw_core::session::env::clear_marks();
        Store::set_process_role(Role::App);
        prw_adapters::session::launchd::allow();
        let Some(lock) = Self::acquire_lock(state_dir, relaunched, RESTART_WAIT)? else {
            return Ok(String::new());
        };
        Self::open_records(state_dir);
        prw_adapters::keychain::Keychain::in_dir(state_dir).on_start();
        Self::sweep_session_leftovers(state_dir);
        prw_core::started::Started::keep(Adapters::running_version);
        prw_errors::Report::release_from(Self::started_version);
        Self::install_panic_hook(state_dir.clone());

        let here = Here::find().map_err(|why| usage(why.to_string()))?;
        let parts: Arc<dyn prw_backend::BackendParts> = AppParts::new(state_dir);
        let program = std::env::current_exe().map_err(|why| usage(why.to_string()))?;
        let bundle = AppAround::bundle_of(&program);
        let refusal = Refusal::of(
            bundle.as_deref().unwrap_or(&program),
            &Self::tool_bin(&here.dir, "pr-watch", std::env::consts::EXE_SUFFIX),
            &Self::tool_bin(&here.dir, "ticket-workflow", std::env::consts::EXE_SUFFIX),
        );

        let tokio = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .map_err(|why| usage(format!("no runtime: {why}")))?,
        );
        let (show_tx, show_rx) = sync_channel(1);
        let (quit_tx, quit_rx) = sync_channel(1);
        let started = tokio.block_on(AppRuntime::start(
            state_dir.clone(),
            Arc::clone(&parts),
            lock,
            Some(show_tx),
            Some(quit_tx),
        ));
        let runtime = Self::or_refuse(started, Self::no_database, Window::refuse)?;

        if let Some(app) = here.app.clone() {
            tokio.spawn(async move {
                if let Err(why) =
                    tokio::task::spawn_blocking(move || AppRuntime::sweep_old_update(&app)).await
                {
                    tracing::debug!(%why, "sweep old update task failed");
                }
            });
        }

        let left_dir = state_dir.clone();
        let left_parts = Arc::clone(&parts);
        tokio.spawn(async move {
            if let Err(why) = tokio::task::spawn_blocking(move || {
                Rogue::end_leftovers(&left_dir, left_parts.sessions());
            })
            .await
            {
                tracing::debug!(%why, "end leftovers task failed");
            }
        });

        let around = AppAround::new(
            state_dir.clone(),
            &program,
            here.app.as_deref(),
            Arc::clone(&tokio),
            Arc::clone(&runtime),
        );
        let start = AppStart {
            around: Box::new(around),
            refusal,
            relaunched: relaunched.map(|w| w == window::Window::Shown),
            state_dir: state_dir.to_path_buf(),
            program,
            checkout: here.app.is_none(),
            show_window: Some(show_rx),
            quit_window: Some(quit_rx),
        };
        let open_rt = Arc::clone(&runtime);
        let outcome = Window::open(
            state_dir.window_layout(),
            |wake| Box::new(BackendPrw::new(open_rt, wake)),
            Some(start),
        );
        tokio.block_on(runtime.shutdown("window close"));
        Self::leave_tokio(tokio, runtime.watcher.stuck());
        outcome.map_err(|failed| usage(format!("the window did not open: {failed}")))?;
        Ok(String::new())
    }
}

#[cfg(test)]
#[path = "tests/runner.rs"]
mod tests;
