// Settings in the new window: opening from the top bar's gear, reading once, setting a field on Enter, keeping a
// refused value with its rule, Check GitHub access, a running device sign-in and its 1 s poll, and the two sections
// (GitHub and Credentials). Drawn headless by egui_kittest; nothing opens a window.
use eframe::egui::{self, Key};
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::accounts::{Access, Accounts, Credentials, GithubAccount, Login, SignIn};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
use prw_window::settings::SIGN_IN_EVERY;
use prw_window::window::Window;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

const WORLD: &str = include_str!("worlds/settings.json");

fn world() -> Accounts {
    Accounts::parse(WORLD).expect("valid settings world fixture")
}

fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("settings");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

type Sets = Arc<Mutex<Vec<(String, String)>>>;

struct Fake {
    accounts_reads: Arc<AtomicUsize>,
    accounts_pending: Mutex<VecDeque<Receiver<Result<Accounts, String>>>>,
    accounts_queue: Mutex<VecDeque<Result<Accounts, String>>>,
    accounts_fallback: Mutex<Accounts>,
    sets: Sets,
    set_pending: Mutex<VecDeque<Receiver<Result<String, String>>>>,
    set_reply: Mutex<Result<String, String>>,
    sign_ins: Arc<AtomicUsize>,
    access_checks: Arc<AtomicUsize>,
    access_reply: Mutex<Result<Access, String>>,
}

impl Fake {
    fn new(initial: Accounts) -> Self {
        Fake {
            accounts_reads: Arc::new(AtomicUsize::new(0)),
            accounts_pending: Mutex::new(VecDeque::new()),
            accounts_queue: Mutex::new(VecDeque::new()),
            accounts_fallback: Mutex::new(initial),
            sets: Arc::new(Mutex::new(Vec::new())),
            set_pending: Mutex::new(VecDeque::new()),
            set_reply: Mutex::new(Ok("Saved.".into())),
            sign_ins: Arc::new(AtomicUsize::new(0)),
            access_checks: Arc::new(AtomicUsize::new(0)),
            access_reply: Mutex::new(Ok(Access {
                ok: true,
                message: "GitHub access is fine. gh is logged in as me, and 2 repos read.".into(),
                fields: Default::default(),
                lines: Vec::new(),
            })),
        }
    }
}

impl Prw for Fake {
    fn check_now(&self) -> Receiver<String> {
        mpsc::channel().1
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(MyPrs::default()));
        receive
    }

    fn card_action(&self, _action: CardAction) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        mpsc::channel().1
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        self.accounts_reads.fetch_add(1, Ordering::SeqCst);
        if let Some(rx) = self.accounts_pending.lock().unwrap().pop_front() {
            return rx;
        }
        let reply = self
            .accounts_queue
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Ok(self.accounts_fallback.lock().unwrap().clone()));
        let (send, receive) = mpsc::channel();
        let _ = send.send(reply);
        receive
    }

    fn set_setting(&self, key: String, value: String) -> Receiver<Result<String, String>> {
        self.sets.lock().unwrap().push((key.clone(), value.clone()));
        if let Some(rx) = self.set_pending.lock().unwrap().pop_front() {
            return rx;
        }
        let reply = self.set_reply.lock().unwrap().clone();
        if reply.is_ok() {
            let mut acc = self.accounts_fallback.lock().unwrap();
            match key.as_str() {
                "github_host" => acc.github.host = value,
                "me" => acc.github.me = value,
                _ => {}
            }
        }
        let (send, receive) = mpsc::channel();
        let _ = send.send(reply);
        receive
    }

    fn sign_in(&self) -> Receiver<Result<String, String>> {
        self.sign_ins.fetch_add(1, Ordering::SeqCst);
        self.accounts_fallback.lock().unwrap().github.sign_in = Some(SignIn {
            code: "8F2A-91C3".into(),
            link: "https://github.com/login/device".into(),
            done: false,
            ok: false,
            said: Vec::new(),
        });
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(String::new()));
        receive
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        self.access_checks.fetch_add(1, Ordering::SeqCst);
        let (send, receive) = mpsc::channel();
        let _ = send.send(self.access_reply.lock().unwrap().clone());
        receive
    }
}

fn harness(name: &str, prw: Fake) -> Harness<'static, App> {
    let layout = fresh(name);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
        .with_accessibility_check(true)
        .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}

#[test]
fn the_world_parses() {
    let parsed = world();
    assert_eq!(parsed.github.host, "");
    assert_eq!(parsed.github.host_default, "github.com");
    assert_eq!(parsed.github.me, "me");
    assert_eq!(parsed.github.signed_in, "me");
    assert!(parsed.github.answered);
    assert!(parsed.credentials.claude.signed_in);
}

