use crate::common;
use crate::panelled;

use crate::common::Told as Said;
use common::bars::Bars;
use common::fixed::{REVIEWS_GO_WORLD, TICKETS_WORLD, WORLD as MY_PRS_WORLD};
use common::watching::{go_world, Watching};
use common::windowed::served;
use eframe::egui::{self, Context, ViewportCommand, ViewportId};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use panelled::Panelled;
use prw_answers::uninstall::AppFate;
use prw_types::leave::Leave;
use prw_types::statedir::StateDirError;
use prw_ui::theme::{Palette, ASK_WIDTH, BODY, SPRING_NIGHT};
use prw_ui::themes::SPRING;
use prw_window::app::App;
use prw_window::appstart::AppStart;
use prw_window::around::{Around, Knocking};
use prw_window::banner::Banner;
use prw_window::heard::Heard;
use prw_window::loginitem::{Login, LoginFailed, LoginItem, LoginState, LOOK_EVERY};
use prw_window::menuaction::MenuAction;
use prw_window::myprs::MyPrs;
use prw_window::noprw::NoPrw;
use prw_window::pane::Pane;
use prw_window::panel::PanelAnswer;
use prw_window::presence::{Knock, Presence};
use prw_window::prw::Prw;
use prw_window::quit::Quit;
use prw_window::refusal::Refusal;
use prw_window::reviews::Reviews;
use prw_window::shell::{Shell, Told};
use prw_window::systemerror::SystemError;
use prw_window::traymenu::{Choice, Entry, TrayMenu};
use prw_window::wake::Wake;
use prw_window::window::Window;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, ThreadId};
use std::time::Duration;

const WORLD: &str = include_str!("worlds/panel.json");
const OFF: &str = include_str!("worlds/panel-off.json");

#[derive(Default)]
struct Asked {
    calls: Mutex<Vec<String>>,
    stop: Mutex<Option<Sender<String>>>,
    forwards: Mutex<Vec<Forward>>,
    app_after_uninstall: AppFate,
}

struct Forward {
    from: Knocking,
    knocks: SyncSender<Knock>,
}

impl Asked {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn begin_stop(&self) -> Receiver<String> {
        let (send, receive) = channel();
        *self.stop.lock().unwrap() = Some(send);
        receive
    }

    fn finish_stop(&self) {
        let stop = self.stop.lock().unwrap().take().expect("a stop began");
        stop.send("prw serve stopped".into()).unwrap();
    }

    fn answer_the_stop(self: &Arc<Self>) -> JoinHandle<()> {
        let told = Arc::clone(self);
        std::thread::spawn(move || {
            while told.stop.lock().unwrap().is_none() {
                std::thread::sleep(Duration::from_millis(5));
            }
            told.finish_stop();
        })
    }

    fn forward_all(&self) {
        for Forward { from, knocks } in self.forwards.lock().unwrap().drain(..) {
            for knock in from {
                knocks.send(knock).unwrap();
            }
        }
    }
}

struct FakeAround(Arc<Asked>);

impl Around for FakeAround {
    fn stop_everything(&self, reason: &str) -> Receiver<String> {
        self.0.calls.lock().unwrap().push(format!("stop {reason}"));
        self.0.begin_stop()
    }

    fn leaving(&self, shown: bool, reason: &str) -> Receiver<String> {
        self.0
            .calls
            .lock()
            .unwrap()
            .push(format!("leaving shown={shown} {reason}"));
        self.0.begin_stop()
    }

    fn leaving_to(&self, bundle: &Path, shown: bool, reason: &str) -> Receiver<String> {
        self.0.calls.lock().unwrap().push(format!(
            "leaving_to {} shown={shown} {reason}",
            bundle.display()
        ));
        self.0.begin_stop()
    }

    fn report(&self, message: &str, detail: &str) {
        self.0
            .calls
            .lock()
            .unwrap()
            .push(format!("report {message} | {detail}"));
    }

    fn uninstalled(&self) {
        self.0.calls.lock().unwrap().push("uninstalled".into());
    }

    fn app_after_uninstall(&self) -> AppFate {
        self.0.app_after_uninstall
    }

    fn trash_app(&self) -> Result<(), SystemError> {
        self.0.calls.lock().unwrap().push("trash".into());
        Ok(())
    }

    fn wait_exit(&self, done: Option<Receiver<String>>, reason: &str) {
        let rx = done.unwrap_or_else(|| self.stop_everything(reason));
        let _ = rx.recv();
    }

    fn forward_knock(&self, from: Knocking, knocks: SyncSender<Knock>, _ctx: Context) {
        let forward = Forward { from, knocks };
        self.0.forwards.lock().unwrap().push(forward);
    }
}

type Asks = Arc<Mutex<Vec<&'static str>>>;

struct FakeLogin {
    state: Arc<Mutex<LoginState>>,
    asked: Asks,
    refuses: Option<&'static str>,
    approval: bool,
}

impl FakeLogin {
    fn new() -> (Self, Arc<Mutex<LoginState>>, Asks) {
        let state = Arc::new(Mutex::new(LoginState::Off));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let fake = FakeLogin {
            state: Arc::clone(&state),
            asked: Arc::clone(&asked),
            refuses: None,
            approval: false,
        };
        (fake, state, asked)
    }
}

impl LoginItem for FakeLogin {
    fn state(&self) -> LoginState {
        *self.state.lock().unwrap()
    }

    fn register(&self) -> Result<(), SystemError> {
        self.asked.lock().unwrap().push("register");
        if let Some(why) = self.refuses {
            return Err(SystemError::Login(why.into()));
        }
        *self.state.lock().unwrap() = if self.approval {
            LoginState::NeedsApproval
        } else {
            LoginState::On
        };
        Ok(())
    }

    fn unregister(&self) -> Result<(), SystemError> {
        self.asked.lock().unwrap().push("unregister");
        if let Some(why) = self.refuses {
            return Err(SystemError::Login(why.into()));
        }
        *self.state.lock().unwrap() = LoginState::Off;
        Ok(())
    }

    fn open_settings(&self) {
        self.asked.lock().unwrap().push("open settings");
    }
}

fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("prw-shell-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn the_first_start_opens_at_login_and_no_later_start_asks_again() {
    let dir = folder("login-once");
    let (fake, state, asked) = FakeLogin::new();
    let mut login = Login::new(
        Box::new(fake),
        Box::new(crate::common::FileAsked(dir.join("login-asked"))),
    );
    login.once_by_default().unwrap();
    assert_eq!(*state.lock().unwrap(), LoginState::On);
    login.toggle().unwrap();
    login.once_by_default().unwrap();
    assert_eq!(*state.lock().unwrap(), LoginState::Off);
    assert_eq!(*asked.lock().unwrap(), ["register", "unregister"]);
}

#[test]
fn a_refused_login_item_says_why_and_a_wait_for_approval_is_a_refusal_too() {
    let dir = folder("login-refused");
    let (mut fake, _, _) = FakeLogin::new();
    fake.refuses = Some("not in a bundle");
    let login = Login::new(
        Box::new(fake),
        Box::new(crate::common::FileAsked(dir.join("login-asked"))),
    );
    let failed = login.once_by_default().unwrap_err();
    assert_eq!(
        failed,
        LoginFailed {
            way: "on",
            detail: "not in a bundle".into()
        }
    );
    let (title, text) = failed.words();
    assert_eq!(title, "Open at Login could not be turned on");
    assert_eq!(
        text,
        "Turn PR Watch on in System Settings → General → Login Items."
    );
    let (message, detail) = failed.error();
    assert_eq!(
        message,
        "Open at Login could not be turned on. Turn PR Watch on in System Settings → General → Login Items."
    );
    assert_eq!(detail, "not in a bundle");

    let (mut waiting, _, _) = FakeLogin::new();
    waiting.approval = true;
    let mut login = Login::new(
        Box::new(waiting),
        Box::new(crate::common::FileAsked(dir.join("login-asked-2"))),
    );
    assert_eq!(
        login.toggle().unwrap_err().detail,
        "it waits for your approval in System Settings"
    );
}

