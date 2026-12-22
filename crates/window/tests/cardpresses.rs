use crate::common;

use common::fixed::*;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::folds::Folds;
use prw_window::myprs::{FoldRow, MyPrs, TicketStop};
use serde_json::json;
use std::path::PathBuf;

const SEND_ALL: &str = "Send all to my session";

fn world() -> MyPrs {
    let mut world = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    let card = &mut world.band.cards[0];
    card.send_all = true;
    card.ticket_stop = Some(TicketStop {
        key: "API-12".into(),
        version: Some(prw_types::StateVersion::new(14)),
    });
    let fold = card.fold.as_mut().expect("a fold");
    if let Some(prw_window::myprs::FoldOpens::Finding(finding)) = &mut fold.rows[0].opens {
        finding.mark = Some(
            serde_json::from_value(json!({
                "label": "Open",
                "choices": [{"value": "", "label": "Open"}, {"value": "done", "label": "Done"}],
            }))
            .unwrap(),
        );
    }
    let behind: FoldRow = serde_json::from_value(json!({
        "id": "behind-1", "kind": "behind", "mark": "act", "title": "Behind main", "body": true, "open": false,
        "part": "row behind-1", "owner": {"kind": "plain", "name": "", "said": ""},
        "opens": {"kind": "behind", "what": "Behind main by 3 commits", "tail": ".", "quiet": false,
            "solve": {"state": "button", "who": "", "at": ""},
            "now": {"state": "nothing", "disabled": false, "title": ""}},
    }))
    .expect("a fold row");
    fold.rows.push(behind);
    world
}

fn window(name: &str) -> (Harness<'static, App>, Held) {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let data = world();
    let key = data.band.cards[0].key.clone();
    let (prw, held) = Fixed::new(data, TICKETS_WORLD, REVIEWS_WORLD).holding();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .build_eframe(move |_cc| {
                let mut app = App::new(layout, Box::new(prw));
                app.focus_pane(prw_window::pane::Pane::Detail);
                app.state.selected = Some(key.clone());
                for part in ["row f1", "row behind-1"] {
                    app.state.folds.keep(&Folds::part(&key, part), true);
                }
                app
            });
    harness.run_steps(8);
    (harness, held)
}

fn shows(harness: &Harness<'static, App>, words: &str) -> bool {
    harness.query_all_by_label(words).count() > 0
}

#[test]
fn send_all_says_sending_in_the_next_frame() {
    let (mut harness, held) = window("cardpresses-sendall.json");
    harness.get_by_label(SEND_ALL).click();
    harness.step();
    harness.step();
    assert!(shows(&harness, "Sending\u{2026}"));
    assert_eq!(held.lock().unwrap().len(), 1, "the request is still open");
    assert!(harness.query_by_label(SEND_ALL).is_none());
}

#[test]
fn stop_the_tickets_session_says_stopping_after_its_yes() {
    let (mut harness, held) = window("cardpresses-ticketstop.json");
    harness.get_by_label("Stop the ticket's session").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Stop")
        .click();
    harness.step();
    harness.step();
    assert!(shows(&harness, "Stopping\u{2026}"));
    assert!(harness
        .query_by_label("Stop the ticket's session")
        .is_none());
    assert_eq!(held.lock().unwrap().len(), 1, "the request is still open");
}

#[test]
fn solve_says_solving_and_a_failure_puts_it_back() {
    let (mut harness, held) = window("cardpresses-solve.json");
    harness.get_by_label("Solve").click();
    harness.step();
    harness.step();
    assert!(shows(&harness, "Solving\u{2026}"));
    assert!(harness.query_by_label("Solve").is_none());
    held.lock().unwrap()[0]
        .send(Err("no checkout".into()))
        .unwrap();
    harness.run_steps(6);
    assert!(!shows(&harness, "Solving\u{2026}"));
    assert!(harness.query_by_label("Solve").is_some());
    assert_eq!(
        harness.query_all_by_label("no checkout").count(),
        2,
        "beside the button, and in the status bar"
    );
}

#[test]
fn a_marked_finding_shows_its_new_mark_before_the_answer() {
    let (mut harness, held) = window("cardpresses-mark.json");
    harness.get_by_label("Mark this finding").click();
    harness.run_steps(4);
    harness.get_by_label("Done").click();
    harness.step();
    harness.step();
    assert_eq!(held.lock().unwrap().len(), 1, "the request is still open");
    let mark = harness.get_by_label("Mark this finding");
    assert_eq!(mark.value().as_deref(), Some("Done"));
}