#[test]
fn the_gear_opens_settings_and_reads_once() {
    let prw = Fake::new(world());
    let reads = prw.accounts_reads.clone();
    let mut h = harness("gear.json", prw);
    assert!(
        h.state().tree.tiles.find_pane(&Pane::Settings).is_none(),
        "Settings is closed at start"
    );
    assert_eq!(
        reads.load(Ordering::SeqCst),
        0,
        "nothing reads before Settings opens"
    );

    h.get_by_label("Settings").click();
    h.run_steps(4);

    assert!(
        h.state().tree.tiles.find_pane(&Pane::Settings).is_some(),
        "the gear opens the Settings tab"
    );
    assert_eq!(
        reads.load(Ordering::SeqCst),
        1,
        "opening Settings reads accounts once"
    );
    h.get_by_label("Signed in as me on github.com");
}

#[test]
fn enter_in_host_asks_prw_to_set_it_once() {
    let prw = Fake::new(world());
    let sets = prw.sets.clone();
    let reads = prw.accounts_reads.clone();
    let mut h = harness("set-host.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    let host = h.get_by_label("Host");
    host.focus();
    host.type_text("github.acme.test");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);

    assert_eq!(
        *sets.lock().unwrap(),
        vec![("github_host".to_string(), "github.acme.test".to_string())],
        "Enter in Host asks prw to set github_host once"
    );
    assert!(
        !h.state().state.settings.drafts.contains_key("github_host"),
        "a Set that comes back ok drops the draft"
    );
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "a Set that comes back ok reads again"
    );
}

#[test]
fn a_refused_value_keeps_the_typing_and_shows_the_rule() {
    let prw = Fake::new(world());
    *prw.set_reply.lock().unwrap() = Err("a host name, e.g. github.com".into());
    let sets = prw.sets.clone();
    let mut h = harness("refused-host.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);

    let host = h.get_by_label("Host");
    host.focus();
    host.type_text("not a host!");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);

    assert_eq!(
        *sets.lock().unwrap(),
        vec![("github_host".to_string(), "not a host!".to_string())]
    );
    assert_eq!(
        h.state()
            .state
            .settings
            .drafts
            .get("github_host")
            .map(String::as_str),
        Some("not a host!"),
        "a refusal keeps the typing"
    );
    h.get_by_label("a host name, e.g. github.com");
}

