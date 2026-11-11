//! A ticket is a type: `Ticket` holds its key and the row of its step, and its actions are methods. A ticket built
//! from a stored row gives back the same key, step and version; a click pinned to another version is refused; no file
//! outside the tickets crate names a step or reads the step table by a free function.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::store;
use prw_core::table::Registry;
use prw_core::table::Who;
use prw_tickets::event::StepEvent;
use prw_tickets::ticket::{Ticket, STALE};
use serde_json::{json, Value};
use testkit::Sandbox;

use crate::common::PRW;

#[test]
fn a_ticket_built_from_a_stored_row_gives_back_the_same_key_step_and_version() {
    let s = Sandbox::new(PRW);
    let mut conn = store::open(&s.state().join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_tickets::register(&mut reg);

    let fresh = Ticket::of(&conn, "ABC-1");
    assert_eq!(fresh.key(), "ABC-1");
    assert!(!fresh.has_step());
    assert_eq!((fresh.id(), fresh.version()), ("", 0));
    assert_eq!(fresh.step_word(), None);

    let moved = fresh.advance(
        (&mut conn, &reg),
        (StepEvent::Read, "started"),
        Who::You,
        100,
    );
    assert!(moved.is_ok(), "{moved:?}");
    let ticket = Ticket::of(&conn, "ABC-1");
    assert!(ticket.has_step());
    assert_eq!(ticket.id(), "read");
    assert_eq!(ticket.step_word().as_deref(), Some("read"));
    assert!(ticket.step().is_some());
    assert_eq!(ticket.version(), 1);
    assert_eq!(ticket.since(), Some(100));

    let rows = json!({"key": "ABC-1"});
    let other = json!({"key": "ABC-2"});
    let kept = Ticket::with_steps(&conn, &[&rows, &other]);
    assert_eq!(kept.keys().collect::<Vec<_>>(), ["ABC-1"]);

    assert!(ticket.forget(&mut conn).unwrap());
    assert!(!Ticket::of(&conn, "ABC-1").has_step());
}

#[test]
fn a_click_pinned_to_another_version_is_refused_and_moves_nothing() {
    let s = Sandbox::new(PRW);
    let mut conn = store::open(&s.state().join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_tickets::register(&mut reg);
    Ticket::of(&conn, "ABC-1")
        .advance(
            (&mut conn, &reg),
            (StepEvent::Read, "started"),
            Who::You,
            100,
        )
        .unwrap();

    let ticket = Ticket::of(&conn, "ABC-1");
    assert_eq!(ticket.pinned(&Value::Null), Ok(None));
    assert_eq!(ticket.pinned(&json!(1)), Ok(Some(1)));
    assert_eq!(ticket.pinned(&json!("1")), Ok(Some(1)));
    assert_eq!(ticket.pinned(&json!(7)), Err(STALE.to_string()));
    assert_eq!(ticket.pinned(&json!("x")), Err(STALE.to_string()));

    let (ok, line) = ticket.press((&mut conn, &reg), StepEvent::Plan, &json!(7), 101);
    assert_eq!((ok, line.as_str()), (false, STALE));
    assert_eq!(Ticket::of(&conn, "ABC-1").id(), "read", "nothing moved");
}

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_file_outside_the_tickets_crate_names_a_step_or_a_free_function_of_its_flow() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for folder in fs::read_dir(crates.join("features")).unwrap().flatten() {
        if folder.file_name() != "tickets" {
            sources(&folder.path().join("src"), &mut files);
        }
    }
    sources(&crates.join("core/src"), &mut files);
    sources(&crates.join("prw/src"), &mut files);
    let words = [
        "Step::Read",
        "Step::Plan",
        "Step::Waits",
        "Step::PlanReady",
        "Step::Build",
        "Step::Test",
        "Step::Pr",
        "Step::Finishing",
        "Step::Done",
        "Step::Over",
        "Step::NotYours",
        "Step::Stopped",
        "prw_tickets::flow",
        "prw_tickets::step",
    ];
    let naming: Vec<String> = files
        .iter()
        .filter(|path| {
            let code = fs::read_to_string(path).unwrap();
            words.iter().any(|word| code.contains(word))
        })
        .map(|path| path.display().to_string())
        .collect();
    assert!(
        naming.is_empty(),
        "{naming:?} name a step of a ticket: ask the Ticket (`step_word`, `advance`, ...) or add a method"
    );
}
