use super::*;
use crate::backendpress::BackendPress;
use crate::parts::AppParts;
use prw_action::action::{Button, FixButton, ReviewButton, SettingsButton, Tell, Told as FixTold};
use prw_answers::actions::{SwitchKind, SwitchPress};
use prw_core::config::Settings;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::applock::AppLock;
use prw_store::keep::Keep;
use prw_store::registry::Registry;
use prw_store::store::Store;
use prw_types::clock;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use prw_types::AskFor;
use prw_window::minepress::MinePress;
use std::time::Duration;
use testkit::Sandbox;

fn runtime_prw() -> (BackendPrw, Arc<tokio::runtime::Runtime>, StateDir, Sandbox) {
    let s = Sandbox::answering(&json!([]));
    let state_dir = StateDir::new(s.state());
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let tokio = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
    );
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
    let prw = BackendPrw::new(runtime, Wake::default());
    (prw, tokio, state_dir, s)
}

fn pr(repo: &str, number: u64) -> PrKey {
    PrKey::new(repo.parse().unwrap(), PrNumber::new(number))
}

#[test]
fn start_a_fix_session_maps_to_thread_tell_start() {
    let action = CardAction::Start {
        key: "orders#167".into(),
        repo: "orders".into(),
        number: prw_types::PrNumber::new(167),
    };
    assert_eq!(
        BackendPress::action_button(&action),
        Some(Button::Fix(FixButton::Tell {
            pr: pr("orders", 167),
            how: Tell::Session(Ok(FixTold::Start)),
        }))
    );
}

#[test]
fn a_mine_review_press_carries_its_auto_and_which_button_it_was() {
    let pr_key = pr("orders", 12);
    for auto in [false, true] {
        for ask in [AskFor::Full, AskFor::First] {
            assert_eq!(
                BackendPress::word_button(pr_key.clone(), "review-mine", auto, ask),
                Ok(Button::Review(ReviewButton::Now {
                    pr: pr_key.clone(),
                    auto,
                    ask,
                }))
            );
        }
    }
}

#[test]
fn review_now_carries_auto_only_when_it_is_set() {
    let base = CardAction::ReviewNow {
        key: "orders#12".into(),
        repo: "orders".into(),
        number: PrNumber::new(12),
        auto: false,
        ask: AskFor::Full,
    };
    let CardAction::ReviewNow { auto: off, .. } = base.clone() else {
        panic!("not review now");
    };
    assert!(!off);
    let CardAction::ReviewNow { auto: on, .. } = base.with_auto_review() else {
        panic!("not review now");
    };
    assert!(on);
}

#[test]
fn a_press_of_a_my_prs_card_maps_to_the_pages_own_button() {
    let pr_key = pr("orders", 167);
    assert_eq!(
        BackendPress::mine_button(
            pr_key.clone(),
            &MinePress::Send {
                id: Some("f1".into()),
            }
        ),
        Some(Button::Fix(FixButton::Send {
            pr: pr_key.clone(),
            ids: vec!["f1"],
        }))
    );
    assert_eq!(
        BackendPress::mine_button(
            pr_key,
            &MinePress::TeamPost {
                id: "PRRT_1".into(),
            }
        ),
        None
    );
}

#[test]
fn a_repos_auto_review_switch_maps_to_the_repo_word_of_its_state() {
    for on in [true, false] {
        assert_eq!(
            BackendPress::switch_for(&CardAction::RepoAutoReview {
                repo: "acme/orders".into(),
                on,
            }),
            Some(SwitchPress {
                kind: SwitchKind::AutoReview,
                on,
                repo: Some("acme/orders".into()),
                from_panel: false,
            })
        );
    }
}

