use crate::common;

use crate::common::Told;
use common::watching::{window, Seen, Watching, CHAT_DRAFT_WORLD};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::draft::Draft;
use prw_window::pane::Pane;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn drafted(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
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
        body["key"] = json!("SHOP-8661");
        body["lines"] = json!(["Changing SHOP-8661"]);
        body["before"] = json!({"summary": "Retry a request", "body": "# Retry"});
    })
}

fn answer(ok: bool, body: Value) -> Told {
    Told { ok, body }
}

fn gone() -> Told {
    answer(
        false,
        json!({"ok": false, "message": "That draft is not there any more."}),
    )
}

fn made(prw: Watching) -> Watching {
    let mut reads = vec![draft(|_| {})];
    reads.extend((0..200).map(|_| gone()));
    prw.tool_read_answers("/api/newticket/draft", reads)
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
    harness.get_by_label("\u{b7} Task under SHOP-8204");
    harness.get_by_label("Close the payment check when an order is voided");
    harness.get_by_label("Jira still needs: Team. Ask for it in the chat.");
    harness.get_by_label("Create it");
    assert!(!shown(&harness, "Create in Jira\u{2026}"));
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
    assert!(!shown(
        &harness,
        "Draft 2 \u{b7} Task \u{b7} \"Close the payment check when an order is voided\" \u{b7} 6 criteria"
    ));
    assert!(!shown(&harness, "Create in Jira\u{2026}"));
}

#[test]
fn create_it_posts_once_with_the_version_you_saw_and_the_made_ticket_replaces_the_row() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/newticket/create",
        vec![answer(
            true,
            json!({"ok": true, "message": "SHOP-8933 created.", "link": "https://example.test/browse/SHOP-8933"}),
        )],
    );
    let mut harness = drafted("draft-create.json", made(prw));
    harness.get_by_label("Create it").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/create"),
        vec![json!({"chat": "ab12cd34", "version": 2})]
    );
    harness.get_by_label("SHOP-8933 created.");
    harness.get_by_label("Open in Jira");
    assert!(
        !shown(&harness, "Create it"),
        "a made ticket has no button to make it again"
    );
}

#[test]
fn a_possible_duplicate_asks_create_anyway_and_that_press_says_so() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/newticket/create",
        vec![
            answer(
                false,
                json!({"ok": false, "duplicate": "SHOP-8315", "message": "SHOP-8315 looks close. Create anyway?"}),
            ),
            answer(true, json!({"ok": true, "message": "SHOP-8946 created."})),
        ],
    );
    let mut reads = vec![draft(|_| {}), draft(|_| {})];
    reads.extend((0..200).map(|_| gone()));
    let mut harness = drafted(
        "draft-duplicate.json",
        prw.tool_read_answers("/api/newticket/draft", reads),
    );
    harness.get_by_label("Create it").click();
    harness.run_steps(8);
    harness.get_by_label("SHOP-8315 looks close. Create anyway?");
    harness.get_by_label("Create anyway").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/create"),
        vec![
            json!({"chat": "ab12cd34", "version": 2}),
            json!({"chat": "ab12cd34", "version": 2, "anyway": true})
        ]
    );
    harness.get_by_label("SHOP-8946 created.");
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
    harness.get_by_label("\u{b7} Changing SHOP-8661");
    assert!(!shown(&harness, "Create it"));
    harness.get_by_label("Update SHOP-8661").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/update"),
        vec![json!({"chat": "ab12cd34", "version": 2})]
    );
    assert_eq!(
        posted(&seen, "/api/newticket/create"),
        Vec::<serde_json::Value>::new()
    );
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
    harness.get_by_label("relates to SHOP-8600");
    harness.get_by_label("Copied from SHOP-8441");
    harness.get_by_label("Remove relates to SHOP-8600").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/unlink"),
        vec![json!({"chat": "ab12cd34", "version": 2, "key": "SHOP-8600"})]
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
    harness
        .state_mut()
        .state
        .chats
        .current_mut()
        .unwrap()
        .draft
        .title
        .clear();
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

    harness
        .state_mut()
        .state
        .chats
        .current_mut()
        .unwrap()
        .draft
        .title
        .clear();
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
}

fn polled(state: &mut prw_window::draftstate::DraftState, prw: &Watching, now: f64) {
    state.read(prw, "ab12cd34");
    state.poll(prw, Some("ab12cd34"), now, false);
}