#[test]
fn an_uninstall_takes_the_login_item_and_its_mark_away_so_a_reinstall_opens_at_login_again() {
    let dir = folder("login-forget");
    let (fake, state, asked) = FakeLogin::new();
    let mut login = Login::new(
        Box::new(fake),
        Box::new(crate::common::FileAsked(dir.join("login-asked"))),
    );
    login.once_by_default().unwrap();
    login.forget();
    assert_eq!(*state.lock().unwrap(), LoginState::Off);
    assert!(!dir.join("login-asked").exists());
    login.once_by_default().unwrap();
    assert_eq!(
        *asked.lock().unwrap(),
        ["register", "unregister", "register"]
    );
}

struct CountingLogin {
    state: Arc<Mutex<LoginState>>,
    looks: Arc<AtomicUsize>,
}

impl CountingLogin {
    fn new() -> (Self, Arc<Mutex<LoginState>>, Arc<AtomicUsize>) {
        let state = Arc::new(Mutex::new(LoginState::Off));
        let looks = Arc::new(AtomicUsize::new(0));
        let counting = CountingLogin {
            state: Arc::clone(&state),
            looks: Arc::clone(&looks),
        };
        (counting, state, looks)
    }
}

impl LoginItem for CountingLogin {
    fn state(&self) -> LoginState {
        self.looks.fetch_add(1, Ordering::SeqCst);
        *self.state.lock().unwrap()
    }

    fn register(&self) -> Result<(), SystemError> {
        *self.state.lock().unwrap() = LoginState::On;
        Ok(())
    }

    fn unregister(&self) -> Result<(), SystemError> {
        *self.state.lock().unwrap() = LoginState::Off;
        Ok(())
    }

    fn open_settings(&self) {}
}

fn waking() -> (Wake, Receiver<()>) {
    let (woken, came) = channel();
    (
        Wake::new(move || {
            let _ = woken.send(());
        }),
        came,
    )
}

fn answer_came(came: &Receiver<()>) {
    came.recv_timeout(Duration::from_secs(10)).unwrap();
}

#[test]
fn sixty_frames_in_a_second_ask_macos_for_the_login_item_once() {
    let dir = folder("login-looks");
    let (counting, state, looks) = CountingLogin::new();
    let (wake, came) = waking();
    let mut login = Login::new(
        Box::new(counting),
        Box::new(crate::common::FileAsked(dir.join("login-asked"))),
    )
    .with_wake(wake);
    assert_eq!(login.seen_on(0.0), None, "no answer yet: unknown");
    answer_came(&came);
    for frame in 1..60 {
        assert_eq!(login.seen_on(f64::from(frame) / 60.0), Some(false));
    }
    assert_eq!(looks.load(Ordering::SeqCst), 1);
    *state.lock().unwrap() = LoginState::On;
    assert_eq!(
        login.seen_on(0.99),
        Some(false),
        "the kept answer, not yet asked again"
    );
    assert_eq!(
        login.seen_on(LOOK_EVERY),
        Some(false),
        "the new look has not answered"
    );
    answer_came(&came);
    assert_eq!(
        login.seen_on(LOOK_EVERY + 0.01),
        Some(true),
        "the state set meanwhile"
    );
    assert_eq!(looks.load(Ordering::SeqCst), 2);
}

#[test]
fn a_login_toggle_shows_in_the_next_frame() {
    let dir = folder("login-toggle-seen");
    let (counting, _, _) = CountingLogin::new();
    let (wake, came) = waking();
    let mut login = Login::new(
        Box::new(counting),
        Box::new(crate::common::FileAsked(dir.join("login-asked"))),
    )
    .with_wake(wake);
    assert_eq!(login.seen_on(0.0), None);
    answer_came(&came);
    assert_eq!(login.seen_on(0.1), Some(false));
    login.toggle().unwrap();
    assert_eq!(
        login.seen_on(0.2),
        Some(true),
        "on before any new look comes in"
    );
}

struct WhereLogin(Arc<Mutex<Vec<ThreadId>>>);

impl LoginItem for WhereLogin {
    fn state(&self) -> LoginState {
        self.0.lock().unwrap().push(std::thread::current().id());
        LoginState::On
    }

    fn register(&self) -> Result<(), SystemError> {
        Ok(())
    }

    fn unregister(&self) -> Result<(), SystemError> {
        Ok(())
    }

    fn open_settings(&self) {}
}

#[test]
fn the_look_at_the_login_item_runs_off_the_frames_thread_and_wakes_the_window() {
    let dir = folder("login-thread");
    let looked_on = Arc::new(Mutex::new(Vec::new()));
    let (wake, came) = waking();
    let mut login = Login::new(
        Box::new(WhereLogin(Arc::clone(&looked_on))),
        Box::new(crate::common::FileAsked(dir.join("login-asked"))),
    )
    .with_wake(wake);
    login.seen_on(0.0);
    answer_came(&came);
    let threads = looked_on.lock().unwrap().clone();
    assert!(!threads.is_empty(), "macOS was asked");
    assert!(!threads.contains(&std::thread::current().id()));
}

#[test]
fn a_login_toggle_off_asks_macos_for_no_state_on_the_frames_thread() {
    let dir = folder("login-toggle-thread");
    let looked_on = Arc::new(Mutex::new(Vec::new()));
    let (wake, came) = waking();
    let mut login = Login::new(
        Box::new(WhereLogin(Arc::clone(&looked_on))),
        Box::new(crate::common::FileAsked(dir.join("login-asked"))),
    )
    .with_wake(wake);
    login.seen_on(0.0);
    answer_came(&came);
    assert_eq!(login.seen_on(0.1), Some(true));
    looked_on.lock().unwrap().clear();
    login.toggle().unwrap();
    assert_eq!(
        login.seen_on(0.2),
        Some(false),
        "off before any new look comes in"
    );
    assert!(!looked_on
        .lock()
        .unwrap()
        .contains(&std::thread::current().id()));
}

#[test]
fn quit_stops_everything_once_and_ends_when_that_is_done() {
    let told = Arc::new(Asked::default());
    let around = FakeAround(Arc::clone(&told));
    let mut quit = Quit::default();
    quit.begin(&around, 0.0, "tray menu");
    quit.begin(&around, 1.0, "cmd-q / macos");
    assert_eq!(
        told.calls(),
        ["stop tray menu"],
        "a second ask runs no second stop"
    );
    assert!(quit.is_stopping());
    assert!(!quit.finished(2.0), "the stop has not answered");
    told.finish_stop();
    assert!(quit.finished(3.0));
    assert!(!quit.is_stopping());
}

#[test]
fn a_quit_that_takes_two_minutes_ends_anyway() {
    let told = Arc::new(Asked::default());
    let around = FakeAround(Arc::clone(&told));
    let mut quit = Quit::default();
    quit.begin(&around, 10.0, "tray menu");
    assert!(!quit.finished(129.0));
    assert!(quit.finished(130.0));
}

#[test]
fn a_way_out_that_is_not_quit_stops_everything_as_the_app_ends() {
    let told = Arc::new(Asked::default());
    let around = FakeAround(Arc::clone(&told));
    let mut quit = Quit::default();
    let stopper = told.answer_the_stop();
    quit.on_exit(&around);
    stopper.join().unwrap();
    assert_eq!(told.calls(), ["stop window close"]);
    quit.on_exit(&around);
    assert_eq!(told.calls(), ["stop window close"]);
}

#[test]
fn an_update_or_an_uninstall_ends_the_app_with_no_stop() {
    let told = Arc::new(Asked::default());
    let around = FakeAround(Arc::clone(&told));
    let mut quit = Quit::default();
    quit.leave_alone();
    quit.on_exit(&around);
    assert_eq!(told.calls(), Vec::<String>::new());
}

#[test]
fn a_copy_on_the_disk_image_or_in_quarantine_is_asked_to_move_to_applications() {
    let program = std::env::current_exe().unwrap();
    for bundle in [
        "/Volumes/PR Watch/PR Watch.app",
        "/private/var/folders/x/AppTranslocation/ABC/d/PR Watch.app",
    ] {
        let refusal = Refusal::of(Path::new(bundle), &program, &program).expect(bundle);
        assert_eq!(refusal.title, "Move PR Watch to Applications first");
        assert_eq!(
            refusal.text,
            "Drag PR Watch from the disk image to the Applications folder, then open it from there."
        );
    }
    assert_eq!(
        Refusal::of(Path::new("/Applications/PR Watch.app"), &program, &program),
        None
    );
}

