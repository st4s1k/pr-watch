// Settings › Updates › Check for updates (part 35b): the link looks for a release once and says what `prw` found under it.
#[path = "common/panelled.rs"]
mod panelled;

use egui_kittest::{kittest::Queryable, Harness};
use panelled::Panelled;
use prw_window::updatecheck::UpdateCheck;
use prw_window::window::Window;
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn the_link_looks_once_and_says_what_prw_found() {
    let (prw, asked) = Panelled::new(&["{}"]);
    let check = Rc::new(RefCell::new(UpdateCheck::default()));
    let shared = check.clone();
    let mut harness = Harness::builder()
        .with_context_setup(Window::setup)
        .build_ui(move |ui| {
            let pressed = shared.borrow().ui(ui);
            if pressed {
                shared.borrow_mut().press(&prw);
            }
            shared.borrow_mut().poll();
        });
    harness.run();
    assert!(harness.query_by_label("up to date").is_none());
    harness.get_by_label("Check for updates").click();
    harness.run_steps(4);
    assert_eq!(asked.lock().unwrap().update_checks, 1);
    harness.get_by_label("up to date");
}