#[test]
fn check_github_access_asks_once() {
    let prw = Fake::new(world());
    let checks = prw.access_checks.clone();
    let mut h = harness("access.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    assert_eq!(checks.load(Ordering::SeqCst), 0);

    h.get_by_label("Check GitHub access").click();
    h.run_steps(4);

    assert_eq!(checks.load(Ordering::SeqCst), 1);
    h.get_by_label("GitHub access is fine. gh is logged in as me, and 2 repos read.");
}

#[test]
fn a_running_sign_in_shows_its_code_and_reads_again() {
    let signed_out = Accounts {
        github: GithubAccount {
            host: String::new(),
            host_default: "github.com".into(),
            me: String::new(),
            signed_in: String::new(),
            answered: true,
            why: "gh is not logged in".into(),
            sign_in: None,
        },
        credentials: Credentials {
            claude: Login {
                signed_in: true,
                why: String::new(),
            },
        },
    };
    let prw = Fake::new(signed_out);
    let reads = prw.accounts_reads.clone();
    let sign_ins = prw.sign_ins.clone();
    let mut h = harness("sign-in.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    h.get_by_label("Sign in").click();
    h.run_steps(4);

    assert_eq!(sign_ins.load(Ordering::SeqCst), 1);
    h.get_by_label("8F2A-91C3");
    h.get_by_label("https://github.com/login/device");
    let after_start = reads.load(Ordering::SeqCst);

    let next_time = h.ctx.input(|i| i.time) + SIGN_IN_EVERY + 0.1;
    h.input_mut().time = Some(next_time);
    h.run_steps(3);
    assert!(
        reads.load(Ordering::SeqCst) > after_start,
        "a running sign-in reads again after 1 s"
    );
}

#[test]
fn the_sections_are_github_and_credentials() {
    let prw = Fake::new(world());
    let mut h = harness("sections.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);

    h.get_by_role_and_label(egui::Role::Button, "GitHub");
    let creds = h.get_by_role_and_label(egui::Role::Button, "Credentials");
    assert!(h.query_by_label("Jira").is_none());
    assert!(h.query_by_label("Keys").is_none());

    creds.click();
    h.run_steps(3);
    h.get_by_label("The logins PR Watch uses beside GitHub and Jira.");
    h.get_by_label("Claude Code");
    h.get_by_label("Signed in");
}

#[test]
fn leaving_a_field_by_clicking_a_button_or_another_section_saves_it() {
    let prw = Fake::new(world());
    let sets = prw.sets.clone();
    let checks = prw.access_checks.clone();
    let mut h = harness("leave-field.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);

    let host = h.get_by_label("Host");
    host.focus();
    host.type_text("github.acme.test");
    h.run_steps(2);
    h.get_by_label("Check GitHub access").click();
    h.run_steps(4);

    assert_eq!(
        *sets.lock().unwrap(),
        vec![("github_host".to_string(), "github.acme.test".to_string())],
        "clicking Check GitHub access saves Host"
    );
    assert_eq!(
        checks.load(Ordering::SeqCst),
        1,
        "clicking Check GitHub access also runs the check"
    );

    let login = h.get_by_label("Your login");
    login.focus();
    login.type_text("-two");
    h.run_steps(2);
    h.get_by_role_and_label(egui::Role::Button, "Credentials")
        .click();
    h.run_steps(4);

    assert_eq!(
        *sets.lock().unwrap(),
        vec![
            ("github_host".to_string(), "github.acme.test".to_string()),
            ("me".to_string(), "me-two".to_string()),
        ],
        "clicking Credentials saves Your login"
    );
    h.get_by_label("Claude Code");
}

#[test]
fn a_saved_field_keeps_its_new_value_while_the_follow_up_read_is_in_flight() {
    let prw = Fake::new(world());
    let (tx_initial, rx_initial) = mpsc::channel();
    let _ = tx_initial.send(Ok(world()));
    let (_tx_reread, rx_reread) = mpsc::channel();
    prw.accounts_pending.lock().unwrap().push_back(rx_initial);
    prw.accounts_pending.lock().unwrap().push_back(rx_reread);
    let reads = prw.accounts_reads.clone();
    let mut h = harness("in-flight-reread.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    let host = h.get_by_label("Host");
    host.focus();
    host.type_text("github.acme.test");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);

    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "finishing Set starts the follow-up accounts read"
    );
    assert_eq!(
        h.state()
            .state
            .settings
            .accounts
            .as_ref()
            .map(|a| a.github.host.as_str()),
        Some("github.acme.test"),
        "accounts holds the saved host while the follow-up read is still in flight"
    );
}

#[test]
fn check_access_and_sign_in_wait_for_an_in_flight_save() {
    let signed_out = Accounts {
        github: GithubAccount {
            host: String::new(),
            host_default: "github.com".into(),
            me: String::new(),
            signed_in: String::new(),
            answered: true,
            why: "gh is not logged in".into(),
            sign_in: None,
        },
        credentials: Credentials {
            claude: Login {
                signed_in: true,
                why: String::new(),
            },
        },
    };
    let prw = Fake::new(signed_out);
    let (tx_save1, rx_save1) = mpsc::channel();
    let (tx_save2, rx_save2) = mpsc::channel();
    prw.set_pending.lock().unwrap().push_back(rx_save1);
    prw.set_pending.lock().unwrap().push_back(rx_save2);
    let sets = prw.sets.clone();
    let checks = prw.access_checks.clone();
    let sign_ins = prw.sign_ins.clone();
    let mut h = harness("wait-for-save.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);

    let host = h.get_by_label("Host");
    host.focus();
    host.type_text("github.acme.test");
    h.run_steps(2);
    h.get_by_label("Check GitHub access").click();
    h.run_steps(3);

    assert_eq!(sets.lock().unwrap().len(), 1);
    assert_eq!(
        checks.load(Ordering::SeqCst),
        0,
        "Check GitHub access waits while the field save is in flight"
    );

    tx_save1.send(Ok("Saved.".into())).unwrap();
    h.run_steps(4);
    assert_eq!(
        checks.load(Ordering::SeqCst),
        1,
        "Check GitHub access runs once the save finishes"
    );

    let login = h.get_by_label("Your login");
    login.focus();
    login.type_text("octocat");
    h.run_steps(2);
    h.get_by_label("Sign in").click();
    h.run_steps(3);

    assert_eq!(sets.lock().unwrap().len(), 2);
    assert_eq!(
        sign_ins.load(Ordering::SeqCst),
        0,
        "Sign in waits while the field save is in flight"
    );

    tx_save2.send(Ok("Saved.".into())).unwrap();
    h.run_steps(4);
    assert_eq!(
        sign_ins.load(Ordering::SeqCst),
        1,
        "Sign in runs once the save finishes"
    );
}

#[test]
fn an_access_field_error_shows_under_its_field_and_clears_when_edited() {
    let mut initial = world();
    initial.github.me = String::new();
    let prw = Fake::new(initial);
    *prw.access_reply.lock().unwrap() = Ok(Access {
        ok: false,
        message: String::new(),
        fields: std::collections::BTreeMap::from([("me".to_string(), "required".to_string())]),
        lines: Vec::new(),
    });
    let mut h = harness("access-field-err.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);

    h.get_by_label("Check GitHub access").click();
    h.run_steps(4);

    let login_y = h.get_by_label("Your login").rect().max.y;
    let required_y = h.get_by_label("required").rect().min.y;
    let check_y = h.get_by_label("Check GitHub access").rect().min.y;
    assert!(
        required_y >= login_y && required_y < check_y,
        "the field error shows under Your login ({login_y}..{check_y}), got y={required_y}"
    );

    let login = h.get_by_label("Your login");
    login.focus();
    login.type_text("octocat");
    h.run_steps(2);
    assert!(
        h.query_by_label("required").is_none(),
        "editing Your login clears its access error at once"
    );

    h.key_press(Key::Enter);
    h.run_steps(4);
    assert!(
        h.query_by_label("required").is_none(),
        "the error stays cleared after saving"
    );
}
