use crate::common::fresh;
use eframe::egui::{self, Key};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_core::tokens::TokenPlace;
use prw_window::accounts::{
    Access, Accounts, GithubAccount, GithubHost, JiraAccount, Login, ProviderAccounts, SignIn,
};
use prw_window::app::App;
use prw_window::fields::Fields;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::Prw;
use prw_window::settings::Section;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

const WORLD: &str = include_str!("worlds/settings.json");

fn world() -> Accounts {
    serde_json::from_str(WORLD).expect("valid settings world fixture")
}

type Sets = Arc<Mutex<Vec<(String, String)>>>;
type HeldReads = Arc<Mutex<VecDeque<Receiver<Result<Accounts, String>>>>>;

struct Fake {
    accounts_reads: Arc<AtomicUsize>,
    accounts_pending: HeldReads,
    accounts_queue: Mutex<VecDeque<Result<Accounts, String>>>,
    accounts_fallback: Mutex<Accounts>,
    my_prs_reads: Arc<AtomicUsize>,
    my_prs_queue: Mutex<VecDeque<Result<MyPrs, String>>>,
    my_prs_fallback: Mutex<MyPrs>,
    sets: Sets,
    set_pending: Mutex<VecDeque<Receiver<Result<String, String>>>>,
    set_reply: Mutex<Result<String, String>>,
    target_sign_ins: Arc<Mutex<Vec<String>>>,
    sign_in_codes: Arc<Mutex<Vec<(String, String)>>>,
    sign_in_cancels: Arc<Mutex<Vec<String>>>,
    target_sign_in_reply: Arc<Mutex<Result<String, String>>>,
    access_checks: Arc<AtomicUsize>,
    access_reply: Mutex<Result<Access, String>>,
    jira_tests: Arc<Mutex<Vec<(String, String, String)>>>,
    jira_test_reply: Arc<Mutex<Result<String, String>>>,
    jira_saves: Arc<Mutex<Vec<(String, String)>>>,
    jira_save_reply: Mutex<Result<String, String>>,
    github_saves: Arc<Mutex<Vec<(String, String)>>>,
    github_save_reply: Mutex<Result<String, String>>,
}

impl Fake {
    fn new(initial: Accounts) -> Self {
        let jira_signed_in = initial.jira.signed_in;
        Fake {
            accounts_reads: Arc::new(AtomicUsize::new(0)),
            accounts_pending: Arc::new(Mutex::new(VecDeque::new())),
            accounts_queue: Mutex::new(VecDeque::new()),
            accounts_fallback: Mutex::new(initial),
            my_prs_reads: Arc::new(AtomicUsize::new(0)),
            my_prs_queue: Mutex::new(VecDeque::new()),
            my_prs_fallback: Mutex::new(MyPrs {
                jira_signed_in,
                ..Default::default()
            }),
            sets: Arc::new(Mutex::new(Vec::new())),
            set_pending: Mutex::new(VecDeque::new()),
            set_reply: Mutex::new(Ok("Saved.".into())),
            target_sign_ins: Arc::new(Mutex::new(Vec::new())),
            sign_in_codes: Arc::new(Mutex::new(Vec::new())),
            sign_in_cancels: Arc::new(Mutex::new(Vec::new())),
            target_sign_in_reply: Arc::new(Mutex::new(Ok(String::new()))),
            access_checks: Arc::new(AtomicUsize::new(0)),
            access_reply: Mutex::new(Ok(Access {
                ok: true,
                message: "GitHub access is fine. 2 repos read.".into(),
                fields: std::collections::BTreeMap::new(),
                lines: Vec::new(),
            })),
            jira_tests: Arc::new(Mutex::new(Vec::new())),
            jira_test_reply: Arc::new(Mutex::new(Ok("Connected as Octo Reviewer".into()))),
            jira_saves: Arc::new(Mutex::new(Vec::new())),
            jira_save_reply: Mutex::new(Ok(TokenPlace::Store.saved_line())),
            github_saves: Arc::new(Mutex::new(Vec::new())),
            github_save_reply: Mutex::new(Ok("Signed in as octo on github.com".into())),
        }
    }
}

impl Prw for Fake {
    fn layout_store(&self, path: std::path::PathBuf) -> Box<dyn prw_window::layout::LayoutStore> {
        Box::new(crate::common::FileLayoutStore(path))
    }

    fn keys(
        &self,
    ) -> std::sync::mpsc::Receiver<Result<std::collections::BTreeMap<String, String>, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(std::collections::BTreeMap::new()));
        receive
    }

    fn fields(&self) -> Receiver<Result<Fields, String>> {
        let (send, receive) = mpsc::channel();
        let fields = serde_json::from_str(include_str!("worlds/settings-fields.json"))
            .expect("valid settings fields world fixture");
        let _ = send.send(Ok(fields));
        receive
    }

    fn repos_tool(&self) -> Receiver<Result<prw_answers::repostool::ReposAnswer, String>> {
        let (send, receive) = mpsc::channel();
        let view = serde_json::from_str(include_str!("worlds/settings-repos.json"))
            .expect("valid settings repos world fixture");
        let _ = send.send(Ok(view));
        receive
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        self.my_prs_reads.fetch_add(1, Ordering::SeqCst);
        let reply = self
            .my_prs_queue
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Ok(self.my_prs_fallback.lock().unwrap().clone()));
        let (send, receive) = mpsc::channel();
        let _ = send.send(reply);
        receive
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
                "jira_site" => {
                    let clean = value.trim().trim_end_matches('/').to_string();
                    acc.jira.site.clone_from(&clean);
                    acc.jira.signed_in = !clean.is_empty() && acc.jira.token_saved;
                    self.my_prs_fallback.lock().unwrap().jira_signed_in = acc.jira.signed_in;
                }
                "jira_team" => acc.jira.team = value,
                _ => {}
            }
        }
        let (send, receive) = mpsc::channel();
        let _ = send.send(reply);
        receive
    }

    fn sign_in_target(&self, target: String) -> Receiver<Result<String, String>> {
        self.target_sign_ins.lock().unwrap().push(target.clone());
        let reply = self.target_sign_in_reply.lock().unwrap().clone();
        if reply.is_ok() && target == "claude" {
            self.accounts_fallback
                .lock()
                .unwrap()
                .provider
                .claude
                .sign_in = Some(SignIn {
                target,
                link: "https://auth.acme.test/login/9f3k".into(),
                prompt: prw_window::accounts::SignInPrompt {
                    asks_code: true,
                    ..Default::default()
                },
                ..Default::default()
            });
        }
        let (send, receive) = mpsc::channel();
        let _ = send.send(reply);
        receive
    }

    fn save_github_token(&self, host: String, token: String) -> Receiver<Result<String, String>> {
        self.github_saves.lock().unwrap().push((host, token));
        let reply = self.github_save_reply.lock().unwrap().clone();
        let (send, receive) = mpsc::channel();
        let _ = send.send(reply);
        receive
    }

    fn send_sign_in_code(&self, target: String, code: String) -> Receiver<Result<String, String>> {
        self.sign_in_codes
            .lock()
            .unwrap()
            .push((target.clone(), code));
        if target == "claude" {
            let mut acc = self.accounts_fallback.lock().unwrap();
            acc.provider.claude = Login {
                signed_in: true,
                installed: true,
                install_url: None,
                why: String::new(),
                account: "lena@acme.test · Pro plan".into(),
                sign_in: None,
                no_answer: None,
            };
        }
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(String::new()));
        receive
    }

    fn cancel_sign_in(&self, target: String) -> Receiver<Result<String, String>> {
        self.sign_in_cancels.lock().unwrap().push(target.clone());
        if target == "claude" {
            self.accounts_fallback
                .lock()
                .unwrap()
                .provider
                .claude
                .sign_in = None;
        }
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

    fn test_jira(
        &self,
        site: String,
        email: String,
        token: String,
    ) -> Receiver<Result<String, String>> {
        self.jira_tests.lock().unwrap().push((site, email, token));
        let (send, receive) = mpsc::channel();
        let _ = send.send(self.jira_test_reply.lock().unwrap().clone());
        receive
    }

    fn save_jira_login(&self, email: String, token: String) -> Receiver<Result<String, String>> {
        self.jira_saves.lock().unwrap().push((email.clone(), token));
        let reply = self.jira_save_reply.lock().unwrap().clone();
        if reply.is_ok() {
            let mut acc = self.accounts_fallback.lock().unwrap();
            acc.jira.email = email;
            acc.jira.token_saved = true;
            acc.jira.signed_in = !acc.jira.site.is_empty();
            self.my_prs_fallback.lock().unwrap().jira_signed_in = acc.jira.signed_in;
        }
        let (send, receive) = mpsc::channel();
        let _ = send.send(reply);
        receive
    }
}

