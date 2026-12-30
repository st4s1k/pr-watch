use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use eframe::egui;
use egui_kittest::kittest::Queryable;
use prw_answers::accounts::Accounts;
use prw_answers::myprs::{Band, Card, MyPrs};
use prw_answers::slack::{MentionsAnswer, SlackAccount, SlackMention, SlackPkce, SlackThread};
use prw_types::PrNumber;
use prw_window::app::App;
use prw_window::mainview::MainView;
use prw_window::pane::Pane;
use prw_window::prw::Prw;
use prw_window::settings::Section;

use crate::common::fresh;

fn answer<T: Send + 'static>(value: T) -> Receiver<T> {
    let (tx, rx) = mpsc::sync_channel(1);
    tx.send(value).unwrap();
    rx
}

struct SlackPrw {
    accounts: Accounts,
    mentions: MentionsAnswer,
    my_prs: MyPrs,
    tested: Arc<Mutex<Vec<String>>>,
    saved: Arc<Mutex<Vec<String>>>,
    marked_read: Arc<Mutex<Vec<(String, String)>>>,
    set_settings: Arc<Mutex<Vec<(String, String)>>>,
    pkce_url: String,
}

impl Prw for SlackPrw {
    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        answer(Ok(self.accounts.clone()))
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        answer(Ok(self.my_prs.clone()))
    }

    fn mentions(&self) -> Receiver<Result<MentionsAnswer, String>> {
        answer(Ok(self.mentions.clone()))
    }

    fn set_setting(&self, key: String, value: String) -> Receiver<Result<String, String>> {
        self.set_settings.lock().unwrap().push((key, value));
        answer(Ok("Saved.".into()))
    }

    fn test_slack(&self, token: String) -> Receiver<Result<String, String>> {
        self.tested.lock().unwrap().push(token);
        answer(Ok("Connected as alex in Example Team".into()))
    }

    fn save_slack_token(&self, token: String) -> Receiver<Result<String, String>> {
        self.saved.lock().unwrap().push(token);
        answer(Ok("Saved in Keychain.".into()))
    }

    fn start_slack_pkce(&self, _client_id: String) -> Receiver<Result<String, String>> {
        answer(Ok(self.pkce_url.clone()))
    }

    fn mark_slack_read(
        &self,
        channel: String,
        upto_ts: String,
    ) -> Receiver<Result<String, String>> {
        self.marked_read.lock().unwrap().push((channel, upto_ts));
        answer(Ok("Marked read.".into()))
    }
}

fn harness(name: &str, prw: SlackPrw) -> egui_kittest::Harness<'static, App> {
    let layout = fresh(name);
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(1400.0, 900.0))
        .with_accessibility_check(true)
        .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    h.run_steps(3);
    h
}

#[test]
fn accounts_slack_paste_and_check_actions_reach_prw() {
    let tested = Arc::new(Mutex::new(Vec::new()));
    let saved = Arc::new(Mutex::new(Vec::new()));
    let prw = SlackPrw {
        accounts: Accounts {
            slack: SlackAccount {
                on: false,
                channels: vec!["build".into()],
                interval: 300,
                ..Default::default()
            },
            ..Default::default()
        },
        mentions: MentionsAnswer::default(),
        my_prs: MyPrs::default(),
        tested: Arc::clone(&tested),
        saved: Arc::clone(&saved),
        marked_read: Arc::new(Mutex::new(Vec::new())),
        set_settings: Arc::new(Mutex::new(Vec::new())),
        pkce_url: String::new(),
    };
    let mut h = harness("slack-accounts.json", prw);
    h.state_mut().open_setting(Section::Accounts);
    h.run_steps(4);

    assert!(h.query_by_label("Sign in to Slack").is_some());
    h.get_by_label("Or paste a token").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Or paste a token").click();
    h.run_steps(2);

    h.state_mut().state.settings.slack.token = "xoxp-test-paste".into();
    h.run_steps(2);
    h.get_by_label("Check Slack access").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Check Slack access").click();
    h.run_steps(3);
    assert_eq!(tested.lock().unwrap().as_slice(), ["xoxp-test-paste"]);

    h.state_mut().state.settings.slack.token = "xoxp-test-save".into();
    h.run_steps(2);
    let save_buttons: Vec<_> = h.query_all_by_label("Save").collect();
    save_buttons
        .into_iter()
        .last()
        .expect("Slack Save button")
        .scroll_to_me();
    h.run_steps(2);
    let save_buttons: Vec<_> = h.query_all_by_label("Save").collect();
    save_buttons
        .into_iter()
        .last()
        .expect("Slack Save button")
        .click();
    h.run_steps(3);
    assert_eq!(saved.lock().unwrap().as_slice(), ["xoxp-test-save"]);
}