#[test]
fn a_copy_with_no_program_says_so() {
    let program = std::env::current_exe().unwrap();
    let missing = Path::new("/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/missing");
    let refusal = Refusal::of(Path::new("/Applications/PR Watch.app"), missing, &program).unwrap();
    assert_eq!(refusal.title, "PR Watch cannot find its program");
    assert!(refusal.text.contains("bin/pr-watch"));
    let refusal = Refusal::of(Path::new("/Applications/PR Watch.app"), &program, missing).unwrap();
    assert_eq!(refusal.title, "PR Watch cannot find its program");
    assert!(refusal.text.contains("bin/ticket-workflow"));
}

#[test]
fn the_refusal_is_the_only_thing_the_window_draws_and_its_quit_ends_the_app() {
    let (prw, _) = Panelled::new(&[WORLD]);
    let layout = folder("refusal").join("layout.json");
    let refusal = Refusal {
        title: "Move PR Watch to Applications first".into(),
        text: "Drag it.".into(),
    };
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1000.0, 700.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)).with_refusal(refusal));
    harness.run_steps(3);
    harness.get_by_label("Move PR Watch to Applications first");
    harness.get_by_label("Drag it.");
    assert!(harness.query_by_label("Check now").is_none());
    harness.get_by_label("Quit").click();
    let (commands, _) = collected(&mut harness, 3);
    assert!(commands.contains(&ViewportCommand::Close));
}

const NEWER: &str =
    "/x/pr-watch.db is from a newer PR Watch (schema 30, this build knows 28): update PR Watch";

fn refused_for(why: &str, palette: &'static Palette) -> Harness<'static, App> {
    refused_at(Refusal::no_database(why), palette, 1000.0)
}

fn refused_at(refusal: Refusal, palette: &'static Palette, width: f32) -> Harness<'static, App> {
    let mut harness = prw_ui::kit_harness::builder(palette, crate::common::setup)
        .with_size(egui::vec2(width, 700.0))
        .build_eframe(move |_cc| Window::refused(refusal));
    harness.run_steps(3);
    harness
}

#[test]
fn a_database_that_does_not_open_is_told_with_its_reason_and_quit_ends_the_app() {
    let mut harness = refused_for(NEWER, &SPRING_NIGHT);
    harness.get_by_label("PR Watch cannot open its database");
    harness.get_by_label(
        "/x/pr-watch.db is from a newer PR Watch (schema 30, this build knows 28): update PR Watch. Nothing was changed.",
    );
    assert!(harness.query_by_label("Check now").is_none());
    harness.get_by_label("Quit").click();
    let (commands, _) = collected(&mut harness, 3);
    assert!(commands.contains(&ViewportCommand::Close));
}

#[test]
fn closing_the_window_of_a_database_that_does_not_open_ends_the_app() {
    assert_close_ends_the_app(refused_for(NEWER, &SPRING_NIGHT));
}

fn assert_close_ends_the_app(mut harness: Harness<'static, App>) {
    harness
        .input_mut()
        .viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .events
        .push(egui::ViewportEvent::Close);
    let (commands, _) = collected(&mut harness, 3);
    assert!(!commands.contains(&ViewportCommand::CancelClose));
    assert!(!commands.contains(&ViewportCommand::Visible(false)));
}

struct Started {
    harness: Harness<'static, App>,
    told: Arc<Asked>,
    show_window: Sender<()>,
    quit_window: Sender<Leave>,
}

impl Started {
    fn new(name: &str, relaunched: Option<bool>, refusal: Option<Refusal>) -> Self {
        let (prw, _) = Panelled::new(&[WORLD]);
        let dir = folder(name);
        let told = Arc::new(Asked::default());
        let (show_window, show_asked) = channel();
        let (quit_window, quit_asked) = channel();
        let start = AppStart {
            around: Box::new(FakeAround(Arc::clone(&told))),
            refusal,
            relaunched,
            state_dir: dir.clone(),
            program: dir.join("pr-watch"),
            checkout: true,
            show_window: Some(show_asked),
            quit_window: Some(quit_asked),
        };
        let layout = dir.join("layout.json");
        let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1000.0, 700.0))
            .build_eframe(move |cc| {
                let app = App::new(layout, Box::new(prw));
                start.apply(app, &cc.egui_ctx, Wake::of_root(&cc.egui_ctx))
            });
        harness.run_steps(3);
        Started {
            harness,
            told,
            show_window,
            quit_window,
        }
    }

    fn refused(name: &str) -> Self {
        let refusal = Refusal {
            title: "Move PR Watch to Applications first".into(),
            text: "Drag it.".into(),
        };
        let started = Self::new(name, None, Some(refusal));
        started
            .harness
            .get_by_label("Move PR Watch to Applications first");
        started
    }

    fn after_the_asks(self) -> (Harness<'static, App>, Vec<ViewportCommand>) {
        let Started {
            mut harness,
            told,
            show_window,
            quit_window,
        } = self;
        drop((show_window, quit_window));
        told.forward_all();
        let (commands, _) = collected(&mut harness, 3);
        (harness, commands)
    }
}

#[test]
fn a_second_start_shows_the_window_of_an_app_that_came_back_hidden() {
    let started = Started::new("start-hidden", Some(false), None);
    assert!(started.harness.state().is_hidden());
    started.show_window.send(()).unwrap();
    let (harness, commands) = started.after_the_asks();
    assert!(commands.contains(&ViewportCommand::Visible(true)));
    assert!(!harness.state().is_hidden());
}

#[test]
fn closing_the_window_that_refuses_to_start_ends_the_app() {
    assert_close_ends_the_app(Started::refused("refused-close").harness);
}

#[test]
fn prw_quit_and_a_restart_end_the_app_that_refuses_to_start() {
    for (name, leave) in [
        ("refused-quit", Leave::Quit),
        ("refused-restart", Leave::Restart),
    ] {
        let started = Started::refused(name);
        started.quit_window.send(leave).unwrap();
        let (_, commands) = started.after_the_asks();
        assert!(
            commands.contains(&ViewportCommand::Close),
            "{name}: {commands:?}"
        );
    }
}

#[test]
fn a_second_start_brings_the_window_that_refuses_to_start_to_the_front() {
    let started = Started::refused("refused-second-start");
    started.show_window.send(()).unwrap();
    let (_, commands) = started.after_the_asks();
    assert!(commands.contains(&ViewportCommand::Focus), "{commands:?}");
}

#[test]
fn a_long_path_in_the_reason_wraps_inside_the_dialog() {
    let path = format!(
        "/tmp/claude-1000/{}/pr-watch.db",
        "a-long-folder-name".repeat(12)
    );
    let why = format!("{path} cannot be opened: unable to open database file");
    let harness = refused_for(&why, &SPRING_NIGHT);
    let text = harness
        .get_by_label(&format!("{why}. Nothing was changed."))
        .rect();
    assert!(
        text.width() <= ASK_WIDTH,
        "{text:?} is wider than the dialog"
    );
    assert!(text.height() > 3.0 * BODY, "{text:?} is one line");
}

#[test]
fn a_config_variable_that_names_no_config_file_is_told_with_the_way_out() {
    let refusal = Refusal::no_settings(&StateDirError::NotAConfigFile("/x/my.json".into()));
    assert_eq!(refusal.title, "PR Watch cannot find its settings");
    assert_eq!(
        refusal.text,
        "PR_WATCH_CONFIG must name a config.json file by its full path: /x/my.json\nCorrect or remove PR_WATCH_CONFIG, then open PR Watch again."
    );
}

#[test]
fn a_folder_error_that_says_what_to_do_gets_no_second_sentence() {
    let refusal = Refusal::no_settings(&StateDirError::NoHome);
    assert_eq!(refusal.title, "PR Watch cannot find its settings");
    assert_eq!(
        refusal.text,
        "the home folder is not known: set PRW_STATE_DIR or pass --state-dir"
    );
}

fn long_config() -> Refusal {
    let folders = "/tmp/claude-1000/";
    let file = "/my.json";
    let filler = "a-long-folder-name".repeat(12);
    let path = format!(
        "{folders}{}{file}",
        &filler[..200 - folders.len() - file.len()]
    );
    assert_eq!(path.len(), 200);
    Refusal::no_settings(&StateDirError::NotAConfigFile(path.into()))
}

#[test]
fn a_long_config_path_wraps_inside_the_dialog_of_a_narrow_window() {
    let refusal = long_config();
    let text = refusal.text.clone();
    let harness = refused_at(refusal, &SPRING_NIGHT, 480.0);
    let words = harness.get_by_label(&text).rect();
    assert!(
        words.width() <= ASK_WIDTH,
        "{words:?} is wider than the dialog"
    );
    assert!(
        words.left() >= 0.0 && words.right() <= 480.0,
        "{words:?} leaves the window"
    );
    assert!(words.height() > 5.0 * BODY, "{words:?} is cut");
}

