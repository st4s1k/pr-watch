use crate::common;
use common::label_shown;

use crate::common::painted::{find, frame_around, painted, within, Painted};
use crate::common::Told;
use common::watching::{answer_open, posted, window, window_sized, Watching, CHAT_DRAFT_WORLD};
use eframe::egui::{self, Role, Shape};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::theme;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::draft::Draft;
use prw_window::pane::Pane;
use serde_json::{json, Value};
use std::time::Duration;

const WINDOW: f32 = 1400.0;
const WIDTHS: [f32; 2] = [800.0, 1100.0];

fn drafted(name: &str, prw: Watching) -> Harness<'static, App> {
    drafted_at(name, WINDOW, prw)
}

fn drafted_at(name: &str, width: f32, prw: Watching) -> Harness<'static, App> {
    let mut harness = window_sized(name, prw, egui::vec2(width, 900.0));
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    harness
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

#[test]
fn the_row_above_the_box_names_the_draft_and_what_jira_still_needs() {
    let (prw, _) = Watching::new();
    let missing = draft(|body| body["missing"] = json!(["Team"]));
    let harness = drafted(
        "draft-row.json",
        prw.tool_read_answers("/api/newticket/draft", vec![missing]),
    );
    harness.get_by_label("Create in Jira");
    harness.get_by_label("Task under SHOP-8204");
    harness.get_by_label("Close the payment check when an order is voided");
    harness.get_by_label("Jira still needs: Team. Ask for it in the chat.");
    harness.get_by_label("Create it");
    assert!(!label_shown(&harness, "Create in Jira\u{2026}"));
}

#[test]
fn a_draft_the_session_has_not_shown_yet_has_no_row() {
    let (prw, seen) = Watching::new();
    let quiet = draft(|body| body["ready"] = json!(false));
    let harness = drafted(
        "draft-quiet.json",
        prw.tool_read_answers("/api/newticket/draft", vec![quiet]),
    );
    assert!(
        seen.lock()
            .unwrap()
            .tool_reads
            .iter()
            .any(|path| path.starts_with("/api/newticket/draft")),
        "the draft was read"
    );
    assert!(label_shown(&harness, "Message"), "the chat box is drawn");
    assert!(!label_shown(&harness, "Create it"));
    assert!(!label_shown(
        &harness,
        "Draft 2 \u{b7} Task \u{b7} \"Close the payment check when an order is voided\" \u{b7} 6 criteria"
    ));
    assert!(!label_shown(&harness, "Create in Jira\u{2026}"));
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
        !label_shown(&harness, "Create it"),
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
    harness.get_by_label("Changing SHOP-8661");
    assert!(!label_shown(&harness, "Create it"));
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
        "Edit the title here and take a link off with \u{d7}. Change the rest in the chat.",
    );
    harness.get_by_role_and_label(egui::accesskit::Role::Label, "SHOP-8600");
    assert!(
        !label_shown(&harness, "relates to SHOP-8600"),
        "the field's name already says it"
    );
    harness.get_by_label("Copied from SHOP-8441");
    harness.get_by_label("Remove relates to SHOP-8600").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/unlink"),
        vec![json!({"chat": "ab12cd34", "version": 2, "key": "SHOP-8600"})]
    );
    assert!(
        label_shown(&harness, "Message"),
        "the chat stays beside the draft and usable"
    );
    assert!(!label_shown(&harness, "That link is not there."));
}

#[test]
fn a_link_the_draft_could_not_drop_stays_and_says_why() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_post_answers(
        "/api/newticket/unlink",
        vec![answer(
            false,
            json!({"ok": false, "message": "That link is not there."}),
        )],
    );
    let mut harness = drafted("draft-unlink-refused.json", prw);
    harness.get_by_label("Open \u{203a}").click();
    harness.run_steps(8);
    harness.get_by_label("Remove relates to SHOP-8600").click();
    harness.run_steps(8);
    assert_eq!(posted(&seen, "/api/newticket/unlink").len(), 1);
    assert!(label_shown(&harness, "That link is not there."));
    harness.get_by_role_and_label(egui::accesskit::Role::Label, "SHOP-8600");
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
        label_shown(&harness, "A title cannot be empty."),
        "the row and the view both say it"
    );
}

fn opened(name: &str, prw: Watching) -> Harness<'static, App> {
    opened_at(name, WINDOW, prw)
}

fn opened_at(name: &str, width: f32, prw: Watching) -> Harness<'static, App> {
    let mut harness = drafted_at(name, width, prw);
    harness.get_by_label("Open \u{203a}").click();
    harness.run_steps(8);
    harness
}

fn typed_title<'a>(harness: &'a mut Harness<'static, App>) -> &'a mut String {
    let chats = &mut harness.state_mut().state.chats;
    &mut chats.current_mut().unwrap().draft.title
}