fn harness(name: &str, prw: Fake) -> Harness<'static, App> {
    harness_wide(name, prw, 1400.0)
}

fn harness_wide(name: &str, prw: Fake, width: f32) -> Harness<'static, App> {
    let layout = fresh(name);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(width, 900.0))
            .with_accessibility_check(true)
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}

#[test]
fn the_world_parses() {
    let parsed = world();
    assert_eq!(parsed.github.hosts.len(), 1);
    assert_eq!(parsed.github.hosts[0].host, "github.com");
    assert_eq!(parsed.github.hosts[0].signed_in, "me");
    assert!(parsed.github.hosts[0].answered);
    assert!(!parsed.jira.token_saved);
    assert!(!parsed.jira.signed_in);
    assert!(parsed.provider.claude.signed_in);
}

#[test]
fn the_gear_opens_settings_and_reads_once() {
    let prw = Fake::new(world());
    let reads = Arc::clone(&prw.accounts_reads);
    let mut h = harness("gear.json", prw);
    assert!(
        !h.state().on_screen(Pane::Settings),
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
        h.state().on_screen(Pane::Settings),
        "the gear opens Settings"
    );
    assert_eq!(
        reads.load(Ordering::SeqCst),
        1,
        "opening Settings reads accounts once"
    );
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);
    h.get_by_label("Signed in as me on github.com");
}

#[test]
fn ask_reviewers_under_your_prs() {
    let mut h = harness("ask-reviewers.json", Fake::new(world()));
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_all_by_role_and_label(egui::Role::Button, "My PRs")
        .last()
        .expect("My PRs in Settings")
        .click();
    h.run_steps(3);
    h.get_all_by_label("Advanced")
        .last()
        .expect("the fold")
        .scroll_to_me();
    h.run_steps(3);
    h.get_all_by_label("Advanced")
        .last()
        .expect("the fold")
        .click();
    h.run_steps(4);
    h.get_by_label("Ask for reviewers");

    h.get_by_label("Groups \u{203a}").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Groups \u{203a}").click();
    h.run_steps(4);

    assert_eq!(h.state().state.settings.section, Section::ReposRules);
}

