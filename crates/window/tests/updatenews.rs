use crate::common;

use common::watching::{update_world, window, words_of, Seen, Watching};
use eframe::egui::{self, Key, Role};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::presence::Knock;
use prw_window::prw::Prw;
use prw_window::updateline::{Note, NotePart};
use prw_window::updatenews::UpdateNews;
use prw_window::welcome::{MissingRow, Welcome};
use prw_window::whatsnew::{WhatsNew, WhatsNewDialog, WhatsNewState};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

const NOTE: &str = "v1.4.0 \u{b7} 2026-01-02";
const BOX: &str = "Don't show this after updates";

fn news() -> WhatsNew {
    WhatsNew {
        ok: true,
        entries: vec![Note {
            title: NOTE.into(),
            ..Note::default()
        }],
        ..WhatsNew::default()
    }
}

fn after_an_update() -> (Watching, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    (prw.with_news_after_update(news()), seen)
}

fn started(
    name: &str,
    prw: Watching,
    set_up: impl FnOnce(App) -> App + 'static,
) -> Harness<'static, App> {
    common::watching::fix_clock();
    let layout = common::fresh(name);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| set_up(App::new(layout, Box::new(prw))));
    harness.run_steps(4);
    harness
}

fn opened(harness: &Harness<'static, App>) -> bool {
    harness.query_by_label(NOTE).is_some()
}

fn press(harness: &mut Harness<'static, App>, words: &str) {
    harness.get_by_role_and_label(Role::Button, words).click();
    harness.run_steps(4);
}

fn marks(seen: &Arc<Mutex<Seen>>) -> usize {
    seen.lock().unwrap().news_marks
}

fn asks(seen: &Arc<Mutex<Seen>>) -> usize {
    seen.lock().unwrap().news_asks
}

fn settings(seen: &Arc<Mutex<Seen>>) -> Vec<(String, String)> {
    seen.lock().unwrap().settings.clone()
}

#[test]
fn after_an_update_whats_new_opens_once_and_close_marks_it_seen() {
    let (prw, seen) = after_an_update();
    let mut harness = window("updatenews-once.json", prw);
    harness.run_steps(4);
    assert!(opened(&harness), "{}", words_of(&harness.root()));
    assert_eq!(marks(&seen), 0, "an open dialog is not seen yet");

    press(&mut harness, "Close");
    harness.run_steps(8);
    assert!(!opened(&harness), "it opens once");
    assert_eq!((asks(&seen), marks(&seen)), (1, 1));
    assert_eq!(settings(&seen), []);
}

#[test]
fn escape_marks_it_seen_too() {
    let (prw, seen) = after_an_update();
    let mut harness = window("updatenews-escape.json", prw);
    harness.run_steps(4);
    harness.key_press(Key::Escape);
    harness.run_steps(8);
    assert!(!opened(&harness));
    assert_eq!(marks(&seen), 1);
    assert_eq!(settings(&seen), []);
}

#[test]
fn a_hidden_window_asks_and_opens_only_once_it_is_seen() {
    let (prw, seen) = after_an_update();
    let mut harness = started("updatenews-hidden.json", prw, App::start_hidden);
    assert!(harness.state().is_hidden(), "What's new shows no window");
    assert!(!opened(&harness));
    assert_eq!(asks(&seen), 0);

    harness.state().knocks().send(Knock::Reopen).unwrap();
    harness.run_steps(6);
    assert!(opened(&harness));
    assert_eq!(asks(&seen), 1);
}

#[test]
fn it_waits_while_settings_is_open_and_reads_nothing_twice() {
    let (prw, seen) = after_an_update();
    let mut harness = started("updatenews-settings.json", prw, |mut app| {
        app.focus_pane(Pane::Settings);
        app
    });
    harness.run_steps(8);
    assert!(harness.state().on_screen(Pane::Settings));
    assert!(!opened(&harness), "Settings is open");

    harness.state_mut().close_pane(Pane::Settings);
    harness.run_steps(4);
    assert!(opened(&harness));
    assert_eq!(asks(&seen), 1);
}

#[test]
fn it_waits_while_another_dialog_is_open() {
    let (prw, _) = after_an_update();
    let mut harness = started(
        "updatenews-dialog.json",
        prw.update_answers(vec![Ok(update_world())]),
        |mut app| {
            app.state.update.open();
            app
        },
    );
    harness.run_steps(4);
    assert!(!opened(&harness), "the update dialog is open");

    harness.key_press(Key::Escape);
    harness.run_steps(6);
    assert!(opened(&harness));
}

#[test]
fn the_ticked_box_turns_the_setting_off_and_a_failure_is_said_in_the_status_bar() {
    let (prw, seen) = after_an_update();
    let prw = prw.setting_answers(vec![Err("config.json is locked".into())]);
    let mut harness = window("updatenews-box.json", prw);
    harness.run_steps(4);
    harness.get_by_role_and_label(Role::CheckBox, BOX).click();
    harness.run_steps(2);
    assert_eq!(settings(&seen), [], "nothing is sent before Close");

    press(&mut harness, "Close");
    assert_eq!(marks(&seen), 1);
    assert_eq!(
        settings(&seen),
        [("update_show_whats_new".to_string(), "false".to_string())]
    );
    assert_eq!(harness.state().said.words(), Some("config.json is locked"));
}