fn title_to_type(harness: &Harness<'static, App>) -> f32 {
    let title = harness.get_by_label("Title").rect();
    harness.get_by_label("Type").rect().top() - title.top()
}

#[test]
fn the_note_of_a_draft_with_no_link_and_of_an_edit_says_what_the_chat_can_change() {
    let unlinked = draft(|body| body["links"] = json!([]));
    for (name, read, note) in [
        (
            "draft-note-unlinked.json",
            unlinked,
            "Edit the title here. Change the rest in the chat.",
        ),
        (
            "draft-note-edit.json",
            edit(),
            "Edit the title here. Change the description and the sprint in the chat.",
        ),
    ] {
        let (prw, _) = Watching::new();
        let harness = opened(
            name,
            prw.tool_read_answers("/api/newticket/draft", vec![read]),
        );
        harness.get_by_label(note);
        assert!(
            harness
                .query_all_by_label_contains("take a link off")
                .next()
                .is_none(),
            "{name}: no link is shown, so no \u{d7} is named"
        );
    }
}

#[test]
fn a_link_of_another_kind_keeps_its_words() {
    let (prw, _) = Watching::new();
    let blocked = draft(|body| {
        body["links"] = json!(["is blocked by SHOP-12", "relates to old SHOP-13"]);
    });
    let harness = opened(
        "draft-blocked.json",
        prw.tool_read_answers("/api/newticket/draft", vec![blocked]),
    );
    harness.get_by_label("is blocked by SHOP-12");
    harness.get_by_label("relates to old SHOP-13");
    harness.get_by_label("Remove is blocked by SHOP-12");
    harness.get_by_label("Links");
    assert!(harness.query_by_label("Relates to").is_none());
}

#[test]
fn links_that_all_relate_stand_under_relates_to_by_their_keys() {
    let (prw, _) = Watching::new();
    let harness = opened("draft-relates.json", prw);
    harness.get_by_label("Relates to");
    harness.get_by_role_and_label(egui::accesskit::Role::Label, "SHOP-8600");
}

#[test]
fn the_drafts_foot_names_the_press_that_writes_jira() {
    for (name, read, words) in [
        (
            "draft-foot-new.json",
            draft(|_| {}),
            "Nothing goes to Jira before Create it.",
        ),
        (
            "draft-foot-edit.json",
            edit(),
            "Nothing goes to Jira before Update SHOP-8661.",
        ),
    ] {
        let (prw, _) = Watching::new();
        let harness = opened(
            name,
            prw.tool_read_answers("/api/newticket/draft", vec![read]),
        );
        assert!(label_shown(&harness, words), "{name}: {words}");
    }
}

#[test]
fn an_edit_names_the_old_title_only_when_the_title_changes() {
    let same = || {
        let mut told = edit();
        told.body["before"]["summary"] = told.body["summary"].clone();
        told
    };
    for (name, read, named) in [
        ("draft-was-other.json", edit(), true),
        ("draft-was-same.json", same(), false),
    ] {
        let (prw, _) = Watching::new();
        let harness = opened(
            name,
            prw.tool_read_answers("/api/newticket/draft", vec![read]),
        );
        let was = harness
            .query_all_by_label_contains("Was: ")
            .next()
            .is_some();
        assert_eq!(was, named, "{name}");
    }
}

#[test]
fn a_drafts_fields_stand_twice_as_far_apart_as_a_name_and_its_value() {
    let (prw, _) = Watching::new();
    let harness = opened("draft-field-gaps.json", prw);
    let kind = harness.get_by_label("Type").rect();
    let value = harness
        .query_all_by_label("Task")
        .map(|node| node.rect())
        .filter(|rect| rect.top() > kind.top())
        .min_by(|one, other| one.top().total_cmp(&other.top()))
        .expect("the type's value is below its name");
    let next = harness.get_by_label("Epic").rect();
    let (inside, between) = (value.top() - kind.bottom(), next.top() - value.bottom());
    assert!(
        between >= inside * 2.0,
        "{inside} inside, {between} between"
    );
}

#[test]
fn the_draft_rows_presses_stand_apart_from_its_title() {
    let (prw, _) = Watching::new();
    let harness = drafted("draft-row-gap.json", prw);
    let title = harness
        .get_by_label("Close the payment check when an order is voided")
        .rect();
    let open = harness.get_by_label("Open \u{203a}").rect();
    assert!(
        open.top() - title.bottom() >= theme::SMALL_GAP - 0.5,
        "{title:?} {open:?}"
    );
}

#[test]
fn discard_is_red_on_the_row_as_in_the_draft() {
    let (prw, _) = Watching::new();
    let harness = drafted("draft-row-danger.json", prw);
    let discard = harness.get_by_label("Discard").rect();
    assert_eq!(
        crate::common::words_ink_in(&harness, "Discard", discard),
        Some(theme::SPRING_NIGHT.red),
        "Discard on the draft's row"
    );
}

