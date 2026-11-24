use eframe::egui::{Event, ImeEvent, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_window::answerbox::{AnswerBox, HINT};
use prw_window::window::Window;

#[derive(Default)]
struct Page {
    text: String,
    sent: u32,
}

fn page() -> Harness<'static, Page> {
    let mut harness = Harness::builder()
        .with_context_setup(Window::setup)
        .build_ui_state(
            |ui, page: &mut Page| {
                let sent = AnswerBox {
                    field: "Answer",
                    send: "Send",
                    hint: HINT,
                    why: None,
                    busy: false,
                }
                .show(ui, &mut page.text);
                if sent {
                    page.sent += 1;
                }
            },
            Page::default(),
        );
    harness.run();
    harness
}

fn typed(harness: &mut Harness<'static, Page>, words: &str) {
    harness.get_by_label("Answer").click();
    harness.run();
    harness.get_by_label("Answer").type_text(words);
    harness.run();
}

#[test]
fn enter_sends_what_is_typed_without_a_new_line() {
    let mut harness = page();
    typed(&mut harness, "Yes, close it");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().sent, 1);
    assert_eq!(harness.state().text, "Yes, close it");
}

#[test]
fn shift_enter_adds_a_line_and_sends_nothing() {
    let mut harness = page();
    typed(&mut harness, "one");
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Enter);
    harness.run();
    assert_eq!(harness.state().sent, 0);
    assert_eq!(harness.state().text, "one\n");
}

#[test]
fn cmd_enter_does_not_send() {
    let mut harness = page();
    typed(&mut harness, "one");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    harness.run();
    assert_eq!(harness.state().sent, 0);
}

#[test]
fn enter_in_an_empty_box_sends_nothing() {
    let mut harness = page();
    harness.get_by_label("Answer").click();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().sent, 0);
    assert!(harness.state().text.is_empty());
}

#[test]
fn enter_that_confirms_an_ime_composition_does_not_send() {
    let mut harness = page();
    typed(&mut harness, "one");
    harness.event(Event::Ime(ImeEvent::Preedit {
        text: "ka".to_string(),
        active_range_chars: None,
    }));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().sent, 0);
    harness.event(Event::Ime(ImeEvent::Commit("ka".to_string())));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().sent, 1);
}