#[test]
fn refused_settings_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    std::fs::create_dir_all(&folder).unwrap();
    for (name, palette) in [("dark", &SPRING_NIGHT), ("light", &SPRING)] {
        refused_at(long_config(), palette, 480.0)
            .render()
            .expect("draw the window")
            .save(Path::new(&folder).join(format!("refused-settings-{name}.png")))
            .unwrap();
    }
}

#[test]
fn a_window_with_no_data_code_writes_no_layout_file() {
    let layout = folder("refused-layout").join("layout.json");
    let kept = layout.clone();
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(1000.0, 700.0))
        .build_eframe(move |_cc| {
            App::new(layout, Box::new(NoPrw)).with_refusal(Refusal::no_database(NEWER))
        });
    harness.run_steps(3);
    harness.state_mut().keep_layout();
    assert!(!kept.exists());
}

#[test]
fn refused_database_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    std::fs::create_dir_all(&folder).unwrap();
    let long = "/tmp/claude-1000/a-folder-with-a-long-name/another-folder-with-a-long-name/state/pr-watch.db cannot be opened: unable to open database file";
    for (name, palette) in [("dark", &SPRING_NIGHT), ("light", &SPRING)] {
        for (reason, why) in [("newer", NEWER), ("long-path", long)] {
            refused_for(why, palette)
                .render()
                .expect("draw the window")
                .save(Path::new(&folder).join(format!("refused-database-{reason}-{name}.png")))
                .unwrap();
        }
    }
}

#[test]
fn a_click_on_a_notification_tells_the_app_what_it_opens() {
    let banner = Banner::parse(
        r#"{"title":"PR Watch","message":"Your turn","card":"api/209","group":"api/209"}"#,
    )
    .unwrap();
    assert_eq!(banner.target().as_deref(), Some("card:api/209"));
    assert_eq!(
        Heard::of(banner.target().as_deref()),
        Heard::Card("api#209".into())
    );
    let link = Banner::parse(r#"{"title":"PR Watch","message":"x","url":"https://example.com/p"}"#)
        .unwrap();
    assert_eq!(
        Heard::of(link.target().as_deref()),
        Heard::Link("https://example.com/p".into())
    );
    let plain = Banner::parse(r#"{"title":"PR Watch","message":"x"}"#).unwrap();
    assert_eq!(plain.target(), None);
    assert_eq!(Heard::of(None), Heard::Show);
}

#[cfg(target_os = "macos")]
#[test]
fn the_system_opens_the_app_at_login_by_an_open_application_event_with_the_login_item_property() {
    use prw_window::loginlaunch::LoginLaunch;
    let oapp = u32::from_be_bytes(*b"oapp");
    let lgit = u32::from_be_bytes(*b"lgit");
    assert!(LoginLaunch::is(oapp, Some(lgit)));
    assert!(
        !LoginLaunch::is(oapp, None),
        "a launch by hand has no property"
    );
    assert!(!LoginLaunch::is(u32::from_be_bytes(*b"odoc"), Some(lgit)));
    assert!(!LoginLaunch::detect());
}

fn answer(world: &str) -> PanelAnswer {
    serde_json::from_str::<PanelAnswer>(world).unwrap()
}

fn titles(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| match entry {
            Entry::Line(text) => format!("line: {text}"),
            Entry::Item {
                title,
                enabled,
                checked,
                ..
            } => format!(
                "{title}{}{}",
                if *enabled { "" } else { " (greyed)" },
                match checked {
                    Some(true) => " [x]",
                    Some(false) => " [ ]",
                    None => "",
                }
            ),
            Entry::Separator => "---".into(),
        })
        .collect()
}

#[test]
fn the_menu_on_a_working_day() {
    let working = answer(WORLD);
    let menu = TrayMenu {
        answer: Some(&working),
        lost: None,
        checking: false,
        login_on: Some(true),
    };
    let said = titles(&menu.entries());
    assert!(said[0].starts_with("line: "), "{said:?}");
    assert_eq!(
        &said[1..],
        [
            "Update to v1.261.17…",
            "---",
            "Open PR Watch",
            "Check Now",
            "Settings…",
            "---",
            "Open at Login [x]",
            "Uninstall PR Watch…",
            "---",
            "Quit PR Watch (stops watching)",
        ]
    );
}

#[test]
fn the_menu_shows_no_state_of_open_at_login_until_it_is_known() {
    let working = answer(WORLD);
    let menu = TrayMenu {
        answer: Some(&working),
        lost: None,
        checking: false,
        login_on: None,
    };
    let said = titles(&menu.entries());
    assert!(
        !said.iter().any(|entry| entry.starts_with("Open at Login")),
        "{said:?}"
    );
}

#[test]
fn the_menu_while_shut_down_offers_power_on_and_no_check() {
    let off = answer(OFF);
    let menu = TrayMenu {
        answer: Some(&off),
        lost: None,
        checking: false,
        login_on: Some(false),
    };
    let said = titles(&menu.entries());
    assert!(said.contains(&"Check Now (greyed)".to_string()), "{said:?}");
    assert!(said.contains(&"Power On".to_string()), "{said:?}");
    assert!(said.contains(&"Open at Login [ ]".to_string()), "{said:?}");
}

#[test]
fn the_menu_while_a_check_runs_and_before_the_dashboard_answers() {
    let working = answer(WORLD);
    let running = TrayMenu {
        answer: Some(&working),
        lost: None,
        checking: true,
        login_on: Some(false),
    };
    assert!(titles(&running.entries()).contains(&"Checking…".to_string()));
    let silent = TrayMenu {
        answer: None,
        lost: Some("prw serve is not running"),
        checking: false,
        login_on: Some(false),
    };
    let said = titles(&silent.entries());
    assert_eq!(said[0], "line: prw serve is not running");
    assert!(said.contains(&"Check Now (greyed)".to_string()), "{said:?}");
    assert!(said.contains(&"Open PR Watch".to_string()), "{said:?}");
    assert!(said.contains(&"Settings…".to_string()), "{said:?}");
}

#[test]
fn each_row_of_the_menu_has_its_own_id_the_mac_hands_back() {
    for choice in [
        Choice::OpenWindow,
        Choice::CheckNow,
        Choice::PowerOn,
        Choice::Settings,
        Choice::Update,
        Choice::ToggleLogin,
        Choice::Uninstall,
        Choice::Quit,
    ] {
        assert_eq!(Choice::named(choice.name()), Some(choice));
    }
    assert_eq!(Choice::named("nothing"), None);
}

#[test]
fn a_window_that_opens_hidden_tells_its_window_to_hide_after_eframes_first_show() {
    let ctx = Context::default();
    let mut presence = Presence::default();
    presence.start_hidden();
    assert!(presence.is_hidden());
    let hides = |presence: &mut Presence, time: f64| {
        let input = egui::RawInput {
            time: Some(time),
            ..egui::RawInput::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            presence.frame(ui.ctx());
        });
        out.textures_delta.clear();
        out.viewport_output[&ViewportId::ROOT]
            .commands
            .contains(&ViewportCommand::Visible(false))
    };
    let told: Vec<bool> = (0..5).map(|n| hides(&mut presence, f64::from(n))).collect();
    assert_eq!(told, [true, true, true, false, false]);
    let mut again = Presence::default();
    again.start_hidden();
    again.show(&ctx);
    assert!(!hides(&mut again, 9.0));
}

struct Running {
    harness: Harness<'static, App>,
    told: Arc<Asked>,
    bars: Bars,
    login: Arc<Mutex<LoginState>>,
    login_asked: Asks,
    swap: Sender<()>,
    heard: std::sync::mpsc::SyncSender<Heard>,
    commands: Vec<ViewportCommand>,
    opened: Vec<String>,
}

fn running(name: &str, world: &str, login: FakeLogin) -> Running {
    let (prw, _) = Panelled::new(&[world]);
    running_on(name, Box::new(prw), login)
}

