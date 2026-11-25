// The New ticket chat's draft in the new window: its row above the chat's box (Create in Jira, where, the title, what Jira
// still needs, Open › and the one button that writes), and the Draft pane that Open › shows (the fields, the links with a ×, the
// title you edit, the body). Nothing is written to Jira before Create it; each press goes to `prw` once with the version of the
// draft you saw, and what `prw` says (created, refused, a possible duplicate) shows. Drawn headless by egui_kittest.
mod common;

use common::watching::{window, Seen, Watching, CHAT_DRAFT_WORLD};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::draft::Draft;
use prw_window::pane::Pane;
use prw_window::prw::Told;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn drafted(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::new_ticket());
    harness.run_steps(10);
    harness
}

fn posted(seen: &Arc<Mutex<Seen>>, path: &str) -> Vec<Value> {
    seen.lock()
        .unwrap()
        .tool_posts
        .iter()
        .filter(|(at, _)| at == path)
        .map(|(_, body)| body.clone())
        .collect()
}

fn draft(change: impl FnOnce(&mut Value)) -> Told {
    let mut body: Value = serde_json::from_str(CHAT_DRAFT_WORLD).unwrap();
    change(&mut body);
    Told { ok: true, body }
}

fn edit() -> Told {
    draft(|body| {
        body["mode"] = json!("edit");
        body["key"] = json!("SHOP-4987");
        body["lines"] = json!(["Changing SHOP-4987"]);
        body["before"] = json!({"summary": "Retry a request", "body": "# Retry"});
    })
}

fn answer(ok: bool, body: Value) -> Told {
    Told { ok, body }
}

fn shown(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.query_all_by_label(label).next().is_some()
}

#[test]
fn the_row_above_the_box_names_the_draft_and_what_jira_still_needs() {
    let (prw, _) = Watching::new();
    let missing = draft(|body| body["missing"] = json!(["Team"]));
    let harness = drafted(
        "draft-row.json",
        prw.tool_read_answers("/api/newticket/draft", vec![missing]),
    );
    harness.get_by_label("Create in Jira");
    harness.get_by_label("\u{b7} Task under SHOP-4100");
    harness.get_by_label("Close the payment check when an order is voided");
    harness.get_by_label("Jira still needs: Team. Ask for it in the chat.");
    harness.get_by_label("Create it");
}

#[test]
fn a_draft_the_session_has_not_shown_yet_has_no_row() {
    let (prw, _) = Watching::new();
    let quiet = draft(|body| body["ready"] = json!(false));
    let harness = drafted(
        "draft-quiet.json",
        prw.tool_read_answers("/api/newticket/draft", vec![quiet]),
    );
    assert!(!shown(&harness, "Create it"));
}

#[test]
fn create_it_posts_once_with_the_version_you_saw_and_the_made_ticket_replaces_the_row() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/newticket/create",
        vec![answer(
            true,
            json!({"ok": true, "message": "SHOP-4999 created.", "link": "https://example.test/browse/SHOP-4999"}),
        )],
    );
    let mut harness = drafted("draft-create.json", prw);
    harness.get_by_label("Create it").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/create"),
        vec![json!({"chat": "ab12cd34", "version": 2})]
    );
    harness.get_by_label("SHOP-4999 created.");
    harness.get_by_label("Open in Jira");
    assert!(
        !shown(&harness, "Create it"),
        "a made ticket has no button to make it again"
    );
    let reads = seen
        .lock()
        .unwrap()
        .tool_reads
        .iter()
        .filter(|path| path.starts_with("/api/newticket/draft"))
        .count();
    harness.run_steps(40);
    let after = seen
        .lock()
        .unwrap()
        .tool_reads
        .iter()
        .filter(|path| path.starts_with("/api/newticket/draft"))
        .count();
    assert_eq!(reads, after, "a made ticket has no draft to read");
}

