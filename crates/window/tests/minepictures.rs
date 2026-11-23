#![allow(clippy::disallowed_methods)]
// The pictures of an opened My PRs card's own controls (part 35c), drawn headless by egui_kittest. With `PRW_PICTURES=<folder>`
// it writes `my-prs-card-controls.png` (the bar with Review now, Send all, the session's moves, Wait for someone, Stop the
// ticket's session, What it did and Stages; the fold's rows opened to a finding with Send and its mark, a comment with its mark
// and Post, a failing check with Re-run, the conflict with Solve and Rebase now, a wait with its Clear), `my-prs-rebase-ask.png`
// (the question Rebase now asks), `my-prs-did.png` (What it did), `my-prs-wait-form.png` (Waits for someone) and
// `my-prs-card-opened-in-list.png` (the first card opened under its row in the list).
// Without it nothing is drawn, so a plain test run opens no GPU and writes nothing.
mod common;

use common::fixed::*;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::did::DidPanel;
use prw_window::folds::Folds;
use prw_window::myprs::{FoldRow, MyPrs, Tell, TellMove, TicketStop};
use prw_window::window::Window;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const MARKS: &str = r#"[{"value":"","label":"Open"},{"value":"done","label":"Done"},{"value":"not relevant","label":"Not relevant"},{"value":"left as is","label":"Left as is"}]"#;

/// The pass a card's What it did opens, as `prw` words it.
fn panel() -> DidPanel {
    let world: Value = serde_json::from_str(DID_RUN_WORLD).expect("a valid run world");
    serde_json::from_value(world["panel"].clone()).expect("a pass's panel")
}

fn row(id: &str, kind: &str, title: &str, opens: Value) -> FoldRow {
    serde_json::from_value(json!({
        "id": id, "kind": kind, "mark": "act", "title": title, "body": true, "open": false,
        "part": format!("row {id}"), "owner": {"kind": "plain", "name": "", "said": ""}, "opens": opens,
    }))
    .expect("a fold row")
}

/// The first card with everything a card can offer, its rows appended after the finding.
fn world() -> MyPrs {
    let mut world = MyPrs::parse(WORLD).expect("valid my-prs world fixture");
    world.jira_signed_in = true;
    world.band.rebase_all = vec!["api#221".into(), "api#214".into()];
    let card = &mut world.band.cards[0];
    card.go =
        serde_json::from_value(json!({"do": "review-mine", "words": "Review now", "tip": ""})).ok();
    card.send_all = true;
    card.wait_ticket = "API-12".into();
    card.ticket_stop = Some(TicketStop {
        key: "API-12".into(),
        version: "1.4".into(),
    });
    card.did = Some(panel());
    let moves = [
        ("stop", "Stop telling"),
        ("throw", "Set aside"),
        ("keep", "Keep in a fix session"),
    ];
    card.tell = Some(Tell {
        name: "API-12-api-fix".into(),
        session: "s12".into(),
        moves: moves
            .iter()
            .map(|(word, words)| TellMove {
                word: (*word).into(),
                words: (*words).into(),
                tip: String::new(),
            })
            .collect(),
        leftovers: vec!["src/upload.rs".into()],
    });
    let fold = card.fold.as_mut().expect("a fold");
    let finding = &mut fold.rows[0].opens;
    finding["id"] = json!("f1");
    finding["send"] = json!(true);
    finding["mark"] = json!({"choices": MARKS, "label": "Open", "value": ""});
    fold.rows.push(row(
        "t1",
        "comment",
        "Lena: run it in the transaction",
        json!({"kind": "comment", "id": "PRRT_1", "first": null, "thread": null,
            "place": {"text": "src/upload.rs:42", "url": "https://github.example/acme/api/pull/221#discussion_r1"},
            "mark": {"choices": MARKS, "label": "Open", "value": ""},
            "draft": {"head": "reply to post", "text": "Good catch: the save is inside the transaction now.",
                "post": {"thread": "PRRT_1", "title": "Posts this reply on GitHub in your name"}}}),
    ));
    fold.rows.push(row(
        "check:test",
        "check",
        "test",
        json!({"kind": "check", "name": "test", "required": true, "url": "https://github.example/runs/1", "at": "11:02",
            "rerun": {"state": "button", "started": ""}}),
    ));
    fold.rows.push(row(
        "behind-1",
        "behind",
        "Behind main",
        json!({"kind": "behind", "what": "Conflicts with main", "tail": " in src/upload.rs.", "quiet": false,
            "solve": {"state": "button", "who": "", "at": ""},
            "now": {"state": "button", "disabled": false, "title": "Rebase the branch on main and push it, now (asks first)"}}),
    ));
    fold.rows.push(row(
        "wait-1",
        "wait",
        "Waits for Lena",
        json!({"kind": "wait", "key": "api#221", "after": {"pr": "api #220"},
            "mark": {"yours": false, "ticket": "API-12", "who": "Lena", "what": "which markets count as void?",
                "link": null, "by": "API-12 and the PRs on it \u{b7} set by you, 11:40"}}),
    ));
    world
}

/// The window over the world, the first card picked and its rows opened, then `press` on the drawn window, then the picture.
fn picture(file: &str, height: f32, press: impl FnOnce(&mut Harness<'static, App>)) {
    picture_of(file, height, false, press);
}

/// The same, with the first card opened under its row in the list when `in_list`.
fn picture_of(
    file: &str,
    height: f32,
    in_list: bool,
    press: impl FnOnce(&mut Harness<'static, App>),
) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("mine-{file}.json"));
    let _ = std::fs::remove_file(&layout);
    let data = world();
    let key = data.band.cards[0].key.clone();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, height))
        .with_context_setup(Window::setup)
        .with_render_cursor(false)
        .build_eframe(move |_cc| {
            let mut app = App::new(
                layout,
                Box::new(Fixed::new(data, TICKETS_WORLD, REVIEWS_WORLD)),
            );
            app.state.selected = Some(key.clone());
            if in_list {
                app.state.opened.insert(key.clone());
            }
            for part in [
                "row f1",
                "row t1",
                "row check:test",
                "row behind-1",
                "row wait-1",
            ] {
                app.state.folds.keep(&Folds::part(&key, part), true);
            }
            app
        });
    harness.run_steps(8);
    press(&mut harness);
    harness.run_steps(6);
    let image = harness.render().expect("draw the window");
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).unwrap();
    image.save(folder.join(file)).unwrap();
}

#[test]
fn card_controls_picture() {
    picture("my-prs-card-controls.png", 1500.0, |_| {});
}

#[test]
fn card_opened_in_the_list_picture() {
    picture_of("my-prs-card-opened-in-list.png", 1500.0, true, |_| {});
}

#[test]
fn rebase_ask_picture() {
    picture("my-prs-rebase-ask.png", 1500.0, |harness| {
        harness.get_by_label("Rebase now").click();
    });
}

#[test]
fn did_picture() {
    picture("my-prs-did.png", 900.0, |harness| {
        harness.get_by_label("What it did").click();
        harness.run_steps(8);
    });
}

#[test]
fn wait_form_picture() {
    picture("my-prs-wait-form.png", 900.0, |harness| {
        harness.get_by_label("Wait for someone").click();
    });
}