fn running_on(name: &str, prw: Box<dyn Prw>, login: FakeLogin) -> Running {
    let dir = folder(name);
    let layout = dir.join("layout.json");
    let told = Arc::new(Asked::default());
    let bars = Bars::default();
    let (swap, swapped) = channel();
    let state = Arc::clone(&login.state);
    let asked = Arc::clone(&login.asked);
    let shell = Shell::new(
        Box::new(FakeAround(Arc::clone(&told))),
        Login::new(
            Box::new(login),
            Box::new(crate::common::FileAsked(dir.join("login-asked"))),
        ),
        swapped,
    );
    let heard = shell.heard_to();
    let tray = bars.tray();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, prw).with_tray(tray).with_shell(shell));
    harness.run_steps(3);
    Running {
        harness,
        told,
        bars,
        login: state,
        login_asked: asked,
        swap,
        heard,
        commands: Vec::new(),
        opened: Vec::new(),
    }
}

fn collected(
    harness: &mut Harness<'static, App>,
    steps: usize,
) -> (Vec<ViewportCommand>, Vec<String>) {
    let (mut commands, mut opened) = (Vec::new(), Vec::new());
    for _ in 0..steps {
        harness.step();
        commands.extend(
            harness.output().viewport_output[&ViewportId::ROOT]
                .commands
                .clone(),
        );
        opened.extend(
            harness
                .output()
                .platform_output
                .commands
                .iter()
                .map(|command| format!("{command:?}")),
        );
    }
    (commands, opened)
}

impl Running {
    fn choose(&mut self, choice: Choice) {
        let sender = self.bars.choices.lock().unwrap().clone();
        sender.expect("the icon was made").send(choice).unwrap();
        self.step();
    }

    fn choose_in_menu_bar(&mut self, action: MenuAction) {
        self.bars.choose_in_menu_bar(action);
        self.step();
    }

    fn step(&mut self) {
        let (commands, opened) = collected(&mut self.harness, 3);
        self.commands.extend(commands);
        self.opened.extend(opened);
    }
}

#[test]
fn the_icons_menu_is_set_from_what_prw_says() {
    let running = running("menu-set", WORLD, FakeLogin::new().0);
    let menus = running.bars.menus.lock().unwrap();
    let last = titles(menus.last().expect("the menu was set"));
    assert!(last.contains(&"Check Now".to_string()), "{last:?}");
    assert!(last.contains(&"Open at Login [ ]".to_string()), "{last:?}");
}

#[test]
fn quit_hides_the_window_and_the_icon_at_once_and_ends_the_app_when_everything_is_stopped() {
    let mut run = running("quit", WORLD, FakeLogin::new().0);
    run.choose(Choice::Quit);
    assert_eq!(run.told.calls(), ["stop tray menu"]);
    assert!(run.harness.state().is_hidden(), "the window goes at once");
    assert_eq!(*run.bars.removed.lock().unwrap(), 1, "so does the icon");
    assert!(
        !run.commands.contains(&ViewportCommand::Close),
        "the app does not end before the stop is done"
    );
    run.told.finish_stop();
    run.step();
    assert!(run.commands.contains(&ViewportCommand::Close));
}

#[test]
fn quit_while_a_review_runs_asks_first_and_cancel_stops_nothing() {
    let mut run = running("quit-asks", WORLD, FakeLogin::new().0);
    run.harness
        .state_mut()
        .state
        .panel
        .answer
        .as_mut()
        .unwrap()
        .running = vec!["api #209".into()];
    run.choose(Choice::Quit);
    run.harness.get_by_label("Quit PR Watch?");
    assert_eq!(run.told.calls(), Vec::<String>::new());
    run.harness.get_by_label("Cancel").click();
    run.step();
    assert_eq!(run.told.calls(), Vec::<String>::new());
    run.choose(Choice::Quit);
    run.harness.get_by_label("Quit").click();
    run.step();
    assert_eq!(run.told.calls(), ["stop tray menu"]);
}

#[test]
fn an_update_that_swapped_the_app_makes_it_say_it_leaves_and_end_with_no_stop() {
    let mut run = running("swap-app", WORLD, FakeLogin::new().0);
    run.swap.send(()).unwrap();
    run.step();
    assert_eq!(run.told.calls(), ["leaving shown=true update swap"]);
    assert!(
        !run.commands.contains(&ViewportCommand::Close),
        "the app does not end, nor block a frame, before the leaving is done"
    );
    run.told.finish_stop();
    run.step();
    assert!(run.commands.contains(&ViewportCommand::Close));
}

#[test]
fn an_update_that_swapped_a_hidden_app_says_its_window_was_hidden() {
    let mut run = running("swap-hidden", WORLD, FakeLogin::new().0);
    run.harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    run.step();
    run.swap.send(()).unwrap();
    run.step();
    assert!(run
        .told
        .calls()
        .contains(&"leaving shown=false update swap".to_string()));
}

#[test]
fn a_hidden_window_leaves_and_exits_from_logic_passes_alone_when_swapped() {
    let mut run = running("swap-hidden-logic", WORLD, FakeLogin::new().0);
    run.harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    run.step();
    let ctx = run.harness.ctx.clone();
    run.swap.send(()).unwrap();
    let _ = ctx.run_logic(&egui::RawInput::default(), |ctx| {
        run.harness.state_mut().run_logic(ctx);
    });
    run.told.finish_stop();
    let out = ctx.run_logic(&egui::RawInput::default(), |ctx| {
        run.harness.state_mut().run_logic(ctx);
    });
    assert_eq!(run.told.calls(), ["leaving shown=false update swap"]);
    assert!(out
        .viewport_commands
        .get(&ViewportId::ROOT)
        .is_some_and(|commands| commands.contains(&ViewportCommand::Close)));
}

#[test]
fn a_restart_knock_leaves_with_the_window_shown_and_ends_the_app_when_done() {
    let mut run = running("restart-shown", WORLD, FakeLogin::new().0);
    run.harness.state().knocks().send(Knock::Restart).unwrap();
    run.step();
    assert_eq!(run.told.calls(), ["leaving shown=true stuck check"]);
    assert!(!run.commands.contains(&ViewportCommand::Close));
    run.told.finish_stop();
    run.step();
    assert!(run.commands.contains(&ViewportCommand::Close));
}

#[test]
fn a_restart_knock_on_a_hidden_window_leaves_with_it_hidden() {
    let mut run = running("restart-hidden", WORLD, FakeLogin::new().0);
    run.harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    run.step();
    run.harness.state().knocks().send(Knock::Restart).unwrap();
    run.step();
    assert_eq!(run.told.calls(), ["leaving shown=false stuck check"]);
}

#[test]
fn a_restart_knock_during_a_quit_changes_nothing() {
    let mut run = running("restart-quitting", WORLD, FakeLogin::new().0);
    run.choose(Choice::Quit);
    run.harness.state().knocks().send(Knock::Restart).unwrap();
    run.step();
    assert_eq!(run.told.calls(), ["stop tray menu"]);
}

#[test]
fn a_shown_window_posts_leaving_once_in_logic_with_no_second_post_from_ui() {
    let mut run = running("swap-shown-logic", WORLD, FakeLogin::new().0);
    let ctx = run.harness.ctx.clone();
    run.swap.send(()).unwrap();
    let _ = ctx.run_logic(&egui::RawInput::default(), |ctx| {
        run.harness.state_mut().run_logic(ctx);
    });
    run.told.finish_stop();
    let out = ctx.run_logic(&egui::RawInput::default(), |ctx| {
        run.harness.state_mut().run_logic(ctx);
    });
    assert_eq!(run.told.calls(), ["leaving shown=true update swap"]);
    assert!(out
        .viewport_commands
        .get(&ViewportId::ROOT)
        .is_some_and(|commands| commands.contains(&ViewportCommand::Close)));
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        run.harness.state_mut().show(ui);
    });
    assert_eq!(run.told.calls(), ["leaving shown=true update swap"]);
}

#[cfg(feature = "plus")]
#[test]
fn a_click_on_a_notification_of_a_pr_shows_the_window_at_its_card() {
    let mut run = running("click-card", WORLD, FakeLogin::new().0);
    run.heard.send(Heard::Card("api#209".into())).unwrap();
    run.step();
    assert_eq!(
        run.harness.state().state.selected.as_deref(),
        Some("api#209")
    );
    assert!(run.commands.contains(&ViewportCommand::Focus));
}