#[test]
fn a_made_ticket_gives_way_to_the_next_draft() {
    use prw_window::draftstate::DraftState;
    let (prw, _) = Watching::new();
    let prw = prw
        .tool_read_answers(
            "/api/newticket/draft",
            vec![
                draft(|_| {}),
                gone(),
                draft(|body| {
                    body["version"] = json!(1);
                    body["ready"] = json!(false);
                }),
                draft(|body| body["version"] = json!(1)),
            ],
        )
        .tool_post_answers(
            "/api/newticket/create",
            vec![answer(
                true,
                json!({"ok": true, "message": "SHOP-1 created."}),
            )],
        );
    let mut state = DraftState::default();
    polled(&mut state, &prw, 0.0);
    state.create(&prw, "ab12cd34", false);
    state.poll(&prw, None, 1.0, false);
    assert!(state.is_created());
    polled(&mut state, &prw, 2.0);
    assert!(state.is_created(), "no draft: the made ticket stays");
    polled(&mut state, &prw, 3.0);
    assert!(state.is_created(), "a draft not ready: it stays");
    polled(&mut state, &prw, 4.0);
    assert!(!state.is_created(), "the next draft has its own Create");
    assert!(state.is_ready());
}

#[test]
fn the_draft_is_read_again_after_create() {
    use prw_window::draftstate::DraftState;
    let (prw, _) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/newticket/create",
        vec![answer(
            true,
            json!({"ok": true, "message": "SHOP-1 created."}),
        )],
    );
    let mut state = DraftState::default();
    polled(&mut state, &prw, 0.0);
    state.create(&prw, "ab12cd34", false);
    state.poll(&prw, None, 1.0, false);
    state.poll(&prw, Some("ab12cd34"), 2.0, true);
    state.poll(&prw, Some("ab12cd34"), 3.0, true);
    assert!(state.is_created() || state.is_ready());
    assert!(state.next_wait(4.0, true, true).is_some());
}

#[test]
fn an_empty_draft_row_is_not_drawn() {
    let (prw, _) = Watching::new();
    let mut thread: Value = serde_json::from_str(common::watching::CHAT_WORLD).unwrap();
    thread["messages"].as_array_mut().unwrap().push(json!({
        "n": 90, "who": "session", "kind": "draft", "text": "",
        "fields": {"label": "Draft 0 \u{b7} Task \u{b7} \"\"", "version": 0}
    }));
    let prw = prw.tool_read_answers(
        "/api/chat",
        vec![Told {
            ok: true,
            body: thread,
        }],
    );
    let harness = drafted("draft-empty.json", prw);
    assert!(
        harness
            .query_all_by_label_contains("Draft 0")
            .next()
            .is_none(),
        "an empty draft makes no card"
    );
}

#[test]
fn undo_in_the_draft_takes_back_the_change_the_session_made() {
    let (prw, seen) = Watching::new();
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
    harness
        .state_mut()
        .state
        .chats
        .current_mut()
        .unwrap()
        .draft
        .noted = 0;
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
        "Task in SHOP, under SHOP-8204 \u{b7} relates to SHOP-8600"
    );
    assert_eq!(words.place, "\u{b7} Task under SHOP-8204");
    assert_eq!(words.press, "Create it");
    assert_eq!(words.needs, "");
    assert_eq!(words.updated, "Updated 14:33");
    assert_eq!(words.removes, ["Remove relates to SHOP-8600"]);
    assert_ne!(draft.blocks, []);
}

#[test]
fn an_edits_draft_is_read_with_its_words_and_no_blocks() {
    common::watching::fix_clock();
    let diff: Value = serde_json::from_str(include_str!("worlds/draft-diff.json")).unwrap();
    let mut world: Value = serde_json::from_str(CHAT_DRAFT_WORLD).unwrap();
    world["mode"] = json!("edit");
    world["key"] = json!("SHOP-8661");
    world["missing"] = json!(["Team"]);
    world["body"] = diff["body"].clone();
    world["diff"] = diff["diff"].clone();
    let draft = Draft::parse(&world).expect("a valid draft");
    assert_eq!(draft.words.place, "\u{b7} Changing SHOP-8661");
    assert_eq!(draft.words.press, "Update SHOP-8661");
    assert_eq!(
        draft.words.needs,
        "Jira still needs: Team. Ask for it in the chat."
    );
    assert_eq!(draft.blocks, []);
}

fn written_gone() -> Told {
    answer(
        false,
        json!({"ok": false, "message": "That draft is not there.",
            "written": {"message": "SHOP-8933 created.", "link": "https://example.test/browse/SHOP-8933"}}),
    )
}

