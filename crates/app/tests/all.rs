#![allow(clippy::disallowed_methods)]
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use prw_app::backend::BackendPrw;
use prw_app::parts::AppParts;
use prw_backend::{AppRuntime, ReadPath};
use prw_store::applock::AppLock;
use prw_store::asks::{Ask, Asks};
use prw_store::keep::Keep;
use prw_store::store::{Db, Store};
use prw_store::{DbChange, Role};
use prw_types::clock;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use prw_window::prw::Prw;
use prw_window::wake::Wake;
use serde_json::{json, Value};
use testkit::Sandbox;

const APP: &str = env!("CARGO_BIN_EXE_pr-watch-app");

fn app_sandbox() -> Sandbox {
    let s = Sandbox::answering(&json!([]));
    std::env::set_var("PRW_RELEASE_DIR", s.root().join("no-release"));
    s
}

fn worker_tag(prefix: &str, worker: usize, iter: usize) -> String {
    let w = char::from(b'a' + u8::try_from(worker).unwrap());
    let i = char::from(b'a' + u8::try_from(iter).unwrap());
    format!("{prefix}-{w}-{i}")
}

fn sibling(name: &str) -> PathBuf {
    let bin = Path::new(APP).with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    assert!(bin.is_file(), "missing sibling binary: {}", bin.display());
    bin
}

const STUCK_CHILD: &str = "PRW_STUCK_CHILD";

#[test]
fn a_runtime_left_with_a_stuck_thread_lets_the_process_end() {
    if std::env::var_os(STUCK_CHILD).is_some() {
        let tokio = Arc::new(tokio::runtime::Builder::new_multi_thread().build().unwrap());
        drop(tokio.spawn_blocking(|| loop {
            std::thread::park();
        }));
        prw_app::runner::Runner::leave_tokio(tokio, true);
        return;
    }
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "a_runtime_left_with_a_stuck_thread_lets_the_process_end",
            "--exact",
        ])
        .env(STUCK_CHILD, "1")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id().to_string();
    let (ended, ending) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = ended.send(child.wait().map(|status| status.success()));
    });

    let ended = ending.recv_timeout(Duration::from_secs(20));
    if ended.is_err() {
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid])
            .status();
    }
    assert!(
        matches!(ended, Ok(Ok(true))),
        "the process did not end: {ended:?}"
    );
}

#[test]
fn second_app_start_enqueues_show_window_and_exits_zero() {
    let s = Sandbox::new(APP);
    let state_dir = StateDir::new(s.state());
    let lock = AppLock::acquire(&state_dir, false)
        .unwrap()
        .expect("initial lock");
    assert!(AppLock::is_running(&state_dir).unwrap());

    let first = s
        .command(Path::new(APP))
        .args(["window", "--app"])
        .output()
        .expect("runs second app");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let db = Store::open_app(&state_dir).unwrap();
    let asks = Asks::on(&db).list().unwrap();
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert_eq!(asks[0].kind, Ask::ShowWindow);
    Asks::on(&db).finish_no_answer(asks[0].id).unwrap();

    let again = s
        .command(Path::new(APP))
        .output()
        .expect("runs second app without args");
    assert!(
        again.status.success(),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    let asks_again = Asks::on(&db).list().unwrap();
    assert_eq!(asks_again.len(), 1, "{asks_again:?}");
    assert_eq!(asks_again[0].kind, Ask::ShowWindow);
    drop(db);
    drop(lock);
}

#[test]
fn backend_prw_reads_arcswap_slices_and_notifies_changes_without_http() {
    Store::set_process_role(Role::App);
    let s = app_sandbox();
    let state_dir = StateDir::new(s.state());
    let lock = AppLock::acquire(&state_dir, false)
        .unwrap()
        .expect("initial lock");
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let parts = AppParts::new(&state_dir);
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            parts,
            lock,
            None,
            None,
        ))
        .unwrap();

    let prw = BackendPrw::new(Arc::clone(&runtime), Wake::default());
    let changes = prw.changes().expect("change channel");

    let external = Store::open_app(&state_dir).unwrap();
    Keep::on(&external)
        .serve_put("ui", r#"{"mode":"dark"}"#)
        .unwrap();
    drop(external);

    let deadline = clock::begin() + Duration::from_secs(20);
    let mut notified = false;
    let mut mode: Option<String> = None;
    while let Some(left) = deadline.checked_duration_since(clock::begin()) {
        if changes.recv_timeout(left).is_err() {
            break;
        }
        notified = true;
        let look = prw.look().recv().unwrap().unwrap();
        mode = look.to_look().mode;
        if mode.as_deref() == Some("dark") {
            break;
        }
    }
    assert!(
        notified,
        "DbWatch did not fire changes() after external DB write"
    );
    assert_eq!(mode.as_deref(), Some("dark"));

    tokio.block_on(runtime.shutdown("test"));
}

