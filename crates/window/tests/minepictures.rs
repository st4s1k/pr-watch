use crate::common;

use common::fixed::*;
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_ui::themes::Scheme;
use prw_window::app::App;
use prw_window::did::DidPanel;
use prw_window::folds::Folds;
use prw_window::myprs::{FoldMark, FoldOpens, FoldRow, MyPrs, Tell, TellMove, TicketStop};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const MARKS: &str = r#"[{"value":"","label":"Open"},{"value":"done","label":"Done"},{"value":"not relevant","label":"Not relevant"},{"value":"left as is","label":"Left as is"}]"#;

fn panel() -> DidPanel {
    let world: Value = serde_json::from_str(DID_RUN_WORLD).expect("a valid run world");
    serde_json::from_value(world["panel"].clone()).expect("a pass's panel")
}

fn row(id: &str, kind: &str, title: &str, opens: &Value) -> FoldRow {
    serde_json::from_value(json!({
        "id": id, "kind": kind, "mark": "act", "title": title, "body": true, "open": false,
        "part": format!("row {id}"), "owner": {"kind": "plain", "name": "", "said": ""}, "opens": opens,
    }))
    .expect("a fold row")
}

pub(crate) fn world() -> MyPrs {
    let mut world = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    world.jira_signed_in = true;
    world.band.rebase_all = vec!["api#221".into(), "api#214".into()];
    let card = &mut world.band.cards[0];
    card.go =
        serde_json::from_value(json!({"do": "review-mine", "words": "Review now", "tip": ""})).ok();
    card.send_all = true;
    card.wait_ticket = "API-12".into();
    card.ticket_stop = Some(TicketStop {
        key: "API-12".into(),
        version: Some(prw_types::StateVersion::new(14)),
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
    if let Some(FoldOpens::Finding(finding)) = &mut fold.rows[0].opens {
        finding.id = "f1".into();
        finding.send = true;
        finding.mark = Some(
            serde_json::from_value::<FoldMark>(
                json!({"choices": MARKS, "label": "Open", "value": ""}),
            )
            .unwrap(),
        );
    }
    fold.rows.push(row(
        "t1",
        "comment",
        "Lena: run it in the transaction",
        &json!({"kind": "comment", "id": "PRRT_1", "first": null, "thread": null,
            "place": {"text": "src/upload.rs:42", "url": "https://github.example/acme/api/pull/221#discussion_r1"},
            "mark": {"choices": MARKS, "label": "Open", "value": ""},
            "draft": {"head": "reply to post", "text": "Good catch: the save is inside the transaction now.",
                "post": {"thread": "PRRT_1", "title": "Posts this reply on GitHub in your name"}}}),
    ));
    fold.rows.push(row(
        "check:test",
        "check",
        "test",
        &json!({"kind": "check", "name": "test", "required": true, "url": "https://github.example/runs/1", "at": "11:02",
            "rerun": {"state": "button", "started": ""}}),
    ));
    fold.rows.push(row(
        "behind-1",
        "behind",
        "Behind main",
        &json!({"kind": "behind", "what": "Conflicts with main", "tail": " in src/upload.rs.", "quiet": false,
            "solve": {"state": "button", "who": "", "at": ""},
            "now": {"state": "button", "disabled": false, "title": "Rebase the branch on main and push it, now (asks first)"}}),
    ));
    fold.rows.push(row(
        "wait-1",
        "wait",
        "Waits for Lena",
        &json!({"kind": "wait", "key": "api#221", "after": {"pr": "api #220"},
            "mark": {"yours": false, "ticket": "API-12", "who": "Lena", "what": "which orders count as gifts?",
                "link": null, "by": "API-12 and the PRs on it \u{b7} set by you, 11:40"}}),
    ));
    world
}

fn picture(file: &str, height: f32, press: impl FnOnce(&mut Harness<'static, App>)) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("mine-{file}.json"));
    let _ = std::fs::remove_file(&layout);
    let data = world();
    let key = data.band.cards[0].key.clone();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, height))
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(
                    layout,
                    Box::new(Fixed::new(data, TICKETS_WORLD, REVIEWS_WORLD)),
                );
                app.state.selected = Some(key.clone());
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
fn rebase_ask_picture() {
    picture("my-prs-rebase-ask.png", 1500.0, |harness| {
        harness.get_by_label("Rebase now").click();
    });
}

#[test]
fn rebase_all_ask_picture() {
    picture("my-prs-rebase-all-ask.png", 1500.0, |harness| {
        harness.get_by_label("Rebase all behind").click();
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

#[test]
fn merge_after_picture() {
    picture("my-prs-merge-after.png", 900.0, |harness| {
        let mut prs = harness
            .state()
            .state
            .my_prs
            .clone()
            .expect("the My PRs list");
        prs.band.cards[0].merge_after = serde_json::from_value(json!({
            "lead": "Merge after ", "key": "API-8006", "url": "https://jira.example/browse/API-8006",
            "rest": " · Testing and 1 more", "text": "Merge after API-8006 · Testing and 1 more",
            "hover": "Merge after API-8006 · Testing\nMerge after API-8008 · status unknown"
        }))
        .ok();
        harness.state_mut().state.my_prs = Some(prs);
        harness.run_steps(4);
        harness.get_by_label_contains("and 1 more").hover();
    });
}

const APP: &str = "https://github.example/acme/app/pull/197";

fn named(state: &str, seen: &str) -> Value {
    json!({"key": "app#197", "state": state, "mine": false, "url": APP, "seen": seen})
}

fn held(file: &str, title: &str, conditions: &Value) {
    let what = "Hold until the bootstrap job has run on dev and staging.";
    for (dark, suffix) in [(true, "dark"), (false, "light")] {
        picture(&format!("{file}-{suffix}.png"), 1400.0, |harness| {
            theme::install(&harness.ctx, Scheme::default_for(dark).palette);
            let mut prs = harness
                .state()
                .state
                .my_prs
                .clone()
                .expect("the My PRs list");
            let fold = prs.band.cards[0].fold.as_mut().expect("a fold");
            let wait = fold
                .rows
                .iter_mut()
                .find(|row| row.id == "wait-1")
                .expect("the wait row");
            wait.title = title.into();
            wait.opens = serde_json::from_value(
                json!({"kind": "wait", "key": "api#221", "after": null,
                "mark": {"yours": true, "ticket": "API-12", "who": "you", "what": what, "link": null,
                    "by": "API-12 and the PRs on it \u{b7} set by you, 11:40", "conditions": conditions}}),
            ).ok();
            harness.state_mut().state.my_prs = Some(prs);
        });
    }
}

#[test]
fn hold_conditions_pictures() {
    let run = |kind: &str, text: &str| json!({"kind": kind, "text": text});
    held(
        "my-prs-hold-conditions",
        "Your go \u{b7} 1 of 4 met",
        &json!([
            {"text": "Bootstrap job ran on dev", "status": "met", "names": [], "pr": null,
                "check": run("command", "gh run list --workflow bootstrap --env dev -L 1"),
                "marked": "marked by you, 10:58"},
            {"text": "Bootstrap job ran on staging", "status": "you check", "names": [], "pr": null,
                "check": run("link", "https://ci.example/runs/43")},
            {"text": "Fix for the job failure merged", "status": "not met", "names": [], "check": null,
                "pr": {"key": "app#197", "state": "review needed", "mine": true, "url": APP}},
            {"text": "Columns filled", "status": "you check", "names": [], "pr": null,
                "check": run("command", "select count(*) from cols where filled is null")},
        ]),
    );
}

#[test]
fn hold_prs_pictures() {
    let fix = |text: &str, status: &str, pr: Value, gone: bool| json!({"text": text, "status": status, "names": [], "check": null, "pr": pr, "gone": gone});
    held(
        "my-prs-hold-prs",
        "Your go \u{b7} 1 of 6 met",
        &json!([
            fix("No review asked yet", "not met", named("open", ""), false),
            fix(
                "A review is asked",
                "not met",
                named("review needed", ""),
                false
            ),
            fix(
                "Approved, not merged",
                "not met",
                named("approved", ""),
                false
            ),
            fix("Merged", "met", named("merged", ""), false),
            fix("Closed unmerged", "not met", named("closed", ""), true),
            fix(
                "Read a while ago",
                "not met",
                named("review needed", "seen 12 min ago"),
                false
            ),
        ]),
    );
}