#[cfg(feature = "plus")]
#[test]
fn enter_in_field_asks_prw_to_set_it_once() {
    let prw = Fake::new(world());
    let sets = Arc::clone(&prw.sets);
    let reads = Arc::clone(&prw.accounts_reads);
    let mut h = harness("set-site.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    let site = h.get_by_label("Site");
    site.focus();
    site.type_text("https://jira.acme.test");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);

    assert_eq!(
        *sets.lock().unwrap(),
        vec![(
            "jira_site".to_string(),
            "https://jira.acme.test".to_string()
        )],
        "Enter in Site asks prw to set jira_site once"
    );
    assert!(
        !h.state().state.settings.drafts.contains_key("jira_site"),
        "a Set that comes back ok drops the draft"
    );
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "a Set that comes back ok reads again"
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_refused_value_keeps_the_typing_and_shows_the_rule() {
    let prw = Fake::new(world());
    *prw.set_reply.lock().unwrap() = Err("starts with https:// or http://".into());
    let sets = Arc::clone(&prw.sets);
    let mut h = harness("refused-site.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);

    let site = h.get_by_label("Site");
    site.focus();
    site.type_text("not a url");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);

    assert_eq!(
        *sets.lock().unwrap(),
        vec![("jira_site".to_string(), "not a url".to_string())]
    );
    assert_eq!(
        h.state()
            .state
            .settings
            .drafts
            .get("jira_site")
            .map(String::as_str),
        Some("not a url"),
        "a refusal keeps the typing"
    );
    h.get_by_label("starts with https:// or http://");
}

#[cfg(feature = "plus")]
#[test]
fn escape_on_a_refused_value_brings_the_saved_one_back_without_its_rule() {
    let mut saved = world();
    saved.jira.site = "https://jira.example.com".into();
    let prw = Fake::new(saved);
    *prw.set_reply.lock().unwrap() = Err("starts with https:// or http://".into());
    let sets = Arc::clone(&prw.sets);
    let mut h = harness("refused-site-escape.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);

    let site = h.get_by_role_and_label(egui::Role::TextInput, "Site");
    site.focus();
    site.type_text("not a url");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
    h.get_by_label("starts with https:// or http://");
    assert_eq!(sets.lock().unwrap().len(), 1);

    h.get_by_role_and_label(egui::Role::TextInput, "Site")
        .focus();
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(h.state().on_screen(Pane::Settings));

    let shown = h
        .get_by_role_and_label(egui::Role::TextInput, "Site")
        .accesskit_node()
        .value()
        .unwrap_or_default();
    assert_eq!(
        shown, "https://jira.example.com",
        "Escape shows the saved value"
    );
    assert!(
        h.query_by_label("starts with https:// or http://")
            .is_none(),
        "the rule goes with the typed value"
    );
    assert_eq!(sets.lock().unwrap().len(), 1, "Escape sends nothing");
}

#[cfg(feature = "plus")]
#[test]
fn escape_in_a_field_keeps_the_access_checks_line_under_it() {
    let prw = Fake::new(world());
    *prw.access_reply.lock().unwrap() = Ok(Access {
        ok: false,
        message: String::new(),
        fields: std::collections::BTreeMap::from([(
            "jira_site".to_string(),
            "GitHub access cannot reach this site".to_string(),
        )]),
        lines: Vec::new(),
    });
    let sets = Arc::clone(&prw.sets);
    let mut h = harness("access-escape.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(4);
    h.get_by_label("Check GitHub access").click();
    h.run_steps(4);
    h.get_by_label("GitHub access cannot reach this site");

    h.get_by_role_and_label(egui::Role::TextInput, "Site")
        .focus();
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(h.state().on_screen(Pane::Settings));

    h.get_by_label("GitHub access cannot reach this site");
    assert!(sets.lock().unwrap().is_empty(), "Escape sends nothing");
}

#[cfg(feature = "plus")]
#[test]
fn the_first_escape_in_a_field_puts_the_saved_value_back_and_the_second_closes_settings() {
    let mut saved = world();
    saved.jira.site = "https://jira.example.com".into();
    let prw = Fake::new(saved);
    let sets = Arc::clone(&prw.sets);
    let mut h = harness("site-escape-twice.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);

    let site = h.get_by_role_and_label(egui::Role::TextInput, "Site");
    site.focus();
    site.type_text("x");
    h.run_steps(2);
    assert!(h.state().state.settings.drafts.contains_key("jira_site"));
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(
        h.state().on_screen(Pane::Settings),
        "the first Escape only ends the typing"
    );
    assert_eq!(
        h.get_by_role_and_label(egui::Role::TextInput, "Site")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("https://jira.example.com")
    );

    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(
        !h.state().on_screen(Pane::Settings),
        "the second Escape closes Settings"
    );
    assert!(sets.lock().unwrap().is_empty(), "Escape sends nothing");
}

#[test]
fn check_github_access_asks_once() {
    let prw = Fake::new(world());
    let checks = Arc::clone(&prw.access_checks);
    let mut h = harness("access.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(4);
    assert_eq!(checks.load(Ordering::SeqCst), 0);

    h.get_by_label("Check GitHub access").click();
    h.run_steps(4);

    assert_eq!(checks.load(Ordering::SeqCst), 1);
    h.get_by_label("GitHub access is fine. 2 repos read.");
}

fn signed_out() -> Accounts {
    Accounts {
        stamp: String::new(),
        github: GithubAccount {
            hosts: vec![GithubHost {
                host: "github.com".into(),
                signed_in: String::new(),
                answered: true,
                why: String::new(),
                token_place: TokenPlace::None,
                token_page: "https://github.com/settings/tokens/new?scopes=repo,read:org,workflow&description=Ann%27s%20Mac".into(),
            }],
        },
        jira: JiraAccount::default(),
        slack: prw_answers::slack::SlackAccount::default(),
        provider: ProviderAccounts {
            claude: Login {
                signed_in: true,
                why: String::new(),
                ..Default::default()
            },
            agy: None,
        },
    }
}

#[cfg(feature = "plus")]
#[test]
fn the_sections_have_no_credentials_and_ai_provider_shows_sign_in_rows() {
    let mut acc = world();
    acc.provider.agy = Some(Login {
        signed_in: true,
        why: String::new(),
        ..Default::default()
    });
    let prw = Fake::new(acc);
    let mut h = harness("sections.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);

    h.get_by_role_and_label(egui::Role::Button, "Accounts");
    assert!(
        h.query_by_role_and_label(egui::Role::Button, "Credentials")
            .is_none(),
        "Credentials tab is gone"
    );
    h.get_by_role_and_label(egui::Role::Button, "Shortcuts");
    assert!(
        h.query_by_role_and_label(egui::Role::Button, "Keys")
            .is_none(),
        "Keys tab is renamed to Shortcuts"
    );

    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);
    h.get_by_label(Section::Accounts.about());

    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(3);
    h.get_by_role_and_label(egui::Role::Label, "Claude Code");
    h.get_by_role_and_label(egui::Role::Label, "Antigravity");
    assert_eq!(h.get_all_by_label("Signed in").count(), 2);

    let mut out = world();
    out.provider.claude = Login {
        signed_in: false,
        why: "claude expired".into(),
        ..Default::default()
    };
    out.provider.agy = Some(Login {
        signed_in: false,
        why: "agy expired".into(),
        ..Default::default()
    });
    let prw = Fake::new(out);
    let mut h = harness("sections-signed-out.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(3);
    h.get_by_label("claude expired");
    h.get_by_label("agy expired");
    assert_eq!(h.get_all_by_label("Sign in").count(), 2);
}

#[cfg(feature = "plus")]
#[test]
fn leaving_a_field_by_clicking_a_button_or_another_section_saves_it() {
    let prw = Fake::new(world());
    let sets = Arc::clone(&prw.sets);
    let mut h = harness("leave-field.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);

    let site = h.get_by_label("Site");
    site.focus();
    site.type_text("https://jira.acme.test");
    h.run_steps(2);
    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(4);

    assert_eq!(
        *sets.lock().unwrap(),
        vec![(
            "jira_site".to_string(),
            "https://jira.acme.test".to_string()
        )],
        "clicking AI provider saves Site"
    );
    h.get_by_role_and_label(egui::Role::Label, "Claude Code");
}

#[cfg(feature = "plus")]
#[test]
fn a_saved_field_keeps_its_new_value_while_the_follow_up_read_is_in_flight() {
    let prw = Fake::new(world());
    let (tx_initial, rx_initial) = mpsc::channel();
    let _ = tx_initial.send(Ok(world()));
    let (_tx_reread, rx_reread) = mpsc::channel();
    prw.accounts_pending.lock().unwrap().push_back(rx_initial);
    prw.accounts_pending.lock().unwrap().push_back(rx_reread);
    let reads = Arc::clone(&prw.accounts_reads);
    let mut h = harness("in-flight-reread.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);

    let site = h.get_by_label("Site");
    site.focus();
    site.type_text("https://jira.acme.test");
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
            .map(|a| a.jira.site.as_str()),
        Some("https://jira.acme.test"),
        "accounts holds the saved site while the follow-up read is still in flight"
    );
}

#[cfg(feature = "plus")]
#[test]
fn check_access_waits_for_an_in_flight_save() {
    let prw = Fake::new(signed_out());
    let (tx_save1, rx_save1) = mpsc::channel();
    prw.set_pending.lock().unwrap().push_back(rx_save1);
    let sets = Arc::clone(&prw.sets);
    let checks = Arc::clone(&prw.access_checks);
    let mut h = harness("wait-for-save.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);

    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);
    let site = h.get_by_label("Site");
    site.focus();
    site.type_text("https://jira.acme.test");
    h.run_steps(2);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);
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
}

#[test]
fn github_tab_shows_two_hosts_without_host_fields() {
    let mut acc = world();
    acc.github.hosts = vec![
        GithubHost {
            host: "github.com".into(),
            signed_in: "octo".into(),
            answered: true,
            why: String::new(),
            token_place: TokenPlace::Store,
            token_page: String::new(),
        },
        GithubHost {
            host: "ghe.acme.test".into(),
            signed_in: String::new(),
            answered: true,
            why: String::new(),
            token_place: TokenPlace::None,
            token_page: String::new(),
        },
    ];
    let prw = Fake::new(acc);
    let mut h = harness("two-hosts.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(4);

    h.get_by_label("Signed in as octo on github.com");
    h.get_by_label("ghe.acme.test: Not signed in");
    assert!(h.query_by_label("Host").is_none());

    assert_eq!(h.get_all_by_label("Token").count(), 2);
}

#[test]
fn github_token_row_shows_scope_hint_only_with_a_token_page() {
    let hint =
        "The link pre-ticks the scopes PR Watch needs; pick an expiration and generate the token.";

    let mut with_page = harness("token-hint-shown.json", Fake::new(signed_out()));
    with_page.get_by_label("Settings").click();
    with_page.run_steps(4);
    with_page
        .get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    with_page.run_steps(4);
    with_page.get_by_label(hint);

    let mut acc = signed_out();
    acc.github.hosts[0].token_page.clear();
    let mut without_page = harness("token-hint-hidden.json", Fake::new(acc));
    without_page.get_by_label("Settings").click();
    without_page.run_steps(4);
    without_page
        .get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    without_page.run_steps(4);
    assert!(without_page.query_by_label(hint).is_none());
}

#[test]
fn saving_a_github_token_sends_the_host_and_the_token_and_clears_the_field() {
    let prw = Fake::new(signed_out());
    let saves = Arc::clone(&prw.github_saves);
    let mut h = harness("github-token.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(4);

    let token = h.get_by_label("Token");
    token.focus();
    token.type_text("ghp_secret");
    h.run_steps(2);
    h.get_all_by_label("Save").next().unwrap().click();
    h.run_steps(4);

    assert_eq!(
        *saves.lock().unwrap(),
        vec![("github.com".to_string(), "ghp_secret".to_string())]
    );
    h.get_by_label("Signed in as octo on github.com");
    assert!(!h
        .state()
        .state
        .settings
        .github_tokens
        .is_saving("github.com"));
}

#[test]
fn save_waits_for_a_typed_token_and_says_so() {
    const WHY: &str = "Paste a token first.";
    let prw = Fake::new(signed_out());
    let saves = Arc::clone(&prw.github_saves);
    let mut h = harness("github-token-empty.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(4);
    let is_off = |h: &Harness<'static, App>| {
        let save = h
            .get_all_by_role_and_label(egui::Role::Button, "Save")
            .next();
        save.unwrap().accesskit_node().is_disabled()
    };

    assert!(is_off(&h), "nothing is typed");
    h.get_all_by_label("Save").next().unwrap().hover();
    h.run_steps(20);
    h.get_by_label(WHY);

    h.get_by_label("Token").focus();
    h.get_by_label("Token").type_text(" ");
    h.run_steps(2);
    assert!(is_off(&h), "a space is no token");

    h.get_by_label("Token").type_text("g");
    h.run_steps(2);
    assert!(!is_off(&h), "one letter is typed");
    assert!(saves.lock().unwrap().is_empty());
}

#[test]
fn a_refused_github_token_shows_one_red_line_and_keeps_the_field() {
    let prw = Fake::new(signed_out());
    *prw.github_save_reply.lock().unwrap() = Err("GitHub refused this token.".into());
    let mut h = harness("github-token-refused.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(4);

    let token = h.get_by_label("Token");
    token.focus();
    token.type_text("ghp_bad");
    h.run_steps(2);
    h.get_all_by_label("Save").next().unwrap().click();
    h.run_steps(4);

    h.get_by_label("GitHub refused this token.");
    h.get_by_label("github.com: Not signed in");
}

#[test]
fn the_github_row_links_to_the_new_token_page() {
    let prw = Fake::new(signed_out());
    let mut h = harness("github-token-link.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(4);

    assert!(h.query_all_by_label("Create a token ↗").next().is_some());
}

#[test]
fn github_hosts_show_where_kept_tokens_live_and_hide_when_none() {
    let mut acc = world();
    acc.github.hosts = vec![
        GithubHost {
            host: "github.com".into(),
            signed_in: "octo".into(),
            answered: true,
            why: String::new(),
            token_place: TokenPlace::Store,
            token_page: String::new(),
        },
        GithubHost {
            host: "ghe.acme.test".into(),
            signed_in: "work".into(),
            answered: true,
            why: String::new(),
            token_place: TokenPlace::File,
            token_page: String::new(),
        },
        GithubHost {
            host: "none.acme.test".into(),
            signed_in: String::new(),
            answered: true,
            why: String::new(),
            token_place: TokenPlace::None,
            token_page: String::new(),
        },
    ];
    let mut h = harness("github-token-places.json", Fake::new(acc));
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(4);

    assert_eq!(
        h.get_all_by_label(&TokenPlace::Store.note().unwrap())
            .count(),
        1
    );
    assert_eq!(
        h.get_all_by_label(&TokenPlace::File.note().unwrap())
            .count(),
        1
    );
}

#[cfg(feature = "plus")]
#[test]
fn settings_jira_shows_token_place_note_and_drops_old_file_sentence() {
    for place in [TokenPlace::Store, TokenPlace::File, TokenPlace::None] {
        let mut acc = world();
        acc.jira.token_place = place;
        let mut h = harness("jira-token-place.json", Fake::new(acc));
        h.get_by_label("Settings").click();
        h.run_steps(4);
        h.get_by_role_and_label(egui::Role::Button, "Accounts")
            .click();
        h.run_steps(4);

        assert!(
            h.query_by_label(
                "Made on Atlassian's token page. Test asks Jira and saves nothing. Kept where only you can read it, never in config.json."
            )
            .is_none()
        );
        h.get_by_label("Made on Atlassian's token page. Test asks Jira and saves nothing.");
        if let Some(note) = place.note() {
            h.get_by_label(&note);
        } else {
            assert!(h
                .query_by_label(&TokenPlace::Store.note().unwrap())
                .is_none());
            assert!(h
                .query_by_label(&TokenPlace::File.note().unwrap())
                .is_none());
        }
    }
}

#[cfg(feature = "plus")]
#[test]
fn while_jira_is_signed_out_no_ticket_view_or_tab_is_listed() {
    let prw = Fake::new(world());
    let h = harness("jira-hidden.json", prw);
    assert!(
        h.query_by_label("My tickets").is_none(),
        "My tickets is hidden while Jira is signed out"
    );

    let mut signed_in_world = world();
    signed_in_world.jira = JiraAccount {
        site: "https://acme.atlassian.net".into(),
        team: String::new(),
        email: "octo@work.test".into(),
        token_saved: true,
        token_place: TokenPlace::Store,
        signed_in: true,
        unread: String::new(),
    };
    let prw = Fake::new(signed_in_world);
    let mut h = harness("jira-shown.json", prw);
    h.get_by_label("My tickets").click();
    h.run_steps(3);
    assert!(h.state().on_screen(Pane::Tickets));
}

#[cfg(feature = "plus")]
#[test]
fn settings_jira_login_that_could_not_be_read_says_why_and_not_signed_in_or_out() {
    let mut locked = world();
    let why = "the keychain did not give the Jira login: it is locked";
    locked.jira = JiraAccount {
        site: "https://acme.atlassian.net".into(),
        signed_in: true,
        unread: why.into(),
        ..JiraAccount::default()
    };
    let mut h = harness("jira-unread.json", Fake::new(locked));
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);

    h.get_by_label(why);
    assert!(h
        .query_by_label("Signed in on https://acme.atlassian.net")
        .is_none());
    assert!(h.query_by_label("Not signed in").is_none());
}

#[cfg(feature = "plus")]
#[test]
fn settings_jira_signed_out_explains_how_to_turn_tickets_on() {
    let prw = Fake::new(world());
    let mut h = harness("jira-signed-out.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);

    h.get_by_label("Not signed in");
    h.get_by_label("Tickets stay hidden until you sign in to Jira.");
    h.get_by_label("Site");
    h.get_by_label("Work email");
    h.get_by_label("API token");
    h.get_by_label("Test");
    assert!(h.query_all_by_label("Save").next().is_some());
    assert!(h.query_all_by_label("Create a token ↗").next().is_some());
    h.get_by_label("Jira team");
}

#[cfg(feature = "plus")]
#[test]
fn settings_jira_site_and_team_save_on_enter_and_refuse_bad_site() {
    let prw = Fake::new(world());
    let sets = Arc::clone(&prw.sets);
    let mut h = harness("jira-site-team.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);

    let site = h.get_by_label("Site");
    site.focus();
    site.type_text("https://acme.atlassian.net");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);

    let team = h.get_by_label("Jira team");
    team.focus();
    team.type_text("Platform");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);

    assert_eq!(
        *sets.lock().unwrap(),
        vec![
            (
                "jira_site".to_string(),
                "https://acme.atlassian.net".to_string()
            ),
            ("jira_team".to_string(), "Platform".to_string()),
        ]
    );

    let prw = Fake::new(world());
    *prw.set_reply.lock().unwrap() = Err("starts with https://".into());
    let mut h = harness("jira-bad-site.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);

    let site = h.get_by_label("Site");
    site.focus();
    site.type_text("bad");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);

    h.get_by_label("starts with https://");
    assert_eq!(
        h.state()
            .state
            .settings
            .drafts
            .get("jira_site")
            .map(String::as_str),
        Some("bad")
    );
}

#[cfg(feature = "plus")]
#[test]
fn settings_jira_test_and_save_call_prw_and_update_state() {
    let prw = Fake::new(world());
    let jira_tests = Arc::clone(&prw.jira_tests);
    let jira_test_reply = Arc::clone(&prw.jira_test_reply);
    let jira_saves = Arc::clone(&prw.jira_saves);
    let my_prs_reads = Arc::clone(&prw.my_prs_reads);
    let mut h = harness("jira-test-save.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);

    let site = h.get_by_label("Site");
    site.focus();
    site.type_text("https://acme.atlassian.net");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);

    let email = h.get_by_label("Work email");
    email.focus();
    email.type_text("octo@work.test");
    h.run_steps(2);

    let token = h.get_by_label("API token");
    token.focus();
    token.type_text("secret-tok");
    h.run_steps(2);

    let reads_before = my_prs_reads.load(Ordering::SeqCst);
    h.get_by_label("Test").click();
    h.run_steps(4);

    assert_eq!(
        *jira_tests.lock().unwrap(),
        vec![(
            "https://acme.atlassian.net".to_string(),
            "octo@work.test".to_string(),
            "secret-tok".to_string()
        )]
    );
    h.get_by_label("Connected as Octo Reviewer");
    assert!(
        h.query_by_label("My tickets").is_none(),
        "Test does not sign Jira in"
    );

    *jira_test_reply.lock().unwrap() =
        Err("HTTP 401: Jira refused this email and token. Use your work email.".into());
    h.get_by_label("Test").click();
    h.run_steps(4);
    h.get_by_label("HTTP 401: Jira refused this email and token. Use your work email.");

    *jira_test_reply.lock().unwrap() = Ok("Connected as Octo Reviewer".into());
    h.get_all_by_label("Save").last().unwrap().click();
    h.run_steps(4);

    assert_eq!(
        *jira_saves.lock().unwrap(),
        vec![("octo@work.test".to_string(), "secret-tok".to_string())]
    );
    h.get_by_label("Signed in as octo@work.test on https://acme.atlassian.net");
    h.get_by_label("My tickets");
    assert!(
        my_prs_reads.load(Ordering::SeqCst) > reads_before,
        "signing in to Jira refreshes My PRs"
    );

    h.get_all_by_label("Save").last().unwrap().click();
    h.run_steps(4);
    assert_eq!(
        *jira_saves.lock().unwrap(),
        vec![
            ("octo@work.test".to_string(), "secret-tok".to_string()),
            ("octo@work.test".to_string(), String::new()),
        ],
        "Save clears the typed token once saved"
    );

    h.state_mut().close_pane(Pane::Settings);
    h.run_steps(3);
    h.get_by_label("My tickets").click();
    h.run_steps(3);
    assert!(h.state().on_screen(Pane::Tickets));
    h.state_mut().focus_pane(Pane::Settings);
    h.run_steps(3);

    let site = h.get_by_label("Site");
    site.focus();
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);

    assert!(
        h.query_by_label("My tickets").is_none(),
        "My tickets hides again when Site is cleared"
    );
    assert!(!h.state().on_screen(Pane::Tickets));
}

#[cfg(feature = "plus")]
#[test]
fn the_sidebar_switches_sections_inside_the_modal() {
    let prw = Fake::new(world());
    let mut h = harness("modal-sidebar.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    assert!(h.state().on_screen(Pane::Settings));
    assert_eq!(
        h.output()
            .viewport_output
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [egui::ViewportId::ROOT]
    );

    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(3);
    h.get_by_label(Section::Accounts.about());
    assert!(h.state().on_screen(Pane::Settings));
}

#[test]
fn add_repo_opens_over_settings_and_esc_closes_only_it() {
    let prw = Fake::new(world());
    let mut h = harness("modal-add-repo.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Repos & rules")
        .click();
    h.run_steps(3);
    h.get_by_label("Pick from GitHub…").click();
    h.run_steps(4);
    assert!(h.state().state.add_repo.is_some());
    assert!(h.state().on_screen(Pane::Settings));

    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.state().state.add_repo.is_none());
    assert!(h.state().on_screen(Pane::Settings));

    h.get_by_label("Pick from GitHub…").click();
    h.run_steps(4);
    assert!(h.state().state.add_repo.is_some());
    assert!(h.state().on_screen(Pane::Settings));

    let backdrop = egui::pos2(5.0, 5.0);
    h.hover_at(backdrop);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: backdrop,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    h.run_steps(3);
    assert!(h.state().state.add_repo.is_none());
    assert!(h.state().on_screen(Pane::Settings));
}

#[test]
fn esc_while_keys_records_stops_recording_and_keeps_the_modal() {
    let prw = Fake::new(world());
    let mut h = harness("modal-keys-esc.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Shortcuts")
        .click();
    h.run_steps(4);
    h.get_by_label("Key of Next view or tool").click();
    h.run_steps(2);
    assert!(h.state().state.settings.keys.is_recording());

    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(!h.state().state.settings.keys.is_recording());
    assert!(h.state().on_screen(Pane::Settings));
}

#[test]
fn ai_provider_hides_default_and_fallback_when_one_provider_signs_out_even_with_saved_rules() {
    let mut acc = world();
    acc.provider.claude.signed_in = true;
    acc.provider.agy = Some(Login {
        signed_in: false,
        why: "not signed in".into(),
        ..Default::default()
    });
    let prw = Fake::new(acc);
    let mut h = harness("ai-provider-signed-out-rules.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.state_mut().state.settings.fields.patch(
        "sessions.provider_rules",
        r#"[{"session":"review","cli":"agy","model":"","effort":""}]"#,
    );
    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(4);

    assert!(h.query_by_label("Sessions run on").is_none());
    assert!(h
        .query_by_label("When usage runs out, go on with the other provider")
        .is_none());
    h.get_by_label("⚠ signed out");
}

#[test]
fn ai_provider_shows_agy_credits_checkbox_when_agy_signed_in_and_hides_when_signed_out() {
    let mut both = world();
    both.provider.claude.signed_in = true;
    both.provider.agy = Some(Login {
        signed_in: true,
        account: "Signed in".into(),
        ..Default::default()
    });
    let mut h = harness("ai-provider-agy-credits-both.json", Fake::new(both));
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(4);
    let node = h.get_by_role_and_label(
        egui::Role::CheckBox,
        "Use Google AI credits when quota runs out",
    );
    assert!(node.rect().width() < prw_ui::widgets::SWITCH_WIDTH);

    let mut agy_only = world();
    agy_only.provider.claude = Login {
        signed_in: false,
        why: "not signed in".into(),
        ..Default::default()
    };
    agy_only.provider.agy = Some(Login {
        signed_in: true,
        account: "Signed in".into(),
        ..Default::default()
    });
    let mut h = harness("ai-provider-agy-credits-only.json", Fake::new(agy_only));
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(4);
    assert!(h.query_by_label("Sessions run on").is_none());
    assert!(h
        .query_by_label("When usage runs out, go on with the other provider")
        .is_none());
    h.get_by_role_and_label(
        egui::Role::CheckBox,
        "Use Google AI credits when quota runs out",
    );

    let mut claude_only = world();
    claude_only.provider.claude.signed_in = true;
    claude_only.provider.agy = Some(Login {
        signed_in: false,
        why: "agy is not installed".into(),
        ..Default::default()
    });
    let mut h = harness(
        "ai-provider-agy-credits-hidden.json",
        Fake::new(claude_only),
    );
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(4);
    assert!(h
        .query_by_label("Use Google AI credits when quota runs out")
        .is_none());
}

#[test]
fn claude_row_signs_in_and_shows_account() {
    let mut out = world();
    out.provider.claude = Login {
        signed_in: false,
        why: "Not signed in".into(),
        ..Default::default()
    };
    let prw = Fake::new(out);
    *prw.target_sign_in_reply.lock().unwrap() =
        Err("Timed out: the browser did not finish the sign-in in 5 minutes.".into());
    let target_sign_ins = Arc::clone(&prw.target_sign_ins);
    let sign_in_codes = Arc::clone(&prw.sign_in_codes);
    let target_reply = Arc::clone(&prw.target_sign_in_reply);
    let mut h = harness("claude-sign-in.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(3);

    h.get_by_label("Sign in").click();
    h.run_steps(4);
    h.get_by_label("Timed out: the browser did not finish the sign-in in 5 minutes.");
    h.get_by_label("Try again");

    *target_reply.lock().unwrap() = Ok(String::new());
    h.get_by_label("Try again").click();
    h.run_steps(4);
    assert_eq!(
        *target_sign_ins.lock().unwrap(),
        vec!["claude".to_string(), "claude".to_string()]
    );
    h.get_by_label("https://auth.acme.test/login/9f3k");
    h.get_by_label("Cancel");

    let input = h.get_by_label("Paste the code");
    input.focus();
    input.type_text("my-code-9");
    h.run_steps(2);
    h.get_by_label("Send code").click();
    h.run_steps(4);

    assert_eq!(
        *sign_in_codes.lock().unwrap(),
        vec![("claude".to_string(), "my-code-9".to_string())]
    );
    h.get_by_label("lena@acme.test · Pro plan");
}

#[test]
fn a_sign_in_with_only_a_link_shows_the_link_and_cancel_and_no_code_field() {
    let mut out = world();
    out.provider.claude = Login {
        signed_in: false,
        why: "Not signed in".into(),
        sign_in: Some(SignIn {
            target: "claude".into(),
            link: "https://auth.acme.test/login/9f3k".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut h = harness("claude-sign-in-link-only.json", Fake::new(out));
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(3);

    h.get_by_label("https://auth.acme.test/login/9f3k");
    h.get_by_label("Cancel");
    assert!(h.query_by_label("Paste the code").is_none());
    assert!(h.query_by_label("Send code").is_none());
}

#[test]
fn settings_draws_fewer_rows_than_it_holds() {
    crate::screen::Screen::named("Settings").draws_fewer_rows_than_it_holds();
}

#[test]
fn provider_models_from_fields() {
    let fields: prw_window::fields::Fields = serde_json::from_str(
        r#"{
            "sections": {},
            "models": {
                "claude": { "models": [{ "id": "custom-claude", "name": "Custom Claude", "efforts": ["high"] }] },
                "agy": { "models": [{ "id": "custom-agy", "name": "Custom Agy", "efforts": ["low", "high"] }] }
            }
        }"#,
    )
    .unwrap();
    let mut state = prw_window::settings::SettingsState::new();
    state.fields.answer = Some(Arc::new(fields));
    let (claude, agy) = state.provider_models();
    assert_eq!(claude.items()[0].id, "custom-claude");
    assert_eq!(agy.items()[0].id, "custom-agy");
}

fn no_answer(since: &str, why: &str) -> prw_window::accounts::NoAnswer {
    prw_window::accounts::NoAnswer {
        since: since.into(),
        why: why.into(),
    }
}

fn no_answer_world() -> Accounts {
    let mut acc = world();
    acc.provider.claude = Login {
        signed_in: true,
        account: "lena@acme.test · Pro plan".into(),
        no_answer: Some(no_answer("11:39", "Claude Code did not answer in 30 s")),
        ..Default::default()
    };
    acc.provider.agy = Some(Login {
        no_answer: Some(no_answer(
            "11:39",
            "Antigravity gave an empty list of models",
        )),
        ..Default::default()
    });
    acc
}

#[cfg(feature = "plus")]
#[test]
fn a_sign_in_check_with_no_answer_shows_amber_words_and_no_signed_out_mark_or_button() {
    let prw = Fake::new(no_answer_world());
    let mut h = harness("no-answer.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(3);

    h.get_by_label("lena@acme.test · Pro plan");
    assert_eq!(h.get_all_by_label("no answer since 11:39").count(), 2);
    assert!(h.query_by_label("Not signed in").is_none());
    assert!(h.query_by_label("Sign in").is_none());
    assert!(h
        .query_by_label("Sign in to Claude Code or Antigravity to start sessions.")
        .is_none());
    assert!(h.query_by_label("⚠ signed out").is_none());
}

#[cfg(feature = "plus")]
#[test]
fn a_program_with_no_answer_and_nothing_known_can_still_be_picked() {
    let mut acc = no_answer_world();
    acc.provider.claude = Login {
        no_answer: Some(no_answer("11:39", "Claude Code did not answer in 30 s")),
        ..Default::default()
    };
    let prw = Fake::new(acc);
    let mut h = harness("no-answer-pick.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "AI provider")
        .click();
    h.run_steps(3);

    assert!(h
        .query_by_label("New sessions run on Antigravity.")
        .is_none());
    h.get_by_label("Rules");
}

#[cfg(feature = "plus")]
#[test]
fn sign_in_no_answer_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    std::fs::create_dir_all(&folder).unwrap();
    for (palette, shade) in [
        (&prw_ui::theme::SPRING_NIGHT, "dark"),
        (&prw_ui::themes::LIGHT, "light"),
    ] {
        let layout = fresh(&format!("no-answer-picture-{shade}.json"));
        let prw = Fake::new(no_answer_world());
        let mut h = prw_ui::kit_harness::builder(palette, crate::common::setup)
            .with_size(egui::vec2(980.0, 470.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
        h.run_steps(3);
        h.get_by_label("Settings").click();
        h.run_steps(4);
        h.get_by_role_and_label(egui::Role::Button, "AI provider")
            .click();
        h.run_steps(6);
        h.render()
            .expect("draw Settings")
            .save(std::path::Path::new(&folder).join(format!("settings-accounts-{shade}.png")))
            .unwrap();
    }
}

fn has_filled_rect(
    shapes: &[egui::epaint::ClippedShape],
    at: egui::Rect,
    colour: egui::Color32,
) -> bool {
    fn walk(shape: &egui::Shape, at: egui::Rect, colour: egui::Color32) -> bool {
        match shape {
            egui::Shape::Rect(r) => r.fill == colour && r.rect.intersects(at),
            egui::Shape::Vec(list) => list.iter().any(|s| walk(s, at, colour)),
            _ => false,
        }
    }
    shapes.iter().any(|c| walk(&c.shape, at, colour))
}

#[cfg(feature = "plus")]
#[test]
fn accounts_save_buttons_are_box_buttons_and_github_matches_jira_columns() {
    let mut acc = signed_out();
    acc.github.hosts.push(GithubHost {
        host: "ghe.acme.test".into(),
        token_page: "https://ghe.acme.test/settings/tokens/new".into(),
        token_place: TokenPlace::None,
        signed_in: String::new(),
        answered: true,
        why: String::new(),
    });
    let prw = Fake::new(acc);
    let mut h = harness("accounts-layout.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    h.run_steps(4);

    h.get_by_label("Your Jira address.");
    assert!(h
        .query_by_label("Your Jira address, e.g. https://acme.atlassian.net.")
        .is_none());

    assert_eq!(h.query_all_by_label("GitHub").count(), 1);
    let saves: Vec<egui::Rect> = h
        .get_all_by_role_and_label(egui::Role::Button, "Save")
        .map(|n| n.rect())
        .collect();
    assert_eq!(saves.len(), 3);
    let main_fill = prw_ui::theme::tokens(&h.ctx).main_fill;
    for rect in &saves {
        assert!(
            !has_filled_rect(&h.output().shapes, *rect, main_fill),
            "Accounts Save at {rect:?} must not use main_fill"
        );
    }

    let token_labels: Vec<egui::Rect> = h
        .get_all_by_role_and_label(egui::Role::Label, "Token")
        .map(|n| n.rect())
        .collect();
    assert_eq!(token_labels.len(), 2);
    let work_email_label = h
        .get_by_role_and_label(egui::Role::Label, "Work email")
        .rect();
    for rect in &token_labels {
        assert!(
            (rect.left() - work_email_label.left()).abs() <= 1.0,
            "Token label left {} vs Work email left {}",
            rect.left(),
            work_email_label.left()
        );
    }
    let token_fields: Vec<egui::Rect> = h
        .get_all_by_role_and_label(egui::Role::PasswordInput, "Token")
        .map(|n| n.rect())
        .collect();
    let api_token_field = h
        .get_by_role_and_label(egui::Role::PasswordInput, "API token")
        .rect();
    for rect in &token_fields {
        assert!(
            (rect.left() - api_token_field.left()).abs() <= 1.0,
            "Token field left {} vs API token field left {}",
            rect.left(),
            api_token_field.left()
        );
    }

    let prw_narrow = Fake::new(signed_out());
    let layout = fresh("accounts-narrow-520.json");
    let mut narrow =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(520.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw_narrow)));
    narrow.run_steps(3);
    narrow.get_by_label("Settings").click();
    narrow.run_steps(4);
    narrow
        .get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    narrow.run_steps(4);
    let label_r = narrow
        .get_by_role_and_label(egui::Role::Label, "Token")
        .rect();
    let field_r = narrow
        .get_by_role_and_label(egui::Role::PasswordInput, "Token")
        .rect();
    assert!(
        !label_r.intersects(field_r),
        "520 px Token label {label_r:?} must not overlap field {field_r:?}"
    );
}

#[test]
fn reviews_empty_limit_fields_show_no_limit_hint() {
    let prw = Fake::new(world());
    let sets = Arc::clone(&prw.sets);
    let mut h = harness("reviews-limit-hint.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);
    h.get_by_role_and_label(egui::Role::Button, "Reviews")
        .click();
    h.run_steps(4);
    let field = h.get_by_role_and_label(egui::Role::TextInput, "Auto reviews per day");
    field.scroll_to_me();
    h.run_steps(4);
    let count_hints = |h: &Harness<'static, App>| {
        fn walk(shape: &egui::Shape, count: &mut usize) {
            match shape {
                egui::Shape::Text(t) if t.galley.text() == "no limit" => *count += 1,
                egui::Shape::Vec(list) => list.iter().for_each(|s| walk(s, count)),
                _ => {}
            }
        }
        let mut count = 0;
        for clipped in &h.output().shapes {
            walk(&clipped.shape, &mut count);
        }
        count
    };
    assert_eq!(count_hints(&h), 1);

    let field = h.get_by_role_and_label(egui::Role::TextInput, "Auto reviews per day");
    field.click();
    field.type_text("5");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(
        *sets.lock().unwrap(),
        vec![("auto_review.max_per_day".to_string(), "5".to_string())]
    );

    let lines = h.get_by_role_and_label(egui::Role::TextInput, "Auto review up to (lines)");
    lines.click();
    h.run_steps(2);
    h.key_press(Key::End);
    for _ in 0..4 {
        h.key_press(Key::Backspace);
    }
    h.run_steps(2);
    assert_eq!(count_hints(&h), 2);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(
        *sets.lock().unwrap(),
        vec![
            ("auto_review.max_per_day".to_string(), "5".to_string()),
            ("auto_review.max_lines".to_string(), String::new()),
        ]
    );
}

fn window_of_a_700_modal() -> f32 {
    use prw_ui::theme::{DIALOG_PAD, MODAL_EDGE, SETTINGS_NARROW};
    SETTINGS_NARROW + 2.0 * (MODAL_EDGE + f32::from(DIALOG_PAD))
}

#[test]
fn narrow_gear_opens_section_list_not_page() {
    let just_under_700_window = window_of_a_700_modal() - 1.0;
    for width in [520.0_f32, 680.0, just_under_700_window] {
        let mut h = harness_wide(
            &format!("narrow-list-{width}.json"),
            Fake::new(world()),
            width,
        );
        h.get_by_label("Settings").click();
        h.run_steps(4);

        for &section in Section::visible() {
            assert!(
                h.get_all_by_role_and_label(egui::Role::Button, section.label())
                    .next()
                    .is_some(),
                "width {width}: narrow list must show button for {}",
                section.label()
            );
            h.get_by_label(section.about());
        }
        assert!(
            h.query_by_label("Undo last save").is_none(),
            "width {width}: narrow list must not render section page"
        );
        assert!(
            h.query_by_label("Appearance").is_none(),
            "width {width}: narrow list must not render General fields"
        );
        h.get_by_label("Uninstall PR Watch");
    }
}

#[test]
fn narrow_clicking_section_opens_it_and_back_returns_to_list() {
    for width in [520.0_f32, 680.0] {
        let mut h = harness_wide(
            &format!("narrow-roundtrip-{width}.json"),
            Fake::new(world()),
            width,
        );
        h.get_by_label("Settings").click();
        h.run_steps(4);

        h.get_all_by_role_and_label(egui::Role::Button, "Reviews")
            .last()
            .expect("Reviews row in Settings")
            .click();
        h.run_steps(4);

        h.get_by_label(Section::Reviews.about());
        h.get_by_label("Undo last save");
        assert!(
            h.query_by_label(Section::General.about()).is_none(),
            "width {width}: section view must hide list rows"
        );
        assert!(
            h.query_by_role_and_label(egui::Role::Button, "Accounts")
                .is_none(),
            "width {width}: section view must not show sidebar"
        );
        h.get_by_role_and_label(egui::Role::Link, "\u{2039} Settings")
            .click();
        h.run_steps(4);

        for &section in Section::visible() {
            assert!(
                h.get_all_by_role_and_label(egui::Role::Button, section.label())
                    .next()
                    .is_some(),
                "width {width}: back link must restore {}",
                section.label()
            );
            h.get_by_label(section.about());
        }
        assert!(
            h.query_by_label("Undo last save").is_none(),
            "width {width}: back link must return to section list"
        );
    }
}

#[test]
fn narrow_open_setting_opens_section_directly_with_its_open_fold_and_back() {
    let mut h = harness_wide("narrow-open-setting.json", Fake::new(world()), 520.0);
    h.state_mut()
        .state
        .folds
        .keep(&prw_window::folds::Folds::advanced("general"), true);
    h.state_mut().open_setting(Section::General);
    h.run_steps(4);

    assert!(h.state().on_screen(Pane::Settings));
    assert_eq!(h.state().state.settings.section, Section::General);
    h.get_by_label("Keep logs for");
    h.get_by_label("Undo last save");
    assert!(
        h.query_by_label(Section::Reviews.about()).is_none(),
        "opening a setting must open the section directly, not the list"
    );
    h.get_by_role_and_label(egui::Role::Link, "\u{2039} Settings")
        .click();
    h.run_steps(4);

    for &section in Section::visible() {
        assert!(
            h.get_all_by_role_and_label(egui::Role::Button, section.label())
                .next()
                .is_some(),
            "back link must restore {}",
            section.label()
        );
        h.get_by_label(section.about());
    }
    assert!(h.query_by_label("Undo last save").is_none());
}

#[test]
fn wide_and_700_exact_keep_sidebar_and_page() {
    let exact_700_window = window_of_a_700_modal();
    for width in [exact_700_window, 1200.0] {
        let mut h = harness_wide(&format!("wide-{width}.json"), Fake::new(world()), width);
        h.get_by_label("Settings").click();
        h.run_steps(4);

        h.get_by_role_and_label(egui::Role::Button, "Accounts");
        h.get_by_label("Uninstall PR Watch");
        h.get_by_label("Undo last save");
        h.get_by_label(Section::General.about());
        assert!(
            h.query_by_label(Section::Accounts.about()).is_none(),
            "width {width}: >= 700 modal must show sidebar, not narrow list with every about"
        );
        assert!(
            h.query_by_role_and_label(egui::Role::Link, "\u{2039} Settings")
                .is_none(),
            "width {width}: >= 700 modal must not show narrow back link"
        );
        h.get_by_role_and_label(egui::Role::Button, "Accounts")
            .click();
        h.run_steps(4);
        h.get_by_label(Section::Accounts.about());
    }
}

#[test]
fn narrow_list_and_section_header_have_no_collisions() {
    let mut h = harness_wide("narrow-collisions.json", Fake::new(world()), 520.0);
    h.get_by_label("Settings").click();
    h.run_steps(4);

    let frame = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(520.0, 900.0));
    prw_ui::collision::assert_no_collisions(&h.ctx, &h.output().shapes, frame);

    h.get_all_by_role_and_label(egui::Role::Button, "Reviews")
        .last()
        .expect("Reviews row in Settings")
        .click();
    h.run_steps(4);

    let back = h
        .get_by_role_and_label(egui::Role::Link, "\u{2039} Settings")
        .rect();
    let title = h.get_by_role_and_label(egui::Role::Label, "Reviews").rect();
    let about = h.get_by_label(Section::Reviews.about()).rect();
    assert!(
        !back.intersects(title),
        "back {back:?} overlaps title {title:?}"
    );
    assert!(
        !back.intersects(about),
        "back {back:?} overlaps about {about:?}"
    );
    assert!(
        !title.intersects(about),
        "title {title:?} overlaps about {about:?}"
    );
    assert!(frame.contains_rect(back));
    assert!(frame.contains_rect(title));
}

#[test]
fn clicking_a_checkbox_setting_label_flips_it_and_clicking_its_info_icon_does_not() {
    let prw = Fake::new(world());
    let sets = Arc::clone(&prw.sets);
    let mut h = harness("checkbox-label-click.json", prw);
    h.get_by_label("Settings").click();
    h.run_steps(4);

    h.get_by_label("More about Notifications").click();
    h.run_steps(4);
    assert!(
        sets.lock().unwrap().is_empty(),
        "clicking info icon must not flip the checkbox"
    );

    h.get_by_role_and_label(egui::Role::Label, "Notifications")
        .click();
    h.run_steps(4);
    assert_eq!(
        *sets.lock().unwrap(),
        vec![("notifications.on".to_string(), "false".to_string())]
    );
}

#[test]
fn general_settings_uses_info_icons_not_typed_i_and_shows_hover_text() {
    let mut h = harness("settings-info-icons.json", Fake::new(world()));
    h.get_by_label("Settings").click();
    h.run_steps(4);

    assert_eq!(
        h.query_all_by_label("(i)").count(),
        0,
        "Settings must render no typed (i) labels"
    );

    let fields: Fields = serde_json::from_str(include_str!("worlds/settings-fields.json"))
        .expect("valid settings fields world fixture");
    for setting in fields.section("general") {
        if setting.advanced || !setting.fold.is_empty() {
            continue;
        }
        let icon_label = format!("More about {}", setting.name);
        if setting.more.is_empty() {
            assert!(
                h.query_by_label(&icon_label).is_none(),
                "row without more must have no info icon: {}",
                setting.name
            );
        } else {
            assert!(
                h.query_by_label(&icon_label).is_some(),
                "row with more must show info icon: {icon_label}"
            );
        }
    }

    h.get_by_label("More about Reduce animations");

    h.get_by_label("More about Notifications").hover();
    h.run_steps(4);
    h.get_by_label("Off: only a critical error still notifies.");
}

#[test]
fn every_settings_section_uses_checkboxes_with_no_switches_or_typed_info() {
    let fields: Fields = serde_json::from_str(include_str!("worlds/settings-fields.json"))
        .expect("valid settings fields world fixture");
    let mut h = harness_wide("settings-all-checkboxes.json", Fake::new(world()), 1200.0);
    h.get_by_label("Settings").click();
    h.run_steps(4);

    let accounts = world();
    let agy_in = accounts
        .provider
        .agy
        .as_ref()
        .is_some_and(|a| !a.signed_out());
    let both_providers = !accounts.provider.claude.signed_out() && agy_in;

    for &section in Section::visible() {
        h.state_mut().state.open_setting(section);
        if let Some(key) = section.table_key() {
            h.state_mut()
                .state
                .folds
                .keep(&prw_window::folds::Folds::advanced(key), true);
            for setting in fields.section(key) {
                if !setting.fold.is_empty() {
                    h.state_mut()
                        .state
                        .folds
                        .keep(&prw_window::folds::Folds::named(key, &setting.fold), true);
                }
            }
        }
        h.run_steps(6);

        assert_eq!(
            h.query_all_by_role(egui::Role::Switch).count(),
            0,
            "{}: Settings must have no Role::Switch controls",
            section.label()
        );
        assert_eq!(
            h.query_all_by_label("(i)").count(),
            0,
            "{}: Settings must have no typed (i) labels",
            section.label()
        );
        let pane = h
            .state()
            .pane_rect(Pane::Settings)
            .expect("the Settings pane is shown");
        let pane_to_its_last_row =
            egui::Rect::from_x_y_ranges(pane.x_range(), pane.top()..=f32::INFINITY);
        for node in h.query_all_by_role(egui::Role::CheckBox) {
            let rect = node.rect();
            if !pane_to_its_last_row.contains(rect.center()) {
                continue;
            }
            assert!(
                rect.width() < prw_ui::widgets::SWITCH_WIDTH,
                "{}: CheckBox {:?} has switch width {} (expected < {})",
                section.label(),
                node.accesskit_node().label(),
                rect.width(),
                prw_ui::widgets::SWITCH_WIDTH
            );
        }

        if let Some(key) = section.table_key() {
            for setting in fields.section(key) {
                let several = setting.parts.len() > 1;
                for part in &setting.parts {
                    if part.kind != prw_window::fields::FieldKind::Switch {
                        continue;
                    }
                    if !both_providers && part.key == "sessions.usage_fallback" {
                        continue;
                    }
                    if !agy_in && part.key == "sessions.agy_use_credits" {
                        continue;
                    }
                    let access = if several && !part.label.is_empty() {
                        format!("{}, {}", setting.name, part.label)
                    } else {
                        setting.name.clone()
                    };
                    let node = h.get_by_role_and_label(egui::Role::CheckBox, &access);
                    assert!(
                        node.rect().width() < prw_ui::widgets::SWITCH_WIDTH,
                        "{}: {access} must be a checkbox",
                        section.label()
                    );
                }
            }
        }

        if section == Section::ReposRules {
            for (tab, _) in prw_window::settings::ReposTab::ALL {
                h.state_mut().state.settings.repos_tab = tab;
                h.run_steps(4);
                assert_eq!(h.query_all_by_role(egui::Role::Switch).count(), 0);
                assert_eq!(h.query_all_by_label("(i)").count(), 0);
            }
        }
    }
}

#[test]
fn switching_settings_sections_and_repos_tabs_keeps_scroll_separate() {
    use prw_window::settings::ReposTab;

    let mut h = harness_wide("settings-scroll-separate.json", Fake::new(world()), 1200.0);
    h.set_size(egui::vec2(1200.0, 380.0));
    h.get_by_label("Settings").click();
    h.run_steps(6);

    h.state_mut().state.open_setting(Section::Accounts);
    h.run_steps(4);
    let heading_y = |h: &Harness<'static, App>, label: &str| {
        h.get_by_role_and_label(egui::Role::Label, label)
            .rect()
            .top()
    };
    let accounts_top = heading_y(&h, Section::Accounts.label());
    let pane = h
        .state()
        .pane_rect(Pane::Settings)
        .expect("Settings pane rect");
    let page_point = egui::pos2(pane.right() - 120.0, pane.center().y);
    crate::common::wheel(&mut h, page_point, -300.0);
    let accounts_scrolled = heading_y(&h, Section::Accounts.label());
    assert!(
        accounts_scrolled < accounts_top - 40.0,
        "Accounts section should scroll down: before={accounts_top}, after={accounts_scrolled}"
    );

    h.state_mut().state.open_setting(Section::General);
    h.run_steps(4);
    let general_top = heading_y(&h, Section::General.label());
    assert!(
        (general_top - accounts_top).abs() <= 1.0,
        "General section must start at top: general={general_top}, top={accounts_top}"
    );

    h.state_mut().state.open_setting(Section::ReposRules);
    h.state_mut().state.settings.repos_tab = ReposTab::Repos;
    h.run_steps(6);
    let repos_top = heading_y(&h, Section::ReposRules.label());
    crate::common::wheel(&mut h, page_point, -300.0);
    let repos_scrolled = heading_y(&h, Section::ReposRules.label());
    assert!(
        repos_scrolled < repos_top - 40.0,
        "Repos sub-tab should scroll down: before={repos_top}, after={repos_scrolled}"
    );

    h.state_mut().state.settings.repos_tab = ReposTab::Rules;
    h.run_steps(4);
    let rules_top = heading_y(&h, Section::ReposRules.label());
    assert!(
        (rules_top - repos_top).abs() <= 1.0,
        "Rules sub-tab must start at top: rules={rules_top}, top={repos_top}"
    );
}