#[test]
fn a_possible_duplicate_asks_create_anyway_and_that_press_says_so() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/newticket/create",
        vec![
            answer(
                false,
                json!({"ok": false, "duplicate": "SHOP-4512", "message": "SHOP-4512 looks close. Create anyway?"}),
            ),
            answer(true, json!({"ok": true, "message": "SHOP-5000 created."})),
        ],
    );
    let mut harness = drafted("draft-duplicate.json", prw);
    harness.get_by_label("Create it").click();
    harness.run_steps(8);
    harness.get_by_label("SHOP-4512 looks close. Create anyway?");
    harness.get_by_label("Create anyway").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/create"),
        vec![
            json!({"chat": "ab12cd34", "version": 2}),
            json!({"chat": "ab12cd34", "version": 2, "anyway": true})
        ]
    );
    harness.get_by_label("SHOP-5000 created.");
}

#[test]
fn a_refusal_shows_its_words_and_leaves_the_button() {
    let (prw, _) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/newticket/create",
        vec![answer(
            false,
            json!({"ok": false, "message": "Jira refused: the epic is not there."}),
        )],
    );
    let mut harness = drafted("draft-refused.json", prw);
    harness.get_by_label("Create it").click();
    harness.run_steps(8);
    harness.get_by_label("Jira refused: the epic is not there.");
    harness.get_by_label("Create it");
}

#[test]
fn an_edit_of_a_ticket_in_jira_is_updated_not_created() {
    let (prw, seen) = Watching::new();
    let mut harness = drafted(
        "draft-edit.json",
        prw.tool_read_answers("/api/newticket/draft", vec![edit()]),
    );
    harness.get_by_label("Update in Jira");
    harness.get_by_label("\u{b7} Changing SHOP-4987");
    assert!(!shown(&harness, "Create it"));
    harness.get_by_label("Update SHOP-4987").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/update"),
        vec![json!({"chat": "ab12cd34", "version": 2})]
    );
    assert!(posted(&seen, "/api/newticket/create").is_empty());
}

#[test]
fn open_shows_the_draft_beside_the_chat_and_a_link_comes_off_with_its_x() {
    let (prw, seen) = Watching::new();
    let mut harness = drafted("draft-open.json", prw);
    harness.get_by_label("Open \u{203a}").click();
    harness.run_steps(8);
    harness.get_by_label(
        "The title is the only field you edit here. Everything else you change in the chat.",
    );
    harness.get_by_label("relates to SHOP-4664");
    harness.get_by_label("Copied from SHOP-4644");
    harness.get_by_label("Remove relates to SHOP-4664").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/unlink"),
        vec![json!({"chat": "ab12cd34", "version": 2, "key": "SHOP-4664"})]
    );
    assert!(
        shown(&harness, "Message"),
        "the chat stays beside the draft and usable"
    );
}

#[test]
fn the_title_is_the_one_field_you_edit_and_an_empty_title_is_refused_at_once() {
    let (prw, seen) = Watching::new();
    let mut harness = drafted("draft-title.json", prw);
    harness.get_by_label("Open \u{203a}").click();
    harness.run_steps(8);
    harness.state_mut().state.chat.draft.title.clear();
    harness.get_by_label("Title").click();
    harness.run_steps(2);
    harness
        .get_by_label("Title")
        .type_text("Close a voided order's payment check");
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/title"),
        vec![
            json!({"chat": "ab12cd34", "version": 2, "summary": "Close a voided order's payment check"})
        ],
        "sent once, though the frame that saw Enter may be drawn twice"
    );

    harness.state_mut().state.chat.draft.title.clear();
    harness.get_by_label("Title").click();
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/title").len(),
        1,
        "an empty title is not sent"
    );
    assert!(
        shown(&harness, "A title cannot be empty."),
        "the row and the view both say it"
    );
}

#[test]
fn a_refusal_goes_stale_when_the_draft_moves_on_but_a_made_ticket_stays() {
    use prw_window::draft::Said;
    use prw_window::draftstate::DraftState;
    let (prw, _) = Watching::new();
    let prw = prw.tool_read_answers(
        "/api/newticket/draft",
        vec![draft(|_| {}), draft(|body| body["version"] = json!(3))],
    );
    let mut state = DraftState::default();
    state.read(&prw, "ab12cd34");
    state.poll(&prw, Some("ab12cd34"), 0.0, false);
    state.said = Some(Said::refused("Jira refused."));
    state.read(&prw, "ab12cd34");
    state.poll(&prw, Some("ab12cd34"), 1.0, false);
    assert!(
        state.said.is_none(),
        "the draft changed: an old refusal says nothing now"
    );

    state.said = Some(Said {
        ok: true,
        message: "SHOP-1 created.".into(),
        ..Said::default()
    });
    state.read(&prw, "ab12cd34");
    state.poll(&prw, Some("ab12cd34"), 2.0, false);
    assert!(state.is_created());
}