#[test]
fn a_long_title_wraps_over_two_rows_grows_to_six_and_then_scrolls() {
    let (prw, _) = Watching::new();
    let mut harness = opened("draft-long-title.json", prw);
    let row = harness
        .ctx
        .fonts_mut(|fonts| fonts.row_height(&theme::regular(theme::BODY)))
        .round();
    let margins = harness.ctx.global_style().spacing.button_padding.y * 2.0;

    *typed_title(&mut harness) = "Short".into();
    harness.run_steps(4);
    let short = harness.get_by_label("Title").rect().height();
    let gap = title_to_type(&harness) - short;
    assert!(short >= row * 2.0, "two rows at least: {short}, row {row}");

    *typed_title(&mut harness) = "Close the payment check ".repeat(5);
    harness.run_steps(4);
    let long = title_to_type(&harness) - gap;
    assert!(long >= row * 2.0, "two rows at least: {long}, row {row}");

    *typed_title(&mut harness) = "Close the payment check ".repeat(25);
    harness.run_steps(4);
    let capped = title_to_type(&harness) - gap;
    assert!(
        capped > row * 5.0 && capped <= row * 6.0 + margins + 1.0,
        "six rows at most: {capped}, row {row}"
    );
    assert!(
        harness.get_by_label("Title").rect().height() > capped + row,
        "the rest scrolls inside"
    );
}

struct TitleBox {
    rows: usize,
    height: f32,
    edge: egui::Rect,
    text: egui::Rect,
    above: f32,
    below: f32,
}

impl TitleBox {
    fn with_rows(harness: &mut Harness<'static, App>, rows: usize) -> Self {
        let words = |times| "a ".repeat(times).trim_end().to_string();
        let mut lo = 1usize;
        let mut hi = 1usize;
        loop {
            let one = Self::of(harness, &words(hi));
            if one.rows == rows {
                return one;
            }
            if one.rows > rows {
                break;
            }
            assert!(hi < 2048, "no title takes {rows} lines");
            lo = hi + 1;
            hi *= 2;
        }
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let one = Self::of(harness, &words(mid));
            if one.rows == rows {
                return one;
            }
            if one.rows < rows {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let one = Self::of(harness, &words(lo));
        assert_eq!(one.rows, rows, "no title takes {rows} lines");
        one
    }

    fn of(harness: &mut Harness<'static, App>, title: &str) -> Self {
        *typed_title(harness) = title.into();
        harness.run_steps(4);
        let field = harness.get_by_label("Title").rect();
        let shapes = &harness.output().shapes;
        let edge = shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(drawn)
                    if !drawn.stroke.is_empty() && drawn.rect.contains(field.left_top()) =>
                {
                    (drawn.rect.width() <= field.width() + 1.0).then_some(drawn.rect)
                }
                _ => None,
            })
            .expect("the title's box");
        assert!(
            harness.get_by_label("Type").rect().top() >= edge.bottom(),
            "the box of {title:?} runs over the next field"
        );
        let text = painted(harness)
            .into_iter()
            .find(|text| text.words == title && edge.contains(text.rect.min))
            .expect("the title's text");
        let shown = &text.rows[..text.rows.len().min(6)];
        TitleBox {
            rows: text.lines,
            height: edge.height(),
            edge,
            text: text.rect,
            above: shown[0].rect.top() - edge.top(),
            below: edge.bottom() - shown[shown.len() - 1].rect.bottom(),
        }
    }
}

#[test]
fn the_titles_box_keeps_the_same_space_above_its_first_line_and_below_its_last() {
    let (prw, _) = Watching::new();
    let mut harness = opened("draft-title-space.json", prw);
    let boxes = [1, 2, 6, 7].map(|rows| TitleBox::with_rows(&mut harness, rows));
    let uneven: Vec<_> = boxes
        .iter()
        .filter(|one| (one.above - one.below).abs() > 0.5)
        .map(|one| (one.rows, one.above, one.below))
        .collect();
    assert_eq!(uneven, [], "lines, space above, space below");
    let [one, two, six, seven] = boxes.map(|one| one.height);
    assert!((one - two).abs() < 1.0, "two rows at least: {one}, {two}");
    assert!(six > two + 40.0, "four more rows grow it: {two}, {six}");
    assert!((six - seven).abs() < 0.5, "a seventh scrolls: {seven}");
}

