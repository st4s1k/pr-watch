use crate::common;
use common::watching::fields_world;
use eframe::egui::{self, Key, Role, Shape};
use egui_kittest::kittest::{NodeT, Queryable};
use prw_answers::accounts::{SignIn, SignInPrompt};
use prw_ui::theme;
use prw_window::chatbox::ChatBox;
use prw_window::chatchips::Chips;
use prw_window::chatinput::{AddText, ChatInput};
use prw_window::chatmessage::MessageGo;
use prw_window::chatpane::ChatGo;
use prw_window::chatround::{RoundCard, RoundItem, RoundState, RoundView};
use prw_window::chatstate::ChatState;
use prw_window::chattabview::ChatTabView;
use prw_window::folds::Folds;
use prw_window::framelayout::ChatTabSide;
use prw_window::keys::TabNames;
use prw_window::keysettings::KeysSection;
use prw_window::prw::Prw;
use prw_window::settings::{Section, Settings, SettingsAsk, SettingsState};
use prw_window::signinbox::SignInBox;
use prw_window::tokenrow::GithubTokens;
use prw_window::usage::{UsageKey, UsageLimits, UsageState};
use prw_window::usagegate::UsageGate;
use prw_window::welcome::{Go as WelcomeGo, MissingRow, Shown, Welcome, WelcomePane, WelcomeState};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};

struct FailPrw {
    welcome: Result<Welcome, String>,
    keys: Result<BTreeMap<String, String>, String>,
}

impl Prw for FailPrw {
    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        let (tx, rx) = mpsc::sync_channel(1);
        let _ = tx.send(self.welcome.clone());
        rx
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        let (tx, rx) = mpsc::sync_channel(1);
        let _ = tx.send(self.keys.clone());
        rx
    }
}

#[test]
fn round_view_submits_another_on_enter_disables_while_acting_and_uses_box_button() {
    let card = RoundCard {
        open: true,
        at: String::new(),
        items: vec![
            RoundItem {
                n: 0,
                text: "Keep retries?".into(),
                recommended: "Yes".into(),
                said: "Accepted: Yes".into(),
                ..Default::default()
            },
            RoundItem {
                n: 1,
                text: "Cap size?".into(),
                recommended: "16 MiB".into(),
                ..Default::default()
            },
        ],
    };

    let sent = Rc::new(RefCell::new(Vec::<MessageGo>::new()));
    let sent_in = Rc::clone(&sent);
    let card_ready = card.clone();
    let mut ready_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(560.0, 320.0))
        .build_ui(move |ui| {
            if let Some(go) = (RoundView {
                card: &card_ready,
                key: "API-1",
                time: "10:00",
                state: RoundState::Ready,
            })
            .show(ui)
            {
                sent_in.borrow_mut().push(go);
            }
        });
    ready_h.run_steps(3);
    let accept_rect = ready_h.get_by_role_and_label(Role::Button, "Accept").rect();
    let has_box_edge = ready_h.output().shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            Shape::Rect(rect)
                if rect.stroke.color == theme::SPRING_NIGHT.raised_edge
                    && rect.rect.intersects(accept_rect)
        )
    });
    assert!(
        has_box_edge,
        "RoundView Accept must use controls::box_button with raised_edge stroke"
    );

    let input = ready_h.get_by_label("Or type another answer\u{2026}");
    input.focus();
    input.type_text("32 MiB");
    ready_h.key_press(Key::Enter);
    ready_h.run_steps(3);
    assert!(
        !sent.borrow().is_empty(),
        "Enter in another input must submit when ready"
    );

    let mut acting_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(560.0, 320.0))
        .build_ui(move |ui| {
            let _ = RoundView {
                card: &card,
                key: "API-1",
                time: "10:00",
                state: RoundState::Acting,
            }
            .show(ui);
        });
    acting_h.run_steps(3);
    assert!(acting_h
        .get_by_role_and_label(Role::Button, "Accept")
        .accesskit_node()
        .is_disabled());
    assert!(acting_h
        .get_by_role_and_label(Role::Link, "Undo")
        .accesskit_node()
        .is_disabled());

    let single = RoundCard {
        open: true,
        at: String::new(),
        items: vec![RoundItem {
            n: 0,
            text: "Keep retries?".into(),
            recommended: "Yes".into(),
            ..Default::default()
        }],
    };
    let mut single_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(560.0, 260.0))
        .build_ui(move |ui| {
            let _ = RoundView {
                card: &single,
                key: "API-1",
                time: "10:00",
                state: RoundState::Acting,
            }
            .show(ui);
        });
    single_h.run_steps(3);
    assert!(single_h
        .get_by_role_and_label(Role::Button, "Accept recommended")
        .accesskit_node()
        .is_disabled());
}