#[test]
fn undo_in_the_draft_takes_back_the_change_the_session_made() {
    let (prw, seen) = Watching::new();
    // the chat's thread has no changed line of its own, so the only Undo is the draft's
    let mut quiet: Value = serde_json::from_str(common::watching::CHAT_WORLD).unwrap();
    quiet["messages"]
        .as_array_mut()
        .unwrap()
        .retain(|message| message["kind"] != "changed");
    let prw = prw.tool_read_answers(
        "/api/chat",
        vec![Told {
            ok: true,
            body: quiet,
        }],
    );
    let mut harness = drafted("draft-undo.json", prw);
    harness.get_by_label("Open \u{203a}").click();
    harness.run_steps(8);
    harness.state_mut().state.chat.draft.noted = 0;
    harness.run_steps(3);
    harness.get_by_label("Updated 14:33");
    harness.get_by_label("Undo").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/undo"),
        vec![json!({"id": "ab12cd34", "n": 3})]
    );
}

#[test]
fn a_frame_with_only_the_draft_on_screen_asks_for_no_frame_at_once() {
    let (prw, _) = Watching::new();
    let mut harness = drafted("draft-alone-wait.json", prw);
    harness.state_mut().focus_pane(Pane::Draft);
    harness.state_mut().close_pane(Pane::Chat);
    harness.run_steps(4);
    assert!(harness.state().on_screen(Pane::Draft));
    assert!(!harness.state().on_screen(Pane::Chat));
    let later = harness.ctx.input(|i| i.time) + 60.0;
    harness.input_mut().time = Some(later);
    harness.run_steps(6);
    let delay = harness
        .output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .expect("root viewport output")
        .repaint_delay;
    assert!(
        delay > Duration::ZERO,
        "the chat is not read while only the draft shows, so it has no wait due: {delay:?}"
    );
}

#[test]
fn a_new_tickets_draft_is_read_with_its_words_and_its_body() {
    common::watching::fix_clock();
    let world: Value = serde_json::from_str(CHAT_DRAFT_WORLD).unwrap();
    let draft = Draft::parse(&world).expect("a valid draft");
    let words = &draft.words;
    assert_eq!(
        words.under,
        "Task in SHOP, under SHOP-4100 \u{b7} relates to SHOP-4664"
    );
    assert_eq!(words.place, "\u{b7} Task under SHOP-4100");
    assert_eq!(words.press, "Create it");
    assert_eq!(words.needs, "");
    assert_eq!(words.updated, "Updated 14:33");
    assert_eq!(words.removes, ["Remove relates to SHOP-4664"]);
    assert!(!draft.blocks.is_empty());
}

#[test]
fn an_edits_draft_is_read_with_its_words_and_no_blocks() {
    common::watching::fix_clock();
    let diff: Value = serde_json::from_str(include_str!("worlds/draft-diff.json")).unwrap();
    let mut world: Value = serde_json::from_str(CHAT_DRAFT_WORLD).unwrap();
    world["mode"] = json!("edit");
    world["key"] = json!("SHOP-4987");
    world["missing"] = json!(["Team"]);
    world["body"] = diff["body"].clone();
    world["diff"] = diff["diff"].clone();
    let draft = Draft::parse(&world).expect("a valid draft");
    assert_eq!(draft.words.place, "\u{b7} Changing SHOP-4987");
    assert_eq!(draft.words.press, "Update SHOP-4987");
    assert_eq!(
        draft.words.needs,
        "Jira still needs: Team. Ask for it in the chat."
    );
    assert!(draft.blocks.is_empty());
}