#[test]
fn enter_ends_a_long_title_with_no_line_break_in_it() {
    let (prw, seen) = Watching::new();
    let mut harness = opened("draft-title-enter.json", prw);
    typed_title(&mut harness).clear();
    harness.get_by_label("Title").click();
    harness.run_steps(2);
    let words = "Close the payment check of a voided order, and say in its history who voided it";
    harness.get_by_label("Title").type_text(words);
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(1);
    assert_eq!(typed_title(&mut harness), words);
    harness.run_steps(7);
    assert_eq!(
        posted(&seen, "/api/newticket/title"),
        vec![json!({"chat": "ab12cd34", "version": 2, "summary": words})]
    );
    assert!(!harness.get_by_label("Title").is_focused());
}

#[test]
fn a_line_break_in_a_pasted_title_becomes_a_space() {
    let (prw, seen) = Watching::new();
    let mut harness = opened("draft-title-paste.json", prw);
    typed_title(&mut harness).clear();
    harness.get_by_label("Title").click();
    harness.run_steps(2);
    harness.event(egui::Event::Paste(
        "Close the check\nof a voided order".into(),
    ));
    harness.run_steps(4);
    assert_eq!(
        typed_title(&mut harness),
        "Close the check of a voided order"
    );
    harness.key_press(egui::Key::Enter);
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/newticket/title"),
        vec![
            json!({"chat": "ab12cd34", "version": 2, "summary": "Close the check of a voided order"})
        ]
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
    let draft = Draft::from_answer(serde_json::from_value(world).expect("a valid draft"));
    let words = &draft.words;
    assert_eq!(words.under, "Task in SHOP");
    assert_eq!(words.place, "Task under SHOP-8204");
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
    let draft = Draft::from_answer(serde_json::from_value(world).expect("a valid draft"));
    assert_eq!(draft.words.place, "Changing SHOP-8661");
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

        assert!(label_shown(&harness, "Create it"), "{using:?}");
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
    assert!(!label_shown(&harness, "Create it"));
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

const QUESTION: &str = "Discard this draft?";
const GOES: &str =
    "\"Close the payment check when an order is voided\" goes, with its text and its link: \
     relates to SHOP-8600. This cannot be undone.";

fn discarding(prw: Watching) -> Watching {
    prw.tool_post_answers(
        "/api/newticket/discard",
        vec![answer(true, json!({"ok": true}))],
    )
}

fn gone_after_two_reads(prw: Watching) -> Watching {
    let mut reads = vec![draft(|_| {}), draft(|_| {})];
    reads.extend((0..200).map(|_| gone()));
    discarding(prw).tool_read_answers("/api/newticket/draft", reads)
}

fn asked(harness: &mut Harness<'static, App>) {
    harness.get_by_label("Discard").click();
    harness.run_steps(4);
    harness.get_by_label(QUESTION);
}

fn say_yes(harness: &mut Harness<'static, App>) {
    harness.get_by_label(QUESTION);
    harness.get_all_by_label("Discard").last().unwrap().click();
    harness.run_steps(8);
}

fn shown_count(harness: &Harness<'static, App>, label: &str) -> usize {
    harness.query_all_by_label(label).count()
}

#[test]
fn discard_on_the_card_asks_first_and_names_what_goes() {
    let (prw, seen) = Watching::new();
    let mut harness = drafted("draft-discard-asks.json", prw);
    asked(&mut harness);
    harness.get_by_label(GOES);
    assert!(harness.get_by_label("Cancel").accesskit_node().is_focused());
    assert_eq!(posted(&seen, "/api/newticket/discard"), Vec::<Value>::new());
    harness.get_by_label("Create it");
}

#[test]
fn the_question_of_a_draft_with_no_title_and_no_links_says_so() {
    let (prw, _) = Watching::new();
    let bare = draft(|body| {
        body["summary"] = json!("");
        body["links"] = json!([]);
    });
    let mut harness = drafted(
        "draft-discard-bare.json",
        prw.tool_read_answers("/api/newticket/draft", vec![bare]),
    );
    asked(&mut harness);
    harness.get_by_label("\"(no title yet)\" goes, with its text. This cannot be undone.");
}

#[test]
fn the_question_names_every_link_that_goes() {
    let (prw, _) = Watching::new();
    let linked = draft(|body| {
        body["summary"] = json!("Retry a request");
        body["links"] = json!(["relates to SHOP-8600", "blocks SHOP-8601"]);
    });
    let mut harness = drafted(
        "draft-discard-links.json",
        prw.tool_read_answers("/api/newticket/draft", vec![linked]),
    );
    asked(&mut harness);
    harness.get_by_label(
        "\"Retry a request\" goes, with its text and its links: relates to SHOP-8600, \
         blocks SHOP-8601. This cannot be undone.",
    );
}

#[test]
fn cancel_and_escape_keep_the_draft() {
    for escape in [false, true] {
        let (prw, seen) = Watching::new();
        let mut harness = drafted(&format!("draft-discard-no-{escape}.json"), prw);
        asked(&mut harness);
        if escape {
            harness.key_press(egui::Key::Escape);
        } else {
            harness.get_by_label("Cancel").click();
        }
        harness.run_steps(8);
        assert!(!label_shown(&harness, QUESTION), "escape: {escape}");
        assert_eq!(
            posted(&seen, "/api/newticket/discard"),
            Vec::<Value>::new(),
            "escape: {escape}"
        );
        harness.get_by_label("Create it");
    }
}

#[test]
fn discard_posts_once_and_clears_the_draft_row() {
    let (prw, seen) = Watching::new();
    let mut harness = drafted("draft-discard.json", gone_after_two_reads(prw));
    asked(&mut harness);
    say_yes(&mut harness);
    assert_eq!(
        posted(&seen, "/api/newticket/discard"),
        vec![json!({"chat": "ab12cd34", "version": 2})]
    );
    assert!(!label_shown(&harness, "Create it"));
    assert!(!label_shown(&harness, "Discard"));
}

#[test]
fn discard_from_the_draft_pane_closes_the_pane_and_clears_the_row() {
    let (prw, seen) = Watching::new();
    let mut harness = drafted("draft-pane-discard.json", gone_after_two_reads(prw));
    harness.get_by_label("Open \u{203a}").click();
    harness.run_steps(4);
    assert!(harness.state().frame.on_screen(Pane::Draft));
    asked(&mut harness);
    assert!(
        harness.state().frame.on_screen(Pane::Draft),
        "the pane stays until the yes"
    );
    say_yes(&mut harness);
    assert_eq!(
        posted(&seen, "/api/newticket/discard"),
        vec![json!({"chat": "ab12cd34", "version": 2})]
    );
    assert!(!harness.state().frame.on_screen(Pane::Draft));
    assert!(!label_shown(&harness, "Create it"));
}

#[test]
fn the_yes_discards_the_draft_that_was_asked_about_though_another_chat_is_picked() {
    let (prw, seen) = Watching::new();
    let mut harness = drafted("draft-discard-two-chats.json", discarding(prw));
    asked(&mut harness);
    harness.state_mut().open_chat(ChatUse {
        args: json!({"pr": "orders#169"}),
        title: "Chat \u{b7} orders#169".into(),
    });
    harness.run_steps(4);
    harness.state_mut().state.chats.current_mut().unwrap().id = Some("ef56ab78".into());
    harness.run_steps(8);
    let chats = &harness.state().state.chats;
    assert_eq!(chats.picked, 1);
    assert!(
        chats.tabs[1].draft.is_ready(),
        "the picked chat has a draft of its own"
    );
    harness.state_mut().focus_pane(Pane::Draft);
    harness.run_steps(4);
    say_yes(&mut harness);
    assert_eq!(
        posted(&seen, "/api/newticket/discard"),
        vec![json!({"chat": "ab12cd34", "version": 2})]
    );
    assert!(
        harness.state().on_screen(Pane::Draft),
        "the pane shows the picked chat's draft, which stays"
    );
}

fn then_reads(prw: Watching, later: impl Fn() -> Told) -> Watching {
    let mut reads = vec![draft(|_| {})];
    reads.extend((0..200).map(|_| later()));
    discarding(prw).tool_read_answers("/api/newticket/draft", reads)
}

#[test]
fn a_draft_replaced_while_the_question_stands_is_not_discarded_but_asked_about() {
    type Change = fn(&mut Value);
    let changes: [(&str, Change, &str, i64); 3] = [
        (
            "title",
            |body| body["summary"] = json!("Retry a request"),
            "\"Retry a request\" goes, with its text and its link: relates to SHOP-8600. \
             This cannot be undone.",
            2,
        ),
        (
            "links",
            |body| body["links"] = json!([]),
            "\"Close the payment check when an order is voided\" goes, with its text. \
             This cannot be undone.",
            2,
        ),
        ("version", |body| body["version"] = json!(3), GOES, 3),
    ];
    for (name, change, words, version) in changes {
        let (prw, seen) = Watching::new();
        let mut harness = drafted(
            &format!("draft-discard-new-{name}.json"),
            then_reads(prw, || draft(change)),
        );
        asked(&mut harness);
        harness.get_by_label(GOES);
        harness.run_steps(20);
        harness.get_by_label(GOES);
        say_yes(&mut harness);
        assert_eq!(
            posted(&seen, "/api/newticket/discard"),
            Vec::<Value>::new(),
            "{name}: the question named another draft"
        );
        harness.get_by_label(QUESTION);
        harness.get_by_label(words);
        assert!(harness.get_by_label("Cancel").accesskit_node().is_focused());
        say_yes(&mut harness);
        assert_eq!(
            posted(&seen, "/api/newticket/discard"),
            vec![json!({"chat": "ab12cd34", "version": version})],
            "{name}: the second yes is about the draft it names"
        );
    }
}

#[test]
fn a_ticket_made_or_a_draft_gone_while_the_question_stands_sends_nothing() {
    for (name, later) in [("made", written_gone as fn() -> Told), ("gone", gone)] {
        let (prw, seen) = Watching::new();
        let mut harness = drafted(
            &format!("draft-discard-{name}.json"),
            then_reads(prw, later),
        );
        asked(&mut harness);
        harness.state_mut().focus_pane(Pane::Draft);
        harness.run_steps(20);
        assert!(!label_shown(&harness, "Create it"), "{name}");
        say_yes(&mut harness);
        assert_eq!(
            posted(&seen, "/api/newticket/discard"),
            Vec::<Value>::new(),
            "{name}"
        );
        assert!(!label_shown(&harness, QUESTION), "{name}");
        assert_eq!(
            label_shown(&harness, "SHOP-8933 created."),
            name == "made",
            "{name}"
        );
        assert!(
            harness.state().on_screen(Pane::Draft),
            "{name}: nothing was discarded, so the pane stays"
        );
    }
}

fn press_at(harness: &mut Harness<'static, App>, pos: egui::Pos2) {
    harness.hover_at(pos);
    harness.run_steps(2);
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(2);
    }
}