#[test]
fn chat_box_adding_cancels_on_escape() {
    let input = ChatInput {
        adding: Some(AddText {
            name: "note".into(),
            text: "draft body".into(),
        }),
        ..ChatInput::default()
    };
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(480.0, 340.0))
        .build_ui_state(
            |ui, input: &mut ChatInput| {
                let _ = ChatBox {
                    id: ChatBox::id(1),
                    input,
                    off: "",
                    busy: false,
                    model: None,
                    working: false,
                    picking: false,
                    pane_height: 340.0,
                }
                .show(ui);
            },
            input,
        );
    harness.run_steps(3);
    harness.get_by_label("Add a text");
    harness.key_press(Key::Escape);
    harness.run_steps(3);
    assert!(
        harness.state().adding.is_none(),
        "Escape must cancel the Add a text panel"
    );
}

#[test]
fn settings_search_clears_on_escape_and_cross_and_counts_accounts_and_shortcuts() {
    let mut state = SettingsState::default();
    state.fields.answer = Some(fields_world().into());
    state.find = "interval".into();
    let mut folds = Folds::default();
    let asks = Rc::new(RefCell::new(Vec::<SettingsAsk>::new()));
    let asks_in = Rc::clone(&asks);

    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(960.0, 620.0))
        .build_ui_state(
            move |ui, state: &mut SettingsState| {
                let out = Settings {
                    state,
                    folds: &mut folds,
                    tabs: TabNames::default(),
                    chat_tabs: ChatTabSide::Top,
                }
                .ui(ui);
                asks_in.borrow_mut().extend(out);
            },
            state,
        );
    harness.run_steps(3);
    harness.get_by_label("Accounts \u{b7} 0");
    harness.get_by_label("Shortcuts \u{b7} 0");

    harness.state_mut().find = "github".into();
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Accounts \u{b7} 0").is_none(),
        "searching github must find hits in Accounts"
    );
    harness.get_by_label_contains("Accounts \u{b7} ");

    harness.state_mut().find = "Check now".into();
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Shortcuts \u{b7} 0").is_none(),
        "searching Check now must find hits in Shortcuts"
    );
    harness.get_by_label_contains("Shortcuts \u{b7} ");

    asks.borrow_mut().clear();
    harness
        .get_by_role_and_label(Role::Button, "Clear search")
        .click();
    harness.run_steps(2);
    assert!(
        asks.borrow()
            .iter()
            .any(|ask| matches!(ask, SettingsAsk::Find(value) if value.is_empty())),
        "clicking Clear search must emit empty Find"
    );

    asks.borrow_mut().clear();
    let search = harness.get_by_role_and_label(Role::SearchInput, "Search settings");
    search.focus();
    harness.run_steps(2);
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert!(
        asks.borrow()
            .iter()
            .any(|ask| matches!(ask, SettingsAsk::Find(value) if value.is_empty())),
        "pressing Escape in focused Search settings must clear search"
    );
}