#[test]
fn twenty_processes_write_and_ask_concurrently_without_sqlite_busy() {
    Store::set_process_role(Role::App);
    let s = app_sandbox();
    let notify = s.root().join("notify.log");
    std::env::set_var("PRW_NOTIFY_LOG", &notify);
    let state_dir = StateDir::new(s.state());
    let lock = AppLock::acquire(&state_dir, false)
        .unwrap()
        .expect("initial lock");
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let parts = AppParts::new(&state_dir);
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            parts,
            lock,
            None,
            None,
        ))
        .unwrap();

    let pr_watch = sibling("pr-watch");
    let ticket_workflow = sibling("ticket-workflow");
    let state_str = s.state().to_string_lossy().into_owned();
    let notify_str = notify.to_string_lossy().into_owned();
    let no_release = s.root().join("no-release");

    let mut handles = Vec::with_capacity(20);
    for worker in 0..10usize {
        let bin = pr_watch.clone();
        let mut cmds = Vec::with_capacity(2);
        for iter in 0..2usize {
            let mut cmd = s.command(&bin);
            cmd.env("PRW_STATE_DIR", &state_str)
                .env("PRW_NOTIFY_LOG", &notify_str)
                .env("PRW_RELEASE_DIR", &no_release)
                .env("PRW_VERSION", "test")
                .args(["report", &worker_tag("pw", worker, iter), "--json"]);
            cmds.push(cmd);
        }
        handles.push(std::thread::spawn(move || {
            for mut cmd in cmds {
                let out = cmd.output().expect("pr-watch runs");
                let err = String::from_utf8_lossy(&out.stderr);
                assert!(
                    !err.contains("SQLITE_BUSY") && !err.contains("database is locked"),
                    "pr-watch SQLITE_BUSY: {err}"
                );
                assert!(out.status.success(), "pr-watch failed: {err}");
            }
        }));
    }

    for worker in 0..10usize {
        let bin = ticket_workflow.clone();
        let mut cmds = Vec::with_capacity(4);
        for iter in 0..2usize {
            let mut report = s.command(&bin);
            report
                .env("PRW_STATE_DIR", &state_str)
                .env("PRW_NOTIFY_LOG", &notify_str)
                .env("PRW_RELEASE_DIR", &no_release)
                .env("PRW_VERSION", "test")
                .args(["report", &worker_tag("tw", worker, iter), "--json"]);
            cmds.push((false, report));

            let mut status = s.command(&bin);
            status
                .env("PRW_STATE_DIR", &state_str)
                .env("PRW_NOTIFY_LOG", &notify_str)
                .env("PRW_RELEASE_DIR", &no_release)
                .env("PRW_VERSION", "test")
                .args(["status", "--json"]);
            cmds.push((true, status));
        }
        handles.push(std::thread::spawn(move || {
            for (is_status, mut cmd) in cmds {
                let out = cmd.output().expect("ticket-workflow runs");
                let err = String::from_utf8_lossy(&out.stderr);
                assert!(
                    !err.contains("SQLITE_BUSY") && !err.contains("database is locked"),
                    "ticket-workflow SQLITE_BUSY: {err}"
                );
                assert!(out.status.success(), "ticket-workflow failed: {err}");
                if is_status {
                    let text = String::from_utf8_lossy(&out.stdout);
                    let parsed: Value = serde_json::from_str(&text)
                        .unwrap_or_else(|why| panic!("status not json ({why}): {text}"));
                    assert_eq!(parsed["ok"], json!(true), "{parsed}");
                }
            }
        }));
    }

    for handle in handles {
        handle.join().expect("worker joined");
    }

    let db = Store::open_read(&state_dir.db()).unwrap();
    let seen: BTreeSet<String> = db
        .rx()
        .query_map(
            "SELECT message FROM error_history WHERE source = 'report'",
            [],
            |row| row.get(0),
        )
        .unwrap()
        .into_iter()
        .collect();
    let distinct_errors: i64 = db
        .rx()
        .query_row(
            "SELECT COUNT(*) FROM errors WHERE source = 'report'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(distinct_errors, 40, "lost distinct rows in errors");
    for worker in 0..10usize {
        for iter in 0..2usize {
            let pw = worker_tag("pw", worker, iter);
            let tw = worker_tag("tw", worker, iter);
            assert!(seen.contains(&pw), "lost report row {pw}");
            assert!(seen.contains(&tw), "lost report row {tw}");
        }
    }
    let left_asks: i64 = db
        .rx()
        .query_row("SELECT COUNT(*) FROM asks", [], |row| row.get(0))
        .unwrap();
    let left_answers: i64 = db
        .rx()
        .query_row("SELECT COUNT(*) FROM ask_answers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(left_asks, 0, "unfinished asks left");
    assert_eq!(left_answers, 0, "unconsumed ask_answers left");
    drop(db);

    tokio.block_on(runtime.shutdown("test"));
}

fn started(
    state_dir: &StateDir,
    quit_window: Option<std::sync::mpsc::SyncSender<prw_types::leave::Leave>>,
) -> (tokio::runtime::Runtime, Arc<AppRuntime>) {
    let lock = AppLock::acquire(state_dir, false)
        .unwrap()
        .expect("initial lock");
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            AppParts::new(state_dir),
            lock,
            None,
            quit_window,
        ))
        .unwrap();
    (tokio, runtime)
}