#[cfg(feature = "plus")]
#[test]
fn a_click_on_a_notification_of_a_pr_leaves_pr_reviews_for_my_prs() {
    let mut run = running("click-card-from-reviews", WORLD, FakeLogin::new().0);
    run.harness.state_mut().focus_pane(Pane::Reviews);
    run.step();
    run.heard.send(Heard::Card("api#209".into())).unwrap();
    run.step();
    let app = run.harness.state();
    assert!(app.on_screen(Pane::List), "Detail draws my PR on My PRs");
    assert!(app.on_screen(Pane::Detail));
}

fn running_with_both_lists(name: &str) -> Running {
    let mine = serde_json::from_str::<MyPrs>(MY_PRS_WORLD).unwrap();
    let prw = served(mine, TICKETS_WORLD, REVIEWS_GO_WORLD);
    running_on(name, Box::new(prw), FakeLogin::new().0)
}

const GONE: &str = "api #999 is no longer open.";

fn with_a_click_on_a_gone_pr(name: &str) -> Running {
    let mut run = running_with_both_lists(name);
    run.heard.send(Heard::Card("api#999".into())).unwrap();
    run.step();
    run.harness.get_by_label(GONE);
    run
}

#[test]
fn a_click_on_a_notification_of_a_teammates_pr_opens_it_in_pr_reviews() {
    let mut run = running_with_both_lists("click-teammate");
    run.heard.send(Heard::Card("api#212".into())).unwrap();
    run.step();
    let app = run.harness.state();
    assert!(app.on_screen(Pane::Reviews));
    assert!(app.on_screen(Pane::Detail));
    assert_eq!(app.state.reviews.picked(), Some("api#212"));
    assert_eq!(app.state.selected, None);
    assert!(run.commands.contains(&ViewportCommand::Focus));
}

#[test]
fn a_clicked_teammates_pr_opens_once_the_list_read_after_the_click_has_come() {
    let (prw, seen) = Watching::new();
    let prw = prw.review_answers(vec![Ok(Reviews::default())]);
    seen.lock().unwrap().holding_reviews = true;
    let mut run = running_on("click-before-list", Box::new(prw), FakeLogin::new().0);
    run.heard.send(Heard::Card("api#212".into())).unwrap();
    run.step();
    assert!(run.commands.contains(&ViewportCommand::Focus));
    assert_eq!(run.harness.state().state.reviews.picked(), None);
    assert!(run
        .harness
        .query_by_label("api #212 is no longer open.")
        .is_none());
    for held in std::mem::take(&mut seen.lock().unwrap().held_reviews) {
        let _ = held.send(Ok(go_world()));
    }
    run.step();
    for held in std::mem::take(&mut seen.lock().unwrap().held_reviews) {
        let _ = held.send(Ok(go_world()));
    }
    run.step();
    let app = run.harness.state();
    assert!(app.on_screen(Pane::Reviews));
    assert_eq!(app.state.reviews.picked(), Some("api#212"));
}

const PICKED_REVIEW: &str = "Open Detail for api#216";

#[test]
fn a_press_on_the_row_already_picked_in_pr_reviews_ends_the_click() {
    let (prw, seen) = Watching::new();
    let prw = prw.review_answers(vec![Ok(go_world())]);
    let mut run = running_on("click-then-review", Box::new(prw), FakeLogin::new().0);
    run.harness.state_mut().focus_pane(Pane::Reviews);
    run.step();
    run.step();
    run.harness.get_by_label(PICKED_REVIEW).click();
    run.step();
    seen.lock().unwrap().holding_reviews = true;
    run.heard.send(Heard::Card("api#212".into())).unwrap();
    run.step();
    run.harness.get_by_label(PICKED_REVIEW).click();
    run.step();
    seen.lock().unwrap().holding_reviews = false;
    for held in std::mem::take(&mut seen.lock().unwrap().held_reviews) {
        let _ = held.send(Ok(go_world()));
    }
    run.step();
    let reviews = &run.harness.state().state.reviews;
    assert!(!reviews.is_reading(), "the list has come");
    assert_eq!(reviews.picked(), Some("api#216"));
}

#[cfg(feature = "plus")]
#[test]
fn a_press_on_the_row_already_picked_in_my_prs_ends_the_click() {
    let mine = serde_json::from_str::<MyPrs>(MY_PRS_WORLD).unwrap();
    let (prw, held) = served(mine.clone(), TICKETS_WORLD, REVIEWS_GO_WORLD).holding_my_prs();
    let mut run = running_on("click-then-mine", Box::new(prw), FakeLogin::new().0);
    let answer = || {
        for held in std::mem::take(&mut *held.lock().unwrap()) {
            let _ = held.send(Ok(mine.clone()));
        }
    };
    answer();
    run.step();
    run.harness.get_by_label("Open Detail for api#221").click();
    run.step();
    run.heard.send(Heard::Card("api#212".into())).unwrap();
    run.step();
    run.harness.get_by_label("Open Detail for api#221").click();
    run.step();
    answer();
    run.step();
    let app = run.harness.state();
    assert!(held.lock().unwrap().is_empty(), "the list has come");
    assert_eq!(app.state.selected.as_deref(), Some("api#221"));
    assert_eq!(app.state.reviews.picked(), None);
}

#[test]
fn a_click_on_a_pr_in_neither_list_says_it_is_no_longer_open_with_its_link() {
    let mut run = with_a_click_on_a_gone_pr("click-gone");
    assert!(run.harness.state().on_screen(Pane::Detail));
    run.harness.get_by_label("api #999 \u{2197}").click();
    run.step();
    assert!(
        run.opened
            .iter()
            .any(|link| link.contains("https://github.com/acme/api/pull/999")),
        "the link was not opened: {:?}",
        run.opened
    );
}

#[cfg(feature = "plus")]
#[test]
fn choosing_a_pr_takes_the_no_longer_open_line_away() {
    let mut run = with_a_click_on_a_gone_pr("click-gone-pick");
    run.harness.get_by_label("Open Detail for api#221").click();
    run.step();
    assert_eq!(
        run.harness.state().state.selected.as_deref(),
        Some("api#221")
    );
    assert!(run.harness.query_by_label(GONE).is_none());
}

#[cfg(feature = "plus")]
#[test]
fn choosing_a_tab_takes_the_no_longer_open_line_away_for_good() {
    let mut run = with_a_click_on_a_gone_pr("click-gone-tab");
    run.harness.state_mut().focus_pane(Pane::Reviews);
    run.step();
    run.harness.state_mut().focus_pane(Pane::List);
    run.harness.state_mut().focus_pane(Pane::Detail);
    run.step();
    run.harness.get_by_label("Pick a pull request in My PRs");
    assert!(run.harness.query_by_label(GONE).is_none());
}

#[test]
fn a_clicked_pr_is_not_called_closed_when_pr_reviews_could_not_be_read() {
    let (prw, _) = Watching::new();
    let prw = prw.review_answers(vec![Err("no answer".into()); 4]);
    let mut run = running_on("click-unread", Box::new(prw), FakeLogin::new().0);
    run.heard.send(Heard::Card("api#999".into())).unwrap();
    run.step();
    let app = run.harness.state();
    assert!(app.on_screen(Pane::Reviews), "the pane that says why");
    assert_eq!(app.state.reviews.picked(), Some("api#999"));
    assert!(run.harness.query_by_label(GONE).is_none());
}

#[cfg(not(feature = "plus"))]
#[test]
fn without_my_prs_a_click_says_why_the_pr_could_not_be_looked_up() {
    let mine = serde_json::from_str::<MyPrs>(MY_PRS_WORLD).unwrap();
    let (prw, held) = served(mine, TICKETS_WORLD, REVIEWS_GO_WORLD).holding_my_prs();
    let mut run = running_on("click-unread-base", Box::new(prw), FakeLogin::new().0);
    run.heard.send(Heard::Card("api#999".into())).unwrap();
    for _ in 0..2 {
        run.step();
        for held in std::mem::take(&mut *held.lock().unwrap()) {
            let _ = held.send(Err("the database is locked".into()));
        }
    }
    run.step();
    assert!(run.harness.state().on_screen(Pane::Reviews));
    run.harness
        .get_by_label("api #999 could not be looked up: the database is locked");
    assert!(run.harness.query_by_label(GONE).is_none());
}

#[test]
fn a_click_on_a_notification_with_a_link_opens_it_in_the_browser() {
    let mut run = running("click-link", WORLD, FakeLogin::new().0);
    run.heard
        .send(Heard::Link("https://example.com/p".into()))
        .unwrap();
    run.step();
    assert!(
        run.opened
            .iter()
            .any(|link| link.contains("https://example.com/p")),
        "the link was not opened: {:?}",
        run.opened
    );
}