#[test]
fn a_click_outside_the_question_keeps_the_draft() {
    let (prw, seen) = Watching::new();
    let mut harness = drafted("draft-discard-outside.json", prw);
    asked(&mut harness);
    press_at(&mut harness, egui::pos2(700.0, 860.0));
    harness.run_steps(4);
    assert!(!label_shown(&harness, QUESTION));
    assert_eq!(posted(&seen, "/api/newticket/discard"), Vec::<Value>::new());
    harness.get_by_label("Create it");
}

#[test]
fn a_draft_open_beside_its_chat_shows_its_presses_once() {
    let (prw, _) = Watching::new();
    let mut harness = drafted("draft-presses-once.json", prw);
    for press in ["Open \u{203a}", "Discard", "Create it"] {
        assert_eq!(shown_count(&harness, press), 1, "pane closed: {press}");
    }
    harness.get_by_label("Open \u{203a}").click();
    harness.run_steps(8);
    assert!(harness.state().on_screen(Pane::Draft));
    assert!(harness.state().on_screen(Pane::Chat));
    assert_eq!(shown_count(&harness, "Create it"), 1);
    assert_eq!(shown_count(&harness, "Discard"), 1);
    assert_eq!(shown_count(&harness, "Open \u{203a}"), 0);
    harness.get_by_label("Task under SHOP-8204");
}