#[test]
fn welcome_and_keys_and_chat_error_states_offer_retry() {
    let fail = FailPrw {
        welcome: Err("Welcome backend down".into()),
        keys: Err("Keys table unreadable".into()),
    };
    let mut welcome_state = WelcomeState::new();
    welcome_state.read(&fail);
    let _ = welcome_state.poll();
    let mut tokens = GithubTokens::default();
    let welcome_go = Rc::new(RefCell::new(Vec::<WelcomeGo>::new()));
    let welcome_go_in = Rc::clone(&welcome_go);
    let mut welcome_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(520.0, 320.0))
        .build_ui(move |ui| {
            if let Some(go) = (WelcomePane {
                state: &welcome_state,
                tokens: &mut tokens,
            })
            .ui(ui)
            {
                welcome_go_in.borrow_mut().push(go);
            }
        });
    welcome_h.run_steps(3);
    welcome_h.get_by_label("Welcome backend down");
    assert!(
        welcome_h
            .query_by_label("Looking at what is missing\u{2026}")
            .is_none(),
        "failed Welcome must not also show Looking at what is missing"
    );
    welcome_h
        .get_by_role_and_label(Role::Button, "Retry")
        .click();
    welcome_h.run_steps(2);
    assert_eq!(*welcome_go.borrow(), [WelcomeGo::Retry]);

    let mut settings_state = SettingsState::default();
    settings_state.section = Section::Shortcuts;
    settings_state.keys.read(&fail);
    settings_state.keys.poll();
    let key_asks = Rc::new(RefCell::new(Vec::<SettingsAsk>::new()));
    let key_asks_in = Rc::clone(&key_asks);
    let mut keys_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(520.0, 260.0))
        .build_ui(move |ui| {
            let mut out = Vec::new();
            KeysSection {
                settings: &mut settings_state,
                tabs: TabNames::default(),
            }
            .ui(ui, &mut out);
            key_asks_in.borrow_mut().extend(out);
        });
    keys_h.run_steps(3);
    keys_h.get_by_label("Keys table unreadable");
    keys_h.get_by_role_and_label(Role::Button, "Retry").click();
    keys_h.run_steps(2);
    assert!(key_asks
        .borrow()
        .iter()
        .any(|ask| matches!(ask, SettingsAsk::ReadKeys)));

    let mut open_fail = ChatState::default();
    open_fail.note = "Could not open chat".into();
    let open_go = Rc::new(RefCell::new(Vec::<ChatGo>::new()));
    let open_go_in = Rc::clone(&open_go);
    let mut open_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(480.0, 260.0))
        .build_ui(move |ui| {
            if let Some(go) = (ChatTabView {
                state: &mut open_fail,
                draft_on: false,
            })
            .ui(ui)
            {
                open_go_in.borrow_mut().push(go);
            }
        });
    open_h.run_steps(3);
    open_h.get_by_label("Could not open chat");
    open_h.get_by_role_and_label(Role::Button, "Retry").click();
    open_h.run_steps(2);
    assert_eq!(*open_go.borrow(), [ChatGo::Retry]);

    let mut thread_fail = ChatState::default();
    thread_fail.id = Some("chat-1".into());
    thread_fail.failed = Some("connection reset".into());
    let thread_go = Rc::new(RefCell::new(Vec::<ChatGo>::new()));
    let thread_go_in = Rc::clone(&thread_go);
    let mut thread_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(480.0, 300.0))
        .build_ui(move |ui| {
            if let Some(go) = (ChatTabView {
                state: &mut thread_fail,
                draft_on: false,
            })
            .ui(ui)
            {
                thread_go_in.borrow_mut().push(go);
            }
        });
    thread_h.run_steps(3);
    let failed_text = "The chat did not answer: connection reset";
    let err_ink = thread_h
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == failed_text => {
                text.galley.job.sections.first().map(|s| s.format.color)
            }
            _ => None,
        })
        .expect("failed thread message painted");
    assert_eq!(err_ink, theme::SPRING_NIGHT.red);
    thread_h
        .get_by_role_and_label(Role::Button, "Retry")
        .click();
    thread_h.run_steps(2);
    assert_eq!(*thread_go.borrow(), [ChatGo::Retry]);
}