#[test]
fn open_at_login_in_the_menu_turns_it_on_and_off() {
    let mut run = running("login-menu", WORLD, FakeLogin::new().0);
    run.choose(Choice::ToggleLogin);
    assert_eq!(*run.login.lock().unwrap(), LoginState::On);
    run.choose(Choice::ToggleLogin);
    assert_eq!(*run.login.lock().unwrap(), LoginState::Off);
    assert_eq!(*run.login_asked.lock().unwrap(), ["register", "unregister"]);
}

#[test]
fn a_login_item_that_cannot_be_turned_on_goes_to_errors_and_a_question_says_so() {
    let (mut fake, _, asked) = FakeLogin::new();
    fake.refuses = Some("not in a bundle");
    let mut run = running("login-fails", WORLD, fake);
    run.choose(Choice::ToggleLogin);
    run.harness
        .get_by_label("Open at Login could not be turned on");
    assert!(
        run.told
            .calls()
            .iter()
            .any(|call| call.starts_with("report Open at Login could not be turned on.")),
        "{:?}",
        run.told.calls()
    );
    run.harness.get_by_label("Open Login Items").click();
    run.step();
    assert_eq!(*asked.lock().unwrap(), ["register", "open settings"]);
    assert!(run.harness.query_by_label("Open Login Items").is_none());
}

struct Uninstalling {
    harness: Harness<'static, App>,
    asked: Arc<Asked>,
    login: Arc<Mutex<LoginState>>,
    seen: Arc<Mutex<common::watching::Seen>>,
}

impl Uninstalling {
    fn confirm(&mut self) {
        self.harness.get_by_label("Uninstall").click();
        self.harness.run_steps(6);
    }
}

fn uninstall_pressed(name: &str, said: Said) -> Uninstalling {
    let mut asking = uninstall_asked(name, said, AppFate::Goes);
    asking.confirm();
    asking
}

fn uninstall_asked(name: &str, said: Said, app_after_uninstall: AppFate) -> Uninstalling {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers("/api/setup/uninstall", vec![said]);
    let dir = folder(name);
    let layout = dir.join("layout.json");
    let asked = Arc::new(Asked {
        app_after_uninstall,
        ..Asked::default()
    });
    let (login, state, _) = FakeLogin::new();
    *state.lock().unwrap() = LoginState::On;
    let (_swap, swapped) = channel();
    let shell = Shell::new(
        Box::new(FakeAround(Arc::clone(&asked))),
        Login::new(
            Box::new(login),
            Box::new(crate::common::FileAsked(dir.join("login-asked"))),
        ),
        swapped,
    );
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)).with_shell(shell));
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(8);
    harness.get_by_label("Uninstall PR Watch").scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label("Uninstall PR Watch").click();
    harness.run_steps(4);
    Uninstalling {
        harness,
        asked,
        login: state,
        seen,
    }
}

#[test]
fn an_uninstall_that_ran_leaves_the_window_to_say_what_it_removed_and_the_next_way_out_ends_the_app(
) {
    let Uninstalling {
        mut harness,
        asked,
        login,
        seen,
    } = uninstall_pressed(
        "uninstalled",
        Said {
            ok: true,
            body: json!({"ok": true, "lines": ["The watcher is removed"], "left": [], "nothingLeft": true}),
        },
    );
    assert_eq!(
        seen.lock().unwrap().tool_posts,
        [(
            "/api/setup/uninstall".to_string(),
            json!({"keep": true, "inApp": true})
        )]
    );
    assert_eq!(*login.lock().unwrap(), LoginState::Off);
    assert_eq!(asked.calls(), ["uninstalled"]);
    harness.get_by_label("The watcher is removed");
    let (commands, _) = collected(&mut harness, 1);
    assert!(!commands.contains(&ViewportCommand::Close));
    harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    let (commands, _) = collected(&mut harness, 1);
    assert!(
        !commands.contains(&ViewportCommand::CancelClose),
        "{commands:?}"
    );
    eframe::App::on_exit(harness.state_mut());
    assert_eq!(asked.calls(), ["uninstalled", "trash"]);
}

#[test]
fn an_uninstall_of_a_second_copy_leaves_the_login_item_and_the_app_to_the_first() {
    let mut second = uninstall_asked(
        "uninstall-second-copy",
        Said {
            ok: true,
            body: json!({"lines": ["Its skill links are removed"], "left": [], "app": "stays"}),
        },
        AppFate::Stays,
    );
    let stays_line = if cfg!(target_os = "macos") {
        "The app, its login item, the session hook, the permission rule and the saved GitHub and Jira logins stay: the PR Watch in ~/.pr-watch uses them too."
    } else {
        "The app, the session hook, the permission rule and the saved GitHub and Jira logins stay: the PR Watch in ~/.pr-watch uses them too."
    };
    for line in [
        "Uninstall this copy of PR Watch?",
        "Nothing of this copy keeps running. Its settings are gone for good if Keep my settings is unticked.",
        "The watcher, the review sessions and the dashboard of this copy stop.",
        "The skill links of this copy are removed.",
        stays_line,
        "Nothing else changes on GitHub: a review that runs is stopped, and its lock comes off its PR.",
        "Your ticket notes and review records stay.",
    ] {
        second.harness.get_by_label(line);
    }

    second.confirm();

    second
        .harness
        .get_by_label("This copy of PR Watch is uninstalled");
    second.harness.get_by_label("Its skill links are removed");
    second
        .harness
        .get_by_label("Nothing of this copy is left running.");
    assert_eq!(*second.login.lock().unwrap(), LoginState::On);
    second
        .harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    let (commands, _) = collected(&mut second.harness, 1);
    assert!(
        !commands.contains(&ViewportCommand::CancelClose),
        "{commands:?}"
    );
    eframe::App::on_exit(second.harness.state_mut());
    assert_eq!(second.asked.calls(), ["uninstalled"]);
}

#[test]
fn a_refused_uninstall_says_why_and_the_app_stays_out_of_the_trash() {
    let why =
        "/tmp/Documents holds files that are not PR Watch's (letter.txt): nothing was removed.";
    let Uninstalling {
        mut harness,
        asked,
        login,
        ..
    } = uninstall_pressed(
        "uninstall-refused",
        Said {
            ok: false,
            body: json!({"ok": false, "lines": [why]}),
        },
    );
    harness.get_by_label("Uninstall did not finish");
    harness.get_by_label(why);
    assert_eq!(*login.lock().unwrap(), LoginState::On);

    let stopper = asked.answer_the_stop();
    eframe::App::on_exit(harness.state_mut());

    stopper.join().unwrap();
    assert_eq!(asked.calls(), ["stop window close"]);
}

#[test]
fn the_other_rows_of_the_menu_do_what_the_panel_does() {
    let mut run = running("menu-rows", WORLD, FakeLogin::new().0);
    run.choose(Choice::Settings);
    assert!(run.commands.contains(&ViewportCommand::Focus));
    assert!(run.harness.state().on_screen(Pane::Settings));
}

#[test]
fn power_on_in_the_menu_presses_the_same_word_as_the_panel() {
    let (prw, asked) = Panelled::new(&[OFF]);
    let dir = folder("menu-power");
    let layout = dir.join("layout.json");
    let told = Arc::new(Asked::default());
    let bars = Bars::default();
    let (_swap, swapped) = channel();
    let shell = Shell::new(
        Box::new(FakeAround(told)),
        Login::new(
            Box::new(FakeLogin::new().0),
            Box::new(crate::common::FileAsked(dir.join("login-asked"))),
        ),
        swapped,
    );
    let tray = bars.tray();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| {
                App::new(layout, Box::new(prw))
                    .with_tray(tray)
                    .with_shell(shell)
            });
    harness.run_steps(3);
    let sender = bars.choices.lock().unwrap().clone().unwrap();
    sender.send(Choice::PowerOn).unwrap();
    harness.run_steps(3);
    assert_eq!(
        asked.lock().unwrap().presses,
        [prw_window::panel::PanelPress::PowerOn]
    );
}