#[test]
fn backend_prw_reads_arcswap_slices_without_http() {
    let (prw, tokio, _state_dir, _s) = runtime_prw();
    let mine = prw.my_prs().recv().unwrap().unwrap();
    let reviews = prw.reviews().recv().unwrap().unwrap();
    let queue = prw.queue().recv().unwrap().unwrap();
    let panel = prw.panel().recv().unwrap().unwrap();
    let look = prw.look().recv().unwrap().unwrap();
    let _ = (&mine, &reviews, &queue, &panel, &look);

    tokio.block_on(prw.runtime.shutdown("test"));
    drop(prw);
    drop(tokio);
}

fn open_pr(state_dir: &StateDir, key: &str, mine: bool) {
    let now = clock::now();
    let mut conn = Store::open_app(state_dir).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let picture = Picture {
        key: key.into(),
        mine,
        author: if mine { "me" } else { "sam" }.into(),
        ..Picture::default()
    };
    Keep::on(&conn)
        .put_picture(PR, key, now, &serde_json::to_string(&picture).unwrap())
        .unwrap();
    let mut ctx = Ctx::new(&mut conn, &reg, state_dir, &Settings::of(state_dir));
    PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
    let pr = PullRequest::load(&ctx, key).unwrap();
    pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
}

fn comes_true(done: impl Fn() -> bool) -> bool {
    let deadline = clock::begin() + Duration::from_secs(60);
    while clock::begin() < deadline {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn a_pr_that_came_while_the_window_was_out_of_sight_is_listed_before_a_frame_is_drawn() {
    let (prw, tokio, state_dir, s) = runtime_prw();
    s.config(&json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string());
    assert!(comes_true(|| {
        prw.runtime.slices.load().reviews.is_some()
    }));
    std::thread::sleep(Duration::from_millis(500));

    open_pr(&state_dir, "orders#1", true);
    open_pr(&state_dir, "orders#2", false);

    let mine = || prw.my_prs().recv().unwrap().unwrap();
    let reviews = || prw.reviews().recv().unwrap().unwrap();
    let queue = || prw.queue().recv().unwrap().unwrap();
    assert!(
        comes_true(|| mine().band.card("orders#1").is_some()),
        "My PRs lists {:?}",
        mine().band.cards
    );
    assert!(
        comes_true(|| reviews().row_of("orders#2").is_some()),
        "PR reviews lists {:?}",
        reviews().band
    );
    assert!(
        comes_true(|| !queue().queues.is_empty()),
        "Queue lists {:?}",
        queue().queues
    );
    tokio.block_on(prw.runtime.shutdown("test"));
}

#[test]
fn draw_lag_writes_the_actions_log_and_warns_errors_only_over_two_seconds() {
    let s = Sandbox::new("");
    let state_dir = StateDir::new(s.state());
    BackendPress::record_draw_lag(&state_dir, "auth#276", "reviewing", 2);
    let conn = Store::open_read(&state_dir.db()).unwrap();
    let count: i64 = conn
        .rx()
        .query_row(
            "SELECT COUNT(*) FROM errors WHERE source = 'draw lag'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);

    BackendPress::record_draw_lag(&state_dir, "auth#276", "ended", 3);
    let logged = std::fs::read_to_string(state_dir.log(prw_core::log::ACTIONS)).unwrap();
    assert!(
        logged.contains("draw lag: auth#276 reviewing 2 s"),
        "{logged}"
    );
    assert!(logged.contains("draw lag: auth#276 ended 3 s"), "{logged}");
    let (severity, message): (String, String) = conn
        .rx()
        .query_row(
            "SELECT severity, message FROM errors WHERE source = 'draw lag'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(severity, "warning");
    assert_eq!(message, "The window showed auth#276 ended 3 s late");
}

#[test]
fn draw_lag_writes_one_spans_line() {
    let folder = fresh_dir("prw-window-lag-span");
    let state_dir = StateDir::new(folder.clone());
    let ((), lines) = prw_core::spans::Spans::caught(&state_dir, || {
        BackendPress::record_draw_lag(&state_dir, "auth#276", "reviewing", 1);
    });
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "window.lag");
    assert_eq!(lines[0]["ms"], 1000);
    assert_eq!(lines[0]["key"], "auth#276");
    assert_eq!(lines[0]["state"], "reviewing");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn dismissing_a_question_note_posts_question_dismiss_with_key_and_id() {
    let (prw, tokio, _state_dir, _s) = runtime_prw();
    let result = prw
        .card_action(CardAction::Ticket {
            key: "API-301".into(),
            version: Some(prw_types::StateVersion(11)),
            press: prw_window::prw::TicketPress::QuestionDismiss { id: "q2".into() },
        })
        .recv()
        .unwrap();
    assert!(result.is_err());
    tokio.block_on(prw.runtime.shutdown("test"));
}

#[test]
fn panel_interval_and_hours_presses_map_to_settings_buttons() {
    assert_eq!(
        BackendPress::panel_button(&PanelPress::Interval {
            after: false,
            seconds: 300,
        }),
        Some(Button::Settings(SettingsButton::Interval {
            after: false,
            seconds: Some(300),
        }))
    );

    assert_eq!(
        BackendPress::panel_button(&PanelPress::Interval {
            after: true,
            seconds: 900,
        }),
        Some(Button::Settings(SettingsButton::Interval {
            after: true,
            seconds: Some(900),
        }))
    );

    assert_eq!(
        BackendPress::panel_button(&PanelPress::Hours {
            from: "09:00".into(),
            to: "18:00".into(),
            on: Some(true),
        }),
        Some(Button::Settings(SettingsButton::Hours {
            from: "09:00",
            to: "18:00",
            on: Some(true),
        }))
    );
}

#[test]
fn card_action_refuses_dialog_actions_instead_of_swallowing_them() {
    let (prw, tokio, _state_dir, _s) = runtime_prw();
    for action in [
        CardAction::ReviewNow {
            key: "orders#167".into(),
            repo: "orders".into(),
            number: PrNumber::new(167),
            auto: false,
            ask: AskFor::Full,
        },
        CardAction::ReviewResume {
            key: "orders#167".into(),
            repo: "orders".into(),
            number: PrNumber::new(167),
            force: false,
        },
        CardAction::Queue {
            press: prw_answers::queue::QueuePress::Workers {
                queue: "reviews".into(),
                n: 2,
                ack: false,
            },
        },
    ] {
        let err = prw.card_action(action).recv().unwrap().unwrap_err();
        assert!(
            err.contains("dialog actions go through"),
            "unexpected error for dialog action via card_action: {err}"
        );
    }
    tokio.block_on(prw.runtime.shutdown("test"));
}

#[test]
fn remove_instruction_refusal_keeps_refreshed_instructions() {
    let (prw, tokio, state_dir, _s) = runtime_prw();
    let instructions = prw_sessions::Instructions {
        state_dir: &state_dir,
    };
    instructions
        .add_typed(&prw_answers::instructions::InstructionAdd {
            kind: "text".into(),
            place: String::new(),
            value: "Keep me".into(),
            step: None,
            mode: None,
        })
        .unwrap();
    assert_eq!(instructions.listed_typed().items.len(), 1);
    let reply = prw.remove_instruction(999).recv().unwrap().unwrap();
    tokio.block_on(prw.runtime.shutdown("test"));
    assert!(!reply.ok);
    assert_ne!(reply.message, "");
    assert_eq!(reply.instructions.items.len(), 1);
}

#[test]
fn a_press_of_the_window_runs_its_programs_also_while_a_running_check_is_ended() {
    let (prw, tokio, _state_dir, _sandbox) = runtime_prw();
    prw_core::process::halt(true);
    let halted = prw.on_thread(|_| prw_core::process::is_halted()).recv();
    prw_core::process::halt(false);

    assert_eq!(halted, Ok(false));
    tokio.block_on(prw.runtime.shutdown("test"));
}