#[test]
fn close_in_the_panes_foot_is_a_button_that_closes_it_and_discard_is_red() {
    let (prw, _) = Watching::new();
    let mut harness = drafted("draft-foot-close.json", prw);
    harness.state_mut().focus_pane(Pane::Draft);
    harness.run_steps(8);
    let pane = harness.state().pane_rect(Pane::Draft).unwrap();
    let foot = |role: Role, name: &str| {
        harness
            .query_all_by_role_and_label(role, name)
            .map(|node| node.rect())
            .find(|rect| pane.contains_rect(*rect))
    };
    assert_eq!(foot(Role::Link, "Close"), None);
    let close = foot(Role::Button, "Close").expect("Close is a button in the foot");
    let discard = foot(Role::Button, "Discard").expect("Discard is a button in the foot");
    assert!(close.right() <= discard.left(), "{close:?} {discard:?}");
    let red = theme::tokens(&harness.ctx).red_wash;
    let filled_red = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, Shape::Rect(shape)
            if shape.fill == red && shape.rect.center().distance(discard.center()) < 2.0)
    });
    assert!(filled_red, "Discard has no red fill at {discard:?}");
    harness
        .get_all_by_role_and_label(Role::Button, "Close")
        .find(|node| node.rect() == close)
        .unwrap()
        .click();
    harness.run_steps(4);
    assert!(!harness.state().on_screen(Pane::Draft));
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
    answer_open(&seen, Err(why.clone()));
    harness.run_steps(4);
    harness.get_by_label(&why);
}

fn pane(harness: &Harness<'static, App>) -> egui::Rect {
    harness
        .state()
        .pane_rect(Pane::Draft)
        .expect("the draft's pane")
}

fn in_pane(harness: &Harness<'static, App>) -> Vec<Painted> {
    let pane = pane(harness);
    painted(harness)
        .into_iter()
        .filter(|text| pane.contains_rect(text.rect))
        .collect()
}

fn with_its_change(harness: &mut Harness<'static, App>) {
    let chats = &mut harness.state_mut().state.chats;
    chats.current_mut().unwrap().draft.noted = 0;
    harness.run_steps(3);
}