#[test]
fn mentions_view_lists_unread_and_opening_marks_read() {
    let marked = Arc::new(Mutex::new(Vec::new()));
    let prw = SlackPrw {
        accounts: Accounts::default(),
        mentions: MentionsAnswer {
            enabled: true,
            unread: 1,
            items: vec![SlackMention {
                channel: "C0TEST01".into(),
                channel_name: "build".into(),
                channel_kind: "public".into(),
                ts: "1766300010.000000".into(),
                user: "sam".into(),
                text: "hey alex please check build failure".into(),
                link: "https://example.slack.com/archives/C0TEST01/p1766300010000000".into(),
                mention: true,
                unread: true,
                at: 1_766_300_010,
            }],
        },
        my_prs: MyPrs::default(),
        tested: Arc::new(Mutex::new(Vec::new())),
        saved: Arc::new(Mutex::new(Vec::new())),
        marked_read: Arc::clone(&marked),
        set_settings: Arc::new(Mutex::new(Vec::new())),
        pkce_url: String::new(),
    };
    let mut h = harness("slack-mentions.json", prw);
    h.state_mut().set_view(MainView::Mentions);
    h.run_steps(4);

    assert!(h.query_by_label("#build").is_some());
    assert!(h.query_by_label("1 unread").is_some());
    h.get_by_label("Mark read").click();
    h.run_steps(3);
    assert_eq!(
        marked.lock().unwrap().as_slice(),
        [("C0TEST01".to_string(), "1766300010.000000".to_string())]
    );
}