#[test]
fn a_quit_left_from_before_the_start_does_not_run() {
    Store::set_process_role(Role::App);
    let s = app_sandbox();
    let state_dir = StateDir::new(s.state());
    let db = Store::open_app(&state_dir).unwrap();
    Asks::on(&db)
        .enqueue(Ask::Quit, &json!({}), "2020-01-01T00:00:00Z")
        .unwrap();
    drop(db);
    let (quit_tx, quit_rx) = std::sync::mpsc::sync_channel(1);

    let (tokio, runtime) = started(&state_dir, Some(quit_tx));

    let db = Store::open_read(&state_dir.db()).unwrap();
    let left: i64 = db
        .rx()
        .query_row("SELECT COUNT(*) FROM asks", [], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 0, "the old quit is still queued");
    assert!(quit_rx.try_recv().is_err(), "the old quit ran");
    drop(db);
    tokio.block_on(runtime.shutdown("test"));
}

struct Busy {
    busy: std::sync::mpsc::Sender<()>,
    held: std::sync::mpsc::Receiver<()>,
}

impl DbChange for Busy {
    type Answer = ();

    fn apply(self, _: &mut Db) {
        let _ = self.busy.send(());
        let _ = self.held.recv();
    }
}

#[test]
fn the_usage_read_answers_while_the_writer_is_busy() {
    Store::set_process_role(Role::App);
    let s = app_sandbox();
    let state_dir = StateDir::new(s.state());
    let (tokio, runtime) = started(&state_dir, None);
    let (release, held) = std::sync::mpsc::channel::<()>();
    let (busy_tx, busy) = std::sync::mpsc::channel::<()>();
    let writer = runtime.write_handle().unwrap();
    let holder = std::thread::spawn(move || {
        writer.write_blocking(Busy {
            busy: busy_tx,
            held,
        })
    });
    busy.recv().unwrap();

    let reader = Arc::clone(&runtime);
    let (said_tx, said) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = said_tx.send(ReadPath::get_live(&reader, "/api/usage"));
    });
    let answer = said.recv_timeout(Duration::from_secs(20));

    let _ = release.send(());
    assert!(holder.join().unwrap().is_ok());
    assert!(answer.is_ok(), "the usage read waited for the writer");
    tokio.block_on(runtime.shutdown("test"));
}

#[test]
fn pr_watch_app_handles_git_credential_get_store_and_erase() {
    let s = Sandbox::new(APP);
    s.github_token("ghe.example.com", Some("ghe-secret"));
    let get = s.prw_with(
        &[],
        "protocol=https\nhost=ghe.example.com\n\n",
        &["git-credential", "get"],
    );
    assert_eq!(get.code, 0, "stderr: {}", get.err);
    assert_eq!(get.out, "username=x-access-token\npassword=ghe-secret\n");

    for args in [
        &["git-credential", "get"][..],
        &["git-credential", "store"],
        &["git-credential", "erase"],
    ] {
        let run = s.prw_with(&[], "protocol=https\nhost=unknown.example.com\n\n", args);
        assert_eq!(run.code, 0, "args={args:?} stderr={}", run.err);
        assert_eq!(run.out, "");
        assert!(!run.err.contains("usage: pr-watch-app"), "{}", run.err);
    }
}