#[test]
fn the_pane_names_the_epic_and_each_link_once() {
    for width in WIDTHS {
        let (prw, _) = Watching::new();
        let harness = opened_at(&format!("draft-once-{width}.json"), width, prw);
        let texts = in_pane(&harness);
        for key in ["SHOP-8204", "SHOP-8600"] {
            let named = texts.iter().filter(|text| text.words.contains(key)).count();
            assert_eq!(named, 1, "{width}: {key}");
        }
        let at = texts
            .iter()
            .position(|text| text.words == "Create in Jira")
            .expect("the title");
        assert_eq!(texts[at + 1].words, "Task in SHOP", "{width}");
    }
}

#[test]
fn an_edits_pane_says_which_ticket_it_changes() {
    let (prw, _) = Watching::new();
    let harness = opened(
        "draft-edit-under.json",
        prw.tool_read_answers("/api/newticket/draft", vec![edit()]),
    );
    within(&harness, "Changing SHOP-8661", pane(&harness));
}

#[test]
fn the_time_of_a_change_stands_level_with_the_word_title() {
    let (prw, _) = Watching::new();
    let mut harness = opened("draft-level.json", prw);
    with_its_change(&mut harness);
    let title = within(&harness, "Title", pane(&harness)).baseline;
    let updated = within(&harness, "Updated 14:33", pane(&harness)).baseline;
    assert!((title - updated).abs() <= 1.0, "{title} {updated}");
}

#[test]
fn a_fields_value_stands_as_far_under_its_name_with_a_link_as_without() {
    for width in [WIDTHS[0], WINDOW] {
        for keys in [&["SHOP-8600"][..], &["SHOP-8600", "SHOP-12", "SHOP-13"]] {
            let (prw, _) = Watching::new();
            let links: Vec<String> = keys.iter().map(|key| format!("relates to {key}")).collect();
            let read = draft(|body| body["links"] = json!(links));
            let harness = opened_at(
                &format!("draft-values-{width}-{}.json", keys.len()),
                width,
                prw.tool_read_answers("/api/newticket/draft", vec![read]),
            );
            let line = |words: &str| within(&harness, words, pane(&harness)).baseline;
            let steps = [
                ("Type", "Task"),
                ("Epic", "SHOP-8204"),
                ("Relates to", keys[0]),
            ]
            .map(|(name, value)| line(value) - line(name));
            assert!(
                steps.iter().all(|step| (step - steps[0]).abs() < 0.5),
                "{width}: {steps:?}"
            );
        }
    }
}

#[test]
fn each_links_x_takes_a_press_ten_px_over_and_under_its_middle() {
    let keys = ["SHOP-8600", "SHOP-12", "SHOP-13"];
    for (key, off) in keys.iter().flat_map(|key| [(key, -10.0), (key, 10.0)]) {
        let (prw, seen) = Watching::new();
        let links = keys.map(|key| format!("relates to {key}"));
        let read = draft(|body| body["links"] = json!(links));
        let mut harness = opened(
            &format!("draft-x-area-{key}{off}.json"),
            prw.tool_read_answers("/api/newticket/draft", vec![read]),
        );
        let name = format!("Remove relates to {key}");
        let middle = harness.get_by_label(&name).rect().center();
        press_at(&mut harness, middle + egui::vec2(0.0, off));
        harness.run_steps(6);
        assert_eq!(
            posted(&seen, "/api/newticket/unlink"),
            vec![json!({"chat": "ab12cd34", "version": 2, "key": key})],
            "{off}"
        );
    }
}

#[test]
fn undo_takes_a_press_ten_px_over_and_under_its_middle() {
    for off in [-10.0, 10.0] {
        let (prw, seen) = Watching::new();
        let mut harness = opened(&format!("draft-undo-area-{off}.json"), prw);
        with_its_change(&mut harness);
        let undo = within(&harness, "Undo", pane(&harness)).rect.center();
        press_at(&mut harness, undo + egui::vec2(0.0, off));
        harness.run_steps(6);
        assert_eq!(posted(&seen, "/api/chat/undo").len(), 1, "{off}");
    }
}

#[test]
fn a_pane_with_no_draft_has_its_title_its_x_and_its_words_in_the_middle() {
    for width in WIDTHS {
        let (prw, _) = Watching::new();
        let reads = (0..200).map(|_| gone()).collect();
        let mut harness = drafted_at(
            &format!("draft-none-{width}.json"),
            width,
            prw.tool_read_answers("/api/newticket/draft", reads),
        );
        harness.state_mut().focus_pane(Pane::Draft);
        harness.run_steps(6);
        let pane = pane(&harness);
        within(&harness, "Draft", pane);
        let words = "No draft yet. The chat's session drafts it.";
        let middle = within(&harness, words, pane).rect.center().x;
        assert!(
            (middle - pane.center().x).abs() <= 1.0,
            "{width}: {middle} in {pane:?}"
        );
        harness.get_by_label("Close the draft").click();
        harness.run_steps(4);
        assert!(!harness.state().on_screen(Pane::Draft), "{width}");
    }
}