#[test]
fn usage_gate_renders_spend_at_and_resume_refusals_in_red() {
    let mut state = UsageState::default();
    state.refusals.insert(
        UsageKey::SpendAt,
        "Spend-until must be in the future.".into(),
    );
    state
        .refusals
        .insert(UsageKey::Resume, "Resume toggle was refused.".into());
    let limits = UsageLimits {
        mode: "calendar".into(),
        follow_line: false,
        ..Default::default()
    };

    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(640.0, 420.0))
        .build_ui(move |ui| {
            let mut go = None;
            UsageGate::show(ui, &state, &limits, true, &mut go);
        });
    harness.run_steps(3);
    for msg in [
        "Spend-until must be in the future.",
        "Resume toggle was refused.",
    ] {
        harness.get_by_label(msg);
        let ink = harness
            .output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Text(text) if text.galley.text() == msg => {
                    text.galley.job.sections.first().map(|s| s.format.color)
                }
                _ => None,
            })
            .expect("refusal painted");
        assert_eq!(ink, theme::SPRING_NIGHT.red);
    }
}

#[test]
fn standard_edition_chips_and_jira_only_welcome_and_narrow_signin_box() {
    let chips = Chips::of(None);
    if cfg!(feature = "plus") {
        assert!(chips.iter().any(|chip| chip.label == "Sprint end"));
        assert!(chips.iter().any(|chip| chip.label == "Jira vs reality"));
    } else {
        assert!(!chips.iter().any(|chip| chip.label == "Sprint end"));
        assert!(!chips.iter().any(|chip| chip.label == "Jira vs reality"));
        let waits = chips
            .iter()
            .find(|chip| chip.label == "What waits on whom")
            .expect("waits chip");
        assert!(!waits.question.text().contains("ticket"));
    }

    let jira_only = Welcome {
        rows: vec![MissingRow {
            key: "jira".into(),
            title: "Jira".into(),
            say: "Connect Jira".into(),
            button: "Connect".into(),
            ..Default::default()
        }],
    };
    let prw = FailPrw {
        welcome: Ok(jira_only),
        keys: Ok(BTreeMap::new()),
    };
    let mut welcome_state = WelcomeState::new();
    welcome_state.read(&prw);
    let shown = welcome_state.poll();
    if cfg!(feature = "plus") {
        assert_eq!(shown, Shown::Open);
    } else {
        assert_eq!(shown, Shown::Close);
        let mut tokens = GithubTokens::default();
        let mut h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(480.0, 240.0))
            .build_ui(move |ui| {
                let _ = WelcomePane {
                    state: &welcome_state,
                    tokens: &mut tokens,
                }
                .ui(ui);
            });
        h.run_steps(3);
        h.get_by_label("Nothing is missing.");
        assert!(h.query_by_label("Each row says what to do.").is_none());
    }

    let sign_in = SignIn {
        target: "claude".into(),
        link: "https://example.test/auth".into(),
        prompt: SignInPrompt {
            asks_code: true,
            asks_enter: false,
        },
        ..Default::default()
    };
    let mut settings = SettingsState::default();
    let mut narrow_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(220.0, 320.0))
        .build_ui(move |ui| {
            let mut asks = Vec::new();
            SignInBox {
                target: "claude",
                name: "Claude Code",
                sign_in: &sign_in,
                settings: &mut settings,
            }
            .ui(ui, &mut asks);
        });
    narrow_h.run_steps(3);
    let send_rect = narrow_h
        .get_by_role_and_label(Role::Button, "Send code")
        .rect();
    assert!(
        send_rect.right() <= 220.0,
        "Send code {send_rect:?} must stay inside 220 px narrow pane"
    );
}