#[test]
fn the_draft_row_shows_in_a_clean_chat_and_a_pr_chat() {
    let pr_chat = ChatUse {
        args: json!({"pr": "orders#169"}),
        title: "Chat \u{b7} orders#169".into(),
    };
    for using in [ChatUse::clean(), pr_chat] {
        let (prw, _) = Watching::new();
        let mut harness = window("draft-any-chat.json", prw);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().open_chat(using.clone());
        harness.run_steps(10);

        assert!(shown(&harness, "Create it"), "{using:?}");
    }
}

#[test]
fn a_ticket_made_by_a_typed_create_reads_as_created_with_open_in_jira() {
    let (prw, seen) = Watching::new();
    let reads = (0..200).map(|_| written_gone()).collect();
    let harness = drafted(
        "draft-typed-create.json",
        prw.tool_read_answers("/api/newticket/draft", reads),
    );

    harness.get_by_label("SHOP-8933 created.");
    harness.get_by_label("Open in Jira");
    assert!(!shown(&harness, "Create it"));
    assert_eq!(posted(&seen, "/api/newticket/create"), Vec::<Value>::new());
}

#[test]
fn a_new_draft_replaces_the_row_of_a_typed_create() {
    use prw_window::draftstate::DraftState;
    let (prw, _) = Watching::new();
    let prw = prw.tool_read_answers(
        "/api/newticket/draft",
        vec![
            draft(|_| {}),
            written_gone(),
            draft(|body| body["version"] = json!(1)),
        ],
    );
    let mut state = DraftState::default();
    polled(&mut state, &prw, 0.0);
    polled(&mut state, &prw, 1.0);
    assert!(state.is_created(), "the typed create reads as made");
    assert_eq!(
        state.said.as_ref().map(|said| said.message.as_str()),
        Some("SHOP-8933 created.")
    );
    polled(&mut state, &prw, 2.0);
    assert!(!state.is_created(), "the next draft has its own Create");
    assert!(state.is_ready());
}

#[test]
fn discard_posts_once_and_clears_the_draft_row() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/newticket/discard",
        vec![answer(true, json!({"ok": true}))],
    );
    let mut harness = drafted("draft-discard.json", made(prw));
    harness.get_by_label("Discard").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/discard"),
        vec![json!({"chat": "ab12cd34", "version": 2})]
    );
    assert!(!shown(&harness, "Create it"));
    assert!(!shown(&harness, "Discard"));
}

#[test]
fn discard_from_the_draft_pane_closes_the_pane_and_clears_the_row() {
    let (prw, seen) = Watching::new();
    let mut reads = vec![draft(|_| {}), draft(|_| {})];
    reads.extend((0..200).map(|_| gone()));
    let prw = prw
        .tool_read_answers("/api/newticket/draft", reads)
        .tool_post_answers(
            "/api/newticket/discard",
            vec![answer(true, json!({"ok": true}))],
        );
    let mut harness = drafted("draft-pane-discard.json", prw);
    harness.get_by_label("Open \u{203a}").click();
    harness.run_steps(4);
    assert!(harness.state().frame.on_screen(Pane::Draft));
    harness.get_all_by_label("Discard").last().unwrap().click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/discard"),
        vec![json!({"chat": "ab12cd34", "version": 2})]
    );
    assert!(!harness.state().frame.on_screen(Pane::Draft));
    assert!(!shown(&harness, "Create it"));
}

#[test]
fn a_file_link_in_the_draft_body_opens_through_prw_and_says_when_it_could_not() {
    let plan = std::env::temp_dir().join(format!("prw-chatdraft-file-{}.md", std::process::id()));
    std::fs::write(&plan, "x").unwrap();
    let (prw, seen) = Watching::new();
    let linked =
        draft(|body| body["body"] = json!(format!("[the plan](file://{})", plan.display())));
    let mut harness = drafted(
        "draft-file.json",
        prw.tool_read_answers("/api/newticket/draft", vec![linked]),
    );
    harness.state_mut().focus_pane(Pane::Draft);
    harness.run_steps(6);
    harness.get_by_label("the plan").click();
    harness.run_steps(4);
    assert_eq!(seen.lock().unwrap().opened, std::slice::from_ref(&plan));
    let why = prw_core::OpenError::OpenerFailed(plan).to_string();
    let held = seen
        .lock()
        .unwrap()
        .held_opens
        .pop()
        .expect("an open on its way");
    held.send(Err(why.clone())).unwrap();
    harness.run_steps(4);
    harness.get_by_label(&why);
}