#[test]
fn whats_new_of_the_status_bar_has_no_box_and_marks_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = window("updatenews-by-hand.json", prw.with_news(news().entries));
    harness.state_mut().open_whats_new("v1.4.0");
    harness.run_steps(4);
    assert!(opened(&harness));
    assert!(harness.query_by_label(BOX).is_none());

    press(&mut harness, "Close");
    assert!(!opened(&harness));
    assert_eq!(marks(&seen), 0);
    assert_eq!(settings(&seen), []);
}

#[test]
fn it_waits_while_you_type_and_opens_once_the_focus_leaves() {
    let (prw, seen) = after_an_update();
    let mut harness = started("updatenews-typing.json", prw, |mut app| {
        app.ask();
        app
    });
    harness.get_by_label("Message").type_text("Ship it");
    harness.run_steps(8);
    assert!(!opened(&harness), "the chat box has the keys");
    assert!(harness.ctx.text_edit_focused());

    harness.ctx.memory_mut(egui::Memory::stop_text_input);
    harness.run_steps(4);
    assert!(opened(&harness));
    assert_eq!((asks(&seen), marks(&seen)), (1, 0));
}

#[test]
fn it_waits_for_the_first_welcome_answer_and_while_welcome_is_open() {
    let (prw, seen) = after_an_update();
    let mut harness = window("updatenews-welcome.json", prw.holding_welcome());
    harness.run_steps(8);
    assert!(!opened(&harness), "Welcome has not answered yet");

    let answer = seen.lock().unwrap().held_welcome.take().unwrap();
    let missing = MissingRow {
        title: "Add a repo".into(),
        ..MissingRow::default()
    };
    answer
        .send(Ok(Welcome {
            rows: vec![missing],
        }))
        .unwrap();
    harness.run_steps(8);
    assert!(harness.state().on_screen(Pane::Welcome));
    assert!(!opened(&harness), "Welcome is open");

    harness.state_mut().close_pane(Pane::Welcome);
    harness.run_steps(4);
    assert!(opened(&harness));
}

#[test]
fn two_entries_under_one_heading_and_a_new_heading_stand_apart() {
    let (prw, _) = Watching::new();
    let entries = vec![Note {
        title: NOTE.into(),
        parts: vec![
            NotePart {
                title: "Fixed first".into(),
                lines: vec!["- One entry.".into(), "- The next entry.".into()],
            },
            NotePart {
                title: "Fixed last".into(),
                lines: vec!["A plain entry.".into(), "Another plain entry.".into()],
            },
        ],
        ..Note::default()
    }];
    let mut harness = window("updatenews-gaps.json", prw.with_news(entries));
    harness.state_mut().open_whats_new("v1.4.0");
    harness.run_steps(4);
    let at = |words: &str| harness.get_by_label(words).rect();
    let between = |above: &str, below: &str| at(below).top() - at(above).bottom();
    for (above, below, least) in [
        ("One entry.", "The next entry.", theme::SMALL_GAP),
        ("A plain entry.", "Another plain entry.", theme::SMALL_GAP),
        ("The next entry.", "Fixed last", theme::SECTION_GAP),
    ] {
        let gap = between(above, below);
        assert!(gap >= least, "{above} to {below} is {gap}, not {least}");
    }
}

struct SlowNews {
    answer: Mutex<Option<Receiver<Result<WhatsNew, String>>>>,
}

impl Prw for SlowNews {
    fn whats_new(&self, _version: String) -> Receiver<Result<WhatsNew, String>> {
        self.answer.lock().unwrap().take().expect("one read")
    }
}

#[test]
fn whats_new_that_is_read_after_its_dialog_opened_has_its_full_height() {
    let (send, receive) = channel();
    let prw = SlowNews {
        answer: Mutex::new(Some(receive)),
    };
    let state = (
        Some(WhatsNewState::open("v1.4.0", &prw)),
        UpdateNews::default(),
    );
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(900.0, 600.0))
            .build_ui_state(
                move |ui, (open, seen)| WhatsNewDialog::show(ui.ctx(), open, seen, &prw),
                state,
            );
    harness.run_steps(4);
    harness.get_by_label("Reading\u{2026}");
    let mut long = news();
    long.entries[0].lines = (0..60).map(|at| format!("- change {at}")).collect();
    send.send(Ok(long)).unwrap();
    harness.step();
    let title = harness.get_by_label("What's new").rect();
    let close = harness.get_by_label("Close").rect();
    let high = close.top() - title.bottom();
    assert!(high >= theme::DIALOG_LIST, "the notes have {high}");
}

#[test]
fn long_release_notes_cull_offscreen_entries_and_parse_once() {
    let parts: Vec<NotePart> = (0..150)
        .map(|at| NotePart {
            title: format!("Change {at}"),
            lines: (0..6)
                .map(|line| format!("- **Fixed** Entry {at} line {line} with `code_{at}`."))
                .collect(),
        })
        .collect();
    let entries = vec![Note {
        title: NOTE.into(),
        parts,
        ..Note::default()
    }];
    let mut cache = prw_window::notesview::ParsedNotes::default();
    cache.sync(&entries);
    cache.sync(&entries);
    assert_eq!(cache.parse_count(), 1);

    let (prw, _) = Watching::new();
    let mut harness = window("updatenews-long.json", prw.with_news(entries));
    harness.state_mut().open_whats_new("v1.4.0");
    harness.run_steps(4);
    harness.get_by_label("Change 0");
    assert!(
        harness.query_by_label("Change 149").is_none(),
        "off-screen release note entries should not be drawn"
    );
}