#[test]
fn the_app_sees_that_an_update_swapped_its_program() {
    let dir = fresh_dir("prw-app-swap");
    let program = dir.join("PR Watch");
    std::fs::write(&program, "old").unwrap();
    let swapped = prw_app::swap::Swap::watch(
        program.clone(),
        Duration::from_millis(20),
        eframe::egui::Context::default(),
    );
    assert!(
        swapped.recv_timeout(Duration::from_millis(150)).is_err(),
        "nothing swapped it yet"
    );
    let new = dir.join("PR Watch.new");
    std::fs::write(&new, "new").unwrap();
    std::fs::rename(&new, &program).unwrap();
    assert!(swapped.recv_timeout(Duration::from_secs(3)).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_program_that_is_not_there_while_the_swap_runs_is_looked_at_again() {
    let dir = fresh_dir("prw-app-swap-mid");
    let program = dir.join("PR Watch");
    std::fs::write(&program, "old").unwrap();
    let swapped = prw_app::swap::Swap::watch(
        program.clone(),
        Duration::from_millis(20),
        eframe::egui::Context::default(),
    );
    std::fs::remove_file(&program).unwrap();
    assert!(swapped.recv_timeout(Duration::from_millis(200)).is_err());
    std::fs::write(&program, "new").unwrap();
    assert!(swapped.recv_timeout(Duration::from_secs(3)).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_layout_store_keeps_newest_write_under_burst() {
    use prw_app::layoutstore::FileLayoutStore;
    use prw_window::layout::LayoutStore;

    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("layout-burst-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("layout.json");
    let store = FileLayoutStore::new(file.clone());
    for i in 0..200 {
        store.write(format!(r#"{{"n":{i}}}"#));
    }
    drop(store);
    let deadline = clock::begin() + Duration::from_secs(2);
    let mut last = None;
    while clock::begin() < deadline {
        if let Ok(text) = std::fs::read_to_string(&file) {
            if text == r#"{"n":199}"# {
                last = Some(text);
                break;
            }
            last = Some(text);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(last.as_deref(), Some(r#"{"n":199}"#));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_open_of_a_chat_file_runs_on_its_own_thread_and_answers_the_openers_error() {
    Store::set_process_role(Role::App);
    let s = app_sandbox();
    let state_dir = StateDir::new(s.state());
    let lock = AppLock::acquire(&state_dir, false)
        .unwrap()
        .expect("initial lock");
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let parts = AppParts::new(&state_dir);
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            parts,
            lock,
            None,
            None,
        ))
        .unwrap();
    let prw = BackendPrw::new(Arc::clone(&runtime), Wake::default());
    let plan = s.root().join("plan.md");
    std::fs::write(&plan, "x").unwrap();
    let script = s.root().join("run.command");
    std::fs::write(&script, "x").unwrap();
    let log = s.root().join("open.log");
    std::env::set_var("PRW_OPEN_LOG", &log);
    assert_eq!(prw.open_path(plan.clone()).recv(), Ok(Ok(String::new())));
    assert_eq!(prw.open_path(script.clone()).recv(), Ok(Ok(String::new())));
    let asked: Vec<(String, String)> = std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(|line| {
            let value: Value = serde_json::from_str(line).unwrap();
            (
                value["what"].as_str().unwrap().to_owned(),
                value["path"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        asked,
        [
            ("open".to_owned(), plan.to_string_lossy().into_owned()),
            ("reveal".to_owned(), script.to_string_lossy().into_owned()),
        ]
    );
    std::env::set_var("PRW_OPEN_LOG", s.root().join("missing/open.log"));
    let refused = prw.open_path(plan).recv().unwrap().unwrap_err();
    assert!(
        refused.starts_with("the open log is not opened: "),
        "{refused}"
    );
    tokio.block_on(runtime.shutdown("test"));
}

#[test]
fn app_my_prs_answer_parses_into_window_type() {
    Store::set_process_role(Role::App);
    let s = app_sandbox();
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#);
    let state_dir = StateDir::new(s.state());
    let mut conn = Store::open_app(&state_dir).unwrap();
    let mut reg = prw_store::registry::Registry::default();
    prw_pr::register(&mut reg);
    let pic = prw_pr::picture::Picture {
        key: "api#214".into(),
        mine: true,
        ..prw_pr::picture::Picture::default()
    };
    Keep::on(&conn)
        .put_picture(
            prw_pr::engine::PR,
            "api#214",
            1_000,
            &serde_json::to_string(&pic).unwrap(),
        )
        .unwrap();
    let settings = prw_core::config::Settings::of(&state_dir);
    let mut ctx = prw_pr::engine::Ctx::new(&mut conn, &reg, &state_dir, &settings);
    ctx.now = 1_000;
    prw_pr::request::PullRequest::first_seen(
        &mut ctx,
        "api#214",
        prw_pr::event::PrEvent::SeenDraft,
        prw_pr::pr::Pr::Draft,
    )
    .unwrap();
    let pr = prw_pr::request::PullRequest::load(&ctx, "api#214").unwrap();
    pr.enter(
        &mut ctx,
        prw_pr::pr::Pr::InReview,
        prw_core::table::Who::App,
        "open",
    )
    .unwrap();
    drop(conn);

    let lock = AppLock::acquire(&state_dir, false)
        .unwrap()
        .expect("initial lock");
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let parts = AppParts::new(&state_dir);
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            parts,
            lock,
            None,
            None,
        ))
        .unwrap();
    let prw = BackendPrw::new(Arc::clone(&runtime), Wake::default());
    let my_prs: prw_window::myprs::MyPrs = prw.my_prs().recv().unwrap().unwrap();
    assert_eq!(my_prs.band.count, 1);
    assert_eq!(my_prs.band.cards.len(), 1);
    let card: &prw_window::myprs::Card = &my_prs.band.cards[0];
    assert_eq!(card.number, prw_types::PrNumber::new(214));
    tokio.block_on(runtime.shutdown("test"));
}

#[test]
fn app_reviews_answer_parses_into_window_type() {
    Store::set_process_role(Role::App);
    let s = app_sandbox();
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#);
    let state_dir = StateDir::new(s.state());
    let mut conn = Store::open_app(&state_dir).unwrap();
    let mut reg = prw_store::registry::Registry::default();
    prw_pr::register(&mut reg);
    let pic = prw_pr::picture::Picture {
        key: "api#220".into(),
        mine: false,
        ..prw_pr::picture::Picture::default()
    };
    Keep::on(&conn)
        .put_picture(
            prw_pr::engine::PR,
            "api#220",
            1_000,
            &serde_json::to_string(&pic).unwrap(),
        )
        .unwrap();
    let settings = prw_core::config::Settings::of(&state_dir);
    let mut ctx = prw_pr::engine::Ctx::new(&mut conn, &reg, &state_dir, &settings);
    ctx.now = 1_000;
    prw_pr::request::PullRequest::first_seen(
        &mut ctx,
        "api#220",
        prw_pr::event::PrEvent::SeenDraft,
        prw_pr::pr::Pr::Draft,
    )
    .unwrap();
    let pr = prw_pr::request::PullRequest::load(&ctx, "api#220").unwrap();
    pr.enter(
        &mut ctx,
        prw_pr::pr::Pr::InReview,
        prw_core::table::Who::App,
        "open",
    )
    .unwrap();
    drop(conn);

    let lock = AppLock::acquire(&state_dir, false)
        .unwrap()
        .expect("initial lock");
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let parts = AppParts::new(&state_dir);
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            parts,
            lock,
            None,
            None,
        ))
        .unwrap();
    let prw = BackendPrw::new(Arc::clone(&runtime), Wake::default());
    let reviews: prw_window::reviews::Reviews = prw.reviews().recv().unwrap().unwrap();
    let row: &prw_window::reviews::ReviewRow = reviews
        .band
        .bands
        .iter()
        .flat_map(|band| band.rows.iter())
        .find(|row| row.key == "api#220")
        .expect("api#220 in review bands");
    assert_eq!(row.number, prw_types::PrNumber::new(220));
    tokio.block_on(runtime.shutdown("test"));
}

#[test]
fn app_chat_answer_parses_into_window_thread() {
    Store::set_process_role(Role::App);
    let s = app_sandbox();
    let state_dir = StateDir::new(s.state());
    let mut conn = Store::open_app(&state_dir).unwrap();
    let chat =
        prw_store::chat::Chat::open_record(&mut conn, &json!({"name": "contract"}), 10).unwrap();
    prw_store::chat::Chat::add(
        &mut conn,
        &chat.id,
        "you",
        "action",
        "Create it",
        &json!({}),
        11,
    )
    .unwrap();
    drop(conn);

    let lock = AppLock::acquire(&state_dir, false)
        .unwrap()
        .expect("initial lock");
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let parts = AppParts::new(&state_dir);
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            parts,
            lock,
            None,
            None,
        ))
        .unwrap();
    let prw = BackendPrw::new(Arc::clone(&runtime), Wake::default());
    let answer: prw_window::chat::ThreadAnswer =
        prw.chat_read(chat.id.clone(), 0).recv().unwrap().unwrap();
    let thread = prw_window::chat::Thread::from(answer);
    assert!(
        thread.messages.iter().any(|m| m.text == "Create it"),
        "{:?}",
        thread.messages
    );
    tokio.block_on(runtime.shutdown("test"));
}