#[test]
fn pr_detail_shows_linked_slack_threads() {
    let prw = SlackPrw {
        accounts: Accounts::default(),
        mentions: MentionsAnswer::default(),
        my_prs: MyPrs {
            band: Band {
                count: 1,
                cards: vec![Card {
                    key: "shop#42".into(),
                    repo: "shop".into(),
                    number: PrNumber::new(42),
                    title: "Fix checkout race".into(),
                    url: "https://github.com/acme/shop/pull/42".into(),
                    slack_threads: vec![SlackThread {
                        channel: "C0TEST01".into(),
                        channel_name: "releases".into(),
                        ts: "1766300010.000000".into(),
                        thread: "1766300010.000000".into(),
                        user: "sam".into(),
                        text: "waiting on checkout fix before release".into(),
                        replies: 2,
                        link: "https://example.slack.com/archives/C0TEST01/p1766300010000000"
                            .into(),
                        at: 1_766_300_010,
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        },
        tested: Arc::new(Mutex::new(Vec::new())),
        saved: Arc::new(Mutex::new(Vec::new())),
        marked_read: Arc::new(Mutex::new(Vec::new())),
        set_settings: Arc::new(Mutex::new(Vec::new())),
        pkce_url: String::new(),
    };
    let mut h = harness("slack-pr-detail.json", prw);
    h.state_mut().set_view(MainView::MyPrs);
    h.state_mut().state.selected = Some("shop#42".into());
    h.state_mut().focus_pane(Pane::Detail);
    h.run_steps(4);

    assert!(h.query_by_label("Slack threads").is_some());
    assert!(h.query_by_label("#releases").is_some());
    assert!(h.query_by_label("2 replies").is_some());
}

#[test]
fn accounts_slack_clears_channels_and_pkce_polls_honestly() {
    let set_settings = Arc::new(Mutex::new(Vec::new()));
    let pkce_url = "https://slack.com/oauth/v2/authorize?state=teststate".to_string();
    let prw = SlackPrw {
        accounts: Accounts {
            slack: SlackAccount {
                on: true,
                channels: vec!["build".into()],
                interval: 300,
                client_id: "1234.5678".into(),
                pkce: SlackPkce {
                    running: true,
                    url: pkce_url.clone(),
                    error: String::new(),
                },
                ..Default::default()
            },
            ..Default::default()
        },
        mentions: MentionsAnswer::default(),
        my_prs: MyPrs::default(),
        tested: Arc::new(Mutex::new(Vec::new())),
        saved: Arc::new(Mutex::new(Vec::new())),
        marked_read: Arc::new(Mutex::new(Vec::new())),
        set_settings: Arc::clone(&set_settings),
        pkce_url: pkce_url.clone(),
    };
    let mut h = harness("slack-pkce-channels.json", prw);
    h.state_mut().open_setting(Section::Accounts);
    h.run_steps(4);

    assert!(h.state().state.settings.sign_in_running());

    h.get_by_label("Watched channels").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Watched channels").click();
    h.run_steps(2);
    h.state_mut()
        .state
        .settings
        .drafts
        .insert("slack.channels".into(), String::new());
    h.get_by_label("Client ID").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Client ID").click();
    h.run_steps(3);
    assert!(
        set_settings
            .lock()
            .unwrap()
            .iter()
            .any(|(k, v)| k == "slack.channels" && v.is_empty()),
        "{:?}",
        set_settings.lock().unwrap()
    );

    let start_prw = SlackPrw {
        accounts: Accounts {
            slack: SlackAccount {
                on: false,
                client_id: "1234.5678".into(),
                ..Default::default()
            },
            ..Default::default()
        },
        mentions: MentionsAnswer::default(),
        my_prs: MyPrs::default(),
        tested: Arc::new(Mutex::new(Vec::new())),
        saved: Arc::new(Mutex::new(Vec::new())),
        marked_read: Arc::new(Mutex::new(Vec::new())),
        set_settings: Arc::new(Mutex::new(Vec::new())),
        pkce_url: pkce_url.clone(),
    };
    let mut h2 = harness("slack-pkce-start.json", start_prw);
    h2.state_mut().open_setting(Section::Accounts);
    h2.run_steps(4);
    h2.get_by_label("Sign in to Slack").scroll_to_me();
    h2.run_steps(2);
    h2.get_by_label("Sign in to Slack").click();
    h2.run_steps(3);
    assert!(
        h2.state().state.settings.slack.result.is_none(),
        "must not claim browser opened or dump OAuth URL in status text: {:?}",
        h2.state().state.settings.slack.result
    );
}

#[test]
fn mentions_open_in_slack_link_marks_read() {
    let marked = Arc::new(Mutex::new(Vec::new()));
    let prw = SlackPrw {
        accounts: Accounts::default(),
        mentions: MentionsAnswer {
            enabled: true,
            unread: 1,
            items: vec![SlackMention {
                channel: "C0TEST01".into(),
                channel_name: "build".into(),
                channel_kind: "public".into(),
                ts: "1766300010.000000".into(),
                user: "sam".into(),
                text: "check this failure".into(),
                link: "https://example.slack.com/archives/C0TEST01/p1766300010000000".into(),
                mention: true,
                unread: true,
                at: 1_766_300_010,
            }],
        },
        my_prs: MyPrs::default(),
        tested: Arc::new(Mutex::new(Vec::new())),
        saved: Arc::new(Mutex::new(Vec::new())),
        marked_read: Arc::clone(&marked),
        set_settings: Arc::new(Mutex::new(Vec::new())),
        pkce_url: String::new(),
    };
    let mut h = harness("slack-mentions-link.json", prw);
    h.state_mut().set_view(MainView::Mentions);
    h.run_steps(4);

    h.get_by_label("Open in Slack ↗").click();
    h.run_steps(3);
    assert_eq!(
        marked.lock().unwrap().as_slice(),
        [("C0TEST01".to_string(), "1766300010.000000".to_string())]
    );
}

#[test]
fn accounts_slack_interval_shows_time_presets() {
    let set_settings = Arc::new(Mutex::new(Vec::new()));
    let prw = SlackPrw {
        accounts: Accounts {
            slack: SlackAccount {
                on: true,
                channels: vec!["build".into()],
                interval: 300,
                ..Default::default()
            },
            ..Default::default()
        },
        mentions: MentionsAnswer::default(),
        my_prs: MyPrs::default(),
        tested: Arc::new(Mutex::new(Vec::new())),
        saved: Arc::new(Mutex::new(Vec::new())),
        marked_read: Arc::new(Mutex::new(Vec::new())),
        set_settings: Arc::clone(&set_settings),
        pkce_url: String::new(),
    };
    let mut h = harness("slack-interval-preset.json", prw);
    h.state_mut().open_setting(Section::Accounts);
    h.run_steps(4);

    let picker = h
        .query_all_by_label("Read Slack every")
        .last()
        .expect("Read Slack every dropdown");
    picker.scroll_to_me();
    h.run_steps(2);
    let picker = h
        .query_all_by_label("Read Slack every")
        .last()
        .expect("Read Slack every dropdown");
    assert_eq!(picker.value().as_deref(), Some("5 min"));
    picker.click();
    h.run_steps(2);

    assert!(h.query_by_label("1 min").is_some());
    assert!(h.query_by_label("15 min").is_some());
    assert!(h.query_by_label("1 h").is_some());
    h.get_by_label("15 min").click();
    h.run_steps(3);
    assert_eq!(
        set_settings.lock().unwrap().as_slice(),
        [("slack.interval".to_string(), "900".to_string())]
    );
}

#[test]
fn mentions_refreshes_on_db_change_and_enabling_slack() {
    struct LiveMentionsPrw {
        mentions: Arc<Mutex<MentionsAnswer>>,
        changes: Mutex<Option<Receiver<()>>>,
    }
    impl Prw for LiveMentionsPrw {
        fn mentions(&self) -> Receiver<Result<MentionsAnswer, String>> {
            answer(Ok(self.mentions.lock().unwrap().clone()))
        }
        fn changes(&self) -> Option<Receiver<()>> {
            self.changes.lock().unwrap().take()
        }
    }

    let mentions = Arc::new(Mutex::new(MentionsAnswer::default()));
    let (tx, rx) = mpsc::sync_channel(4);
    let prw = LiveMentionsPrw {
        mentions: Arc::clone(&mentions),
        changes: Mutex::new(Some(rx)),
    };
    let layout = fresh("slack-live-changes.json");
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(1400.0, 900.0))
        .with_accessibility_check(true)
        .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    h.run_steps(4);
    assert!(!h.state().state.mentions.enabled());

    *mentions.lock().unwrap() = MentionsAnswer {
        enabled: true,
        unread: 2,
        items: Vec::new(),
    };
    tx.send(()).unwrap();
    h.run_steps(4);

    assert!(h.state().state.mentions.enabled());
    assert_eq!(h.state().state.mentions.unread(), 2);
}