#[test]
fn a_shell_tells_what_it_heard_and_when_to_exit() {
    let told = Arc::new(Asked::default());
    let (_, swapped) = channel();
    let mut shell = Shell::new(
        Box::new(FakeAround(Arc::clone(&told))),
        Login::new(
            Box::new(FakeLogin::new().0),
            Box::new(crate::common::FileAsked(folder("shell-poll").join("m"))),
        ),
        swapped,
    );
    shell.heard_to().send(Heard::Show).unwrap();
    assert_eq!(shell.poll(0.0), [Told::Heard(Heard::Show)]);
    shell.quit(1.0, "tray menu");
    assert_eq!(shell.poll(2.0), []);
    told.finish_stop();
    assert_eq!(shell.poll(3.0), [Told::Exit]);
    assert!(shell.poll(4.0).is_empty(), "the exit is told once");
}

#[test]
fn app_dialog_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(&folder).unwrap();

    let (prw, _) = Panelled::new(&[WORLD]);
    let layout = self::folder("picture-refusal").join("layout.json");
    let program = std::env::current_exe().unwrap();
    let refusal = Refusal::of(
        Path::new("/Volumes/PR Watch/PR Watch.app"),
        &program,
        &program,
    )
    .unwrap();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(900.0, 520.0))
            .with_render_cursor(false)
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)).with_refusal(refusal));
    harness.run_steps(6);
    harness
        .render()
        .expect("draw the refusal")
        .save(folder.join("app-refusal.png"))
        .unwrap();

    let (mut fake, _, _) = FakeLogin::new();
    fake.refuses = Some("the app is not in a bundle");
    let mut run = running("picture-login", WORLD, fake);
    run.choose(Choice::ToggleLogin);
    run.harness
        .render()
        .expect("draw the question")
        .save(folder.join("app-login-failed.png"))
        .unwrap();
}

#[test]
fn a_choice_in_the_mac_menu_bar_is_done_and_opens_the_window_it_names() {
    let mut run = running("menu-bar-choice", WORLD, FakeLogin::new().0);
    assert!(!run.harness.state().on_screen(Pane::Settings));
    run.choose_in_menu_bar(MenuAction::Settings);
    assert!(run.harness.state().on_screen(Pane::Settings));
    assert!(
        !run.commands.contains(&ViewportCommand::Visible(true)),
        "a shown main window is left as it is"
    );
}

#[test]
fn a_choice_in_the_mac_menu_bar_shows_the_hidden_window_first() {
    let mut run = running("menu-bar-hidden", WORLD, FakeLogin::new().0);
    for (action, pane) in [
        (MenuAction::Settings, Pane::Settings),
        (MenuAction::Welcome, Pane::Welcome),
        (MenuAction::Show(Pane::Usage), Pane::Usage),
    ] {
        run.harness
            .input_mut()
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        run.step();
        assert!(run.harness.state().is_hidden());
        run.commands.clear();

        run.choose_in_menu_bar(action);
        assert!(run.commands.contains(&ViewportCommand::Visible(true)));
        assert!(!run.harness.state().is_hidden());
        assert!(run.harness.state().on_screen(pane));
    }
}

#[test]
fn a_choice_in_the_mac_menu_bar_restores_a_minimized_window_before_it_asks_for_the_focus() {
    let mut run = running("menu-bar-minimized", WORLD, FakeLogin::new().0);
    run.harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .minimized = Some(true);
    run.step();
    run.commands.clear();

    run.choose_in_menu_bar(MenuAction::Settings);
    let at = |wanted: ViewportCommand| run.commands.iter().position(|command| *command == wanted);
    let restore = at(ViewportCommand::Minimized(false)).expect("the window is restored");
    let focus = at(ViewportCommand::Focus).expect("the window is focused");
    assert!(restore < focus, "{:?}", run.commands);
    assert!(!run.commands.contains(&ViewportCommand::Visible(true)));
    assert!(run.harness.state().on_screen(Pane::Settings));
}

#[test]
fn shell_leave_alone_skips_stop_on_exit() {
    let told = Arc::new(Asked::default());
    let (_, swapped) = channel();
    let mut shell = Shell::new(
        Box::new(FakeAround(Arc::clone(&told))),
        Login::new(
            Box::new(FakeLogin::new().0),
            Box::new(crate::common::FileAsked(
                folder("shell-leave-alone").join("m"),
            )),
        ),
        swapped,
    );
    shell.leave_alone();
    shell.on_exit();
    assert!(told.calls().is_empty(), "{:?}", told.calls());
}

#[test]
fn install_plus_completion_releases_lock_via_shell_switch_to() {
    let base_panel = serde_json::from_str::<PanelAnswer>(WORLD).unwrap();
    let plus_path = PathBuf::from("/Applications/PR Watch Plus.app");
    let (mut fixed, held) =
        common::fixed::Fixed::new(prw_window::myprs::MyPrs::default(), "{}", "{}")
            .holding_install_plus();
    fixed.panel = Some(PanelAnswer {
        plus_migration: Some(true),
        ..base_panel
    });
    let dir = folder("install-plus-switch");
    let layout = dir.join("layout.json");
    let told = Arc::new(Asked::default());
    let bars = Bars::default();
    let (_swap, swapped) = channel();
    let shell = Shell::new(
        Box::new(FakeAround(Arc::clone(&told))),
        Login::new(
            Box::new(FakeLogin::new().0),
            Box::new(crate::common::FileAsked(dir.join("login-asked"))),
        ),
        swapped,
    );
    let tray = bars.tray();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| {
                App::new(layout, Box::new(fixed))
                    .with_tray(tray)
                    .with_shell(shell)
            });
    harness.run_steps(4);
    harness.get_by_label("Install PR Watch Plus").click();
    harness.run_steps(4);

    let sender = held.lock().unwrap().pop().expect("held sender");
    let _ = sender.send(Ok(Some(plus_path.clone())));
    let (commands, _) = collected(&mut harness, 4);

    assert_eq!(
        told.calls(),
        [format!(
            "leaving_to {} shown=true switch to PR Watch Plus",
            plus_path.display()
        )]
    );
    assert!(
        !commands.contains(&ViewportCommand::Close),
        "must wait for AppAround to stop runtime and release AppLock before closing"
    );

    told.finish_stop();
    let (commands, _) = collected(&mut harness, 4);
    assert!(commands.contains(&ViewportCommand::Close));
}

#[test]
fn the_knock_of_a_typed_uninstall_turns_the_login_item_off_then_stops_and_quit_alone_leaves_it_on()
{
    let (fake, state, _) = FakeLogin::new();
    *state.lock().unwrap() = LoginState::On;
    let mut run = running("knock-quit-keeps-login", WORLD, fake);
    run.harness.state().knocks().send(Knock::Quit).unwrap();
    run.harness.run_steps(2);
    assert_eq!(*state.lock().unwrap(), LoginState::On);
    assert!(run.told.calls().iter().any(|c| c.starts_with("stop ")));

    let (fake, state, _) = FakeLogin::new();
    *state.lock().unwrap() = LoginState::On;
    let mut run = running("knock-uninstall-forgets-login", WORLD, fake);
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    run.harness
        .state()
        .knocks()
        .send(Knock::Uninstall(Some(prw_types::leave::LoginReply::new(
            tx,
        ))))
        .unwrap();
    run.harness.run_steps(2);
    assert_eq!(*state.lock().unwrap(), LoginState::Off);
    assert_eq!(rx.try_recv(), Ok(Some(Ok(()))));
    assert!(run.told.calls().iter().any(|c| c == "stop prw uninstall"));
    run.told.finish_stop();
    let (commands, _) = collected(&mut run.harness, 4);
    assert!(commands.contains(&ViewportCommand::Close));
}

#[test]
fn a_refused_login_item_unregister_still_quits_the_app_and_returns_the_error() {
    let (mut fake, state, _) = FakeLogin::new();
    *state.lock().unwrap() = LoginState::On;
    fake.refuses = Some("macOS said no");
    let mut run = running("knock-uninstall-refused-login", WORLD, fake);
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    run.harness
        .state()
        .knocks()
        .send(Knock::Uninstall(Some(prw_types::leave::LoginReply::new(
            tx,
        ))))
        .unwrap();
    run.harness.run_steps(2);
    assert_eq!(rx.try_recv(), Ok(Some(Err("macOS said no".to_string()))));
    assert!(run.told.calls().iter().any(|c| c == "stop prw uninstall"));
    run.told.finish_stop();
    let (commands, _) = collected(&mut run.harness, 4);
    assert!(commands.contains(&ViewportCommand::Close));
}