fn is_faded(harness: &Harness<'static, App>, place: egui::Rect) -> bool {
    harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, Shape::Mesh(mesh)
            if mesh.vertices.iter().any(|corner| corner.color.a() > 0)
                && place.contains(mesh.calc_bounds().center()))
    })
}

#[test]
fn a_title_of_five_lines_is_whole_and_unfaded_and_one_of_nine_scrolls() {
    for width in [WIDTHS[0], WINDOW] {
        let (prw, _) = Watching::new();
        let mut harness = opened_at(&format!("draft-title-five-{width}.json"), width, prw);
        for (lines, scrolls) in [(5, false), (6, false), (9, true)] {
            let title = TitleBox::with_rows(&mut harness, lines);
            let hidden = title.text.bottom() > title.edge.bottom();
            assert_eq!(hidden, scrolls, "{width}: {lines} lines");
            assert_eq!(
                is_faded(&harness, title.edge),
                scrolls,
                "{width}: {lines} lines"
            );
        }
    }
}

fn dot_gaps(texts: &[Painted], before: &str) -> [f32; 2] {
    let at = texts
        .iter()
        .position(|text| text.words == before)
        .unwrap_or_else(|| panic!("{before:?} is not drawn"));
    let [left, dot, right] = &texts[at..at + 3] else {
        panic!("nothing after {before:?}");
    };
    assert_eq!(dot.words, "\u{b7}", "after {before:?}");
    [
        dot.ink_left - left.rect.right(),
        right.ink_left - dot.rect.right(),
    ]
}

#[test]
fn a_dot_between_two_facts_stands_in_their_middle() {
    for width in WIDTHS {
        let (prw, _) = Watching::new();
        let mut harness = drafted_at(&format!("draft-dots-{width}.json"), width, prw);
        let row = dot_gaps(&painted(&harness), "Create in Jira");
        harness.get_by_label("Open \u{203a}").click();
        harness.run_steps(8);
        with_its_change(&mut harness);
        let texts = in_pane(&harness);
        let gaps = [
            row,
            dot_gaps(&texts, "Updated 14:33"),
            dot_gaps(&texts, "type Task \u{2192} Story"),
        ];
        assert!(
            gaps.iter()
                .flatten()
                .all(|gap| (gap - theme::ROW_GAP).abs() <= 1.0),
            "{width}: {gaps:?}"
        );
    }
}

#[test]
fn create_it_is_as_high_as_the_buttons_beside_it() {
    for width in WIDTHS {
        let (prw, _) = Watching::new();
        let mut harness = drafted_at(&format!("draft-high-{width}.json"), width, prw);
        for place in ["row", "pane"] {
            let [create, discard] =
                ["Create it", "Discard"].map(|label| harness.get_by_label(label).rect());
            assert!(
                (create.top() - discard.top()).abs() < 0.5
                    && (create.bottom() - discard.bottom()).abs() < 0.5,
                "{width} {place}: {create:?} {discard:?}"
            );
            if place == "row" {
                harness.get_by_label("Open \u{203a}").click();
                harness.run_steps(8);
            }
        }
    }
}

#[test]
fn the_drafts_box_over_the_message_box_is_as_round_as_a_bubble() {
    let (prw, _) = Watching::new();
    let harness = drafted("draft-box-round.json", prw);
    let shown = frame_around(&harness, &find(&harness, "Create in Jira"));
    assert_eq!(
        shown.corner_radius,
        egui::CornerRadius::same(theme::CARD_CORNER)
    );
}

#[test]
fn draft_footer_close_button_paints_raised_edge_frame() {
    let (prw, _) = Watching::new();
    let harness = opened("draft-close-box.json", prw);
    let close = harness
        .get_by_role_and_label(Role::Button, "Close")
        .rect()
        .expand(1.0);
    let t = theme::tokens(&harness.ctx);
    let has_box = harness.output().shapes.iter().any(|clipped| {
        fn has_rect(
            shape: &Shape,
            area: egui::Rect,
            fill: egui::Color32,
            edge: egui::Color32,
        ) -> bool {
            match shape {
                Shape::Vec(items) => items.iter().any(|item| has_rect(item, area, fill, edge)),
                Shape::Rect(rect) => {
                    rect.fill == fill
                        && rect.stroke == egui::Stroke::new(theme::KIT_STROKE, edge)
                        && area.contains_rect(rect.rect)
                }
                _ => false,
            }
        }
        has_rect(&clipped.shape, close, t.face, t.raised_edge)
    });
    assert!(
        has_box,
        "draft footer Close button must paint box_button face and raised_edge stroke"
    );
}
