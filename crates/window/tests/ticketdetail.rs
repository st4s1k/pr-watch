use crate::common;
use crate::ticketpictures::Pictured;

use common::fixed::{Fixed, REVIEWS_WORLD, STAGES_TICKETS_WORLD, WORLD};
use common::*;
use eframe::egui::{self, Rect};
use egui_kittest::{kittest::Queryable, Harness};
use prw_types::loads::{Load, Loads};
use prw_ui::theme::{self, Palette};
use prw_ui::themes::SPRING;
use prw_window::adfmark::AdfMark;
use prw_window::adfpart::{AdfPicture, Part};
use prw_window::app::App;
use prw_window::expand::{Comment, Comments, ExpandView};
use prw_window::folds::Folds;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::ticketbody::TicketBody;
use prw_window::ticketcomments::TicketComments;
use prw_window::ticketdetail::NONE_PICKED;
use prw_window::tickets::{Side, StepState, TicketRow};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const STORY: &str = "Refunds for lost parcels";
const PR_TITLE: &str = "Retry upload on timeout";

fn detail(harness: &Harness<'static, App>) -> Rect {
    harness
        .state()
        .pane_rect(Pane::Detail)
        .expect("Detail is drawn")
}

fn in_rect(harness: &Harness<'static, App>, words: &str, rect: Rect) -> bool {
    harness
        .query_all_by_label(words)
        .any(|node| rect.contains_rect(node.rect()))
}

fn pick(harness: &mut Harness<'static, App>, title: &str) {
    harness
        .get_by_role_and_label(egui::Role::Button, title)
        .click();
    harness.run_steps(4);
}

fn press(harness: &mut Harness<'static, App>, words: &str) {
    harness.get_by_label(words).click();
    harness.run_steps(4);
}

fn buttons(harness: &Harness<'static, App>, words: &str) -> Vec<Rect> {
    harness
        .query_all_by_role_and_label(egui::Role::Button, words)
        .map(|node| node.rect())
        .collect()
}

fn prs_window(name: &str, pane: Pane) -> Harness<'static, App> {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("ticketdetail-{name}"));
    let _ = std::fs::remove_file(&layout);
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    prs.jira_signed_in = true;
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| {
                App::new(
                    layout,
                    Box::new(Fixed::new(prs, STAGES_TICKETS_WORLD, REVIEWS_WORLD)),
                )
            });
    harness.run_steps(3);
    harness.state_mut().focus_pane(pane);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.state_mut().state.selected = Some("api#221".into());
    harness.run_steps(8);
    harness
}

fn window_answering(name: &str, answers: Vec<Answer>) -> (Harness<'static, App>, Reads, Handles) {
    let (mut harness, reads, handles) = common::window_answering(name, answers);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(4);
    (harness, reads, handles)
}

fn doc(content: &Value) -> Value {
    json!({"type": "doc", "version": 1, "content": content})
}

fn text(words: &str) -> Value {
    json!({"type": "paragraph", "content": [{"type": "text", "text": words}]})
}

fn cell(words: &str) -> Value {
    json!({"type": "tableCell", "content": [text(words)]})
}

fn heading_and_table() -> Value {
    doc(&json!([
        {"type": "heading", "attrs": {"level": 2}, "content": [{"type": "text", "text": "Refund rules"}]},
        text("A plain paragraph"),
        {"type": "table", "content": [
            {"type": "tableRow", "content": [cell("Cell A1"), cell("Cell B1")]},
            {"type": "tableRow", "content": [cell("Cell A2"), cell("Cell B2")]}
        ]}
    ]))
}

#[test]
fn a_row_click_shows_that_ticket_in_detail() {
    let (mut harness, _, _) = window_answering("td-click.json", vec![Ok(stages_world())]);
    let rect = detail(&harness);
    assert!(in_rect(&harness, NONE_PICKED, rect));
    assert!(!in_rect(&harness, STORY, rect));
    pick(&mut harness, STORY);
    let rect = detail(&harness);
    assert!(in_rect(&harness, STORY, rect), "its title");
    assert!(in_rect(&harness, "Description", rect), "its body");
    harness
        .get_by_role_and_label(egui::Role::Button, "Description")
        .click();
    harness.run_steps(3);
    let rect = detail(&harness);
    assert!(
        in_rect(&harness, "A refund never exceeds the amount captured", rect),
        "its description's words"
    );
    assert!(!in_rect(&harness, NONE_PICKED, rect));
}

#[test]
fn detail_on_my_tickets_never_shows_the_picked_pr() {
    let harness = prs_window("tickets.json", Pane::Tickets);
    let rect = detail(&harness);
    assert!(!in_rect(&harness, PR_TITLE, rect));
    assert!(in_rect(&harness, NONE_PICKED, rect));
}

#[test]
fn no_stages_or_expand_on_a_ticket_or_pr_row() {
    let (harness, _, _) = window_answering("td-rows.json", vec![Ok(stages_world())]);
    assert_eq!(buttons(&harness, "Stages"), [], "no ticket row has Stages");
    assert_eq!(buttons(&harness, "Expand ticket"), []);
    let harness = prs_window("prs.json", Pane::List);
    let list = harness
        .state()
        .pane_rect(Pane::List)
        .expect("My PRs is drawn");
    let stages = buttons(&harness, "Stages");
    assert!(
        !stages.is_empty(),
        "the PR's Stages is in Detail's card bar"
    );
    assert!(stages.iter().all(|one| !list.contains_rect(*one)));
    assert_eq!(buttons(&harness, "Expand ticket"), []);
}

#[test]
fn stages_and_expand_in_the_detail_head_open_what_they_opened() {
    let (mut harness, _, handles) = window_answering("td-head.json", vec![Ok(stages_world())]);
    pick(&mut harness, STORY);
    let rect = detail(&harness);
    for words in ["Stages", "Expand ticket"] {
        assert!(
            buttons(&harness, words)
                .iter()
                .all(|one| rect.contains_rect(*one)),
            "{words} is in the Detail head"
        );
    }
    press(&mut harness, "Stages");
    assert_eq!(*handles.stages.lock().unwrap(), ["ticket:API-212"]);
    press(&mut harness, "Close Stages");
    press(&mut harness, "Expand ticket");
    let expand = harness
        .state()
        .state
        .expand
        .as_ref()
        .map(|view| view.key.as_str());
    assert_eq!(expand, Some("API-212"));
    assert!(harness
        .query_all_by_label("Close the ticket")
        .next()
        .is_some());
}

#[test]
fn a_ticket_with_no_map_has_no_stages_in_its_detail() {
    let (mut harness, _, _) = window_answering("td-nomap.json", vec![Ok(stages_world())]);
    pick(&mut harness, "Answer the bank");
    assert_eq!(buttons(&harness, "Stages"), []);
    assert_eq!(buttons(&harness, "Expand ticket").len(), 1);
}

#[test]
fn a_table_and_a_heading_draw_as_a_table_and_a_heading() {
    let markdown = AdfMark::markdown(&heading_and_table());
    assert!(
        markdown.lines().any(|line| line == "## Refund rules"),
        "{markdown}"
    );
    assert!(
        markdown.lines().any(|line| line == "| Cell A1 | Cell B1 |"),
        "{markdown}"
    );
    let mut world = stages_world();
    ticket_row(&mut world, "API-212")
        .and_then(|row| row.side.as_mut())
        .expect("the story has a side")
        .doc = heading_and_table();
    let (mut harness, _, _) = window_answering("td-table.json", vec![Ok(world)]);
    pick(&mut harness, STORY);
    harness
        .get_by_role_and_label(egui::Role::Button, "Description")
        .click();
    harness.run_steps(3);
    let at = |words: &str| harness.get_by_label(words).rect();
    let (a1, b1) = (at("Cell A1"), at("Cell B1"));
    assert!((a1.center().y - b1.center().y).abs() < 1.0, "one row");
    assert!(b1.left() > a1.right(), "two cells side by side");
    assert!(at("Cell A2").top() >= a1.bottom(), "the next row under it");
    assert!(
        at("Refund rules").height() > at("A plain paragraph").height(),
        "a heading is larger than a paragraph"
    );
}

#[test]
fn an_unsafe_link_is_plain_text() {
    let link = |href: &str| {
        doc(&json!([{"type": "paragraph", "content": [
            {"type": "text", "text": "the PR", "marks": [{"type": "link", "attrs": {"href": href}}]}
        ]}]))
    };
    assert_eq!(
        AdfMark::markdown(&link("https://example.com/pull/7")),
        "[the PR](https://example.com/pull/7)\n"
    );
    assert_eq!(AdfMark::markdown(&link("javascript:alert(1)")), "the PR\n");
    let card = |url: &str| {
        doc(&json!([{"type": "paragraph", "content": [
            {"type": "inlineCard", "attrs": {"url": url}}
        ]}]))
    };
    assert_eq!(
        AdfMark::markdown(&card("https://jira.example/browse/API-1")),
        "[https://jira.example/browse/API-1](https://jira.example/browse/API-1)\n"
    );
    assert!(!AdfMark::markdown(&card("javascript:alert(1)")).contains("]("));
}

#[test]
fn jiras_nodes_read_into_markdown_and_none_is_left_as_raw_adf() {
    let body = doc(&json!([
        {"type": "paragraph", "content": [
            {"type": "mention", "attrs": {"text": "@Sam"}},
            {"type": "text", "text": " and "},
            {"type": "emoji", "attrs": {"shortName": ":tada:", "text": "\u{1f389}"}},
            {"type": "status", "attrs": {"text": "DONE"}}
        ]},
        {"type": "orderedList", "content": [{"type": "listItem", "content": [
            text("first"),
            {"type": "bulletList", "content": [{"type": "listItem", "content": [text("inner")]}]}
        ]}]},
        {"type": "codeBlock", "content": [{"type": "text", "text": "refund(order)"}]},
        {"type": "panel", "attrs": {"panelType": "info"}, "content": [text("a note")]},
        {"type": "expand", "attrs": {"title": "More"}, "content": [text("hidden words")]},
        {"type": "mediaSingle", "content": [{"type": "media", "attrs": {"id": "9"}}]},
        {"type": "rule"},
        {"type": "taskList", "attrs": {"localId": "t"}, "content": [
            {"type": "taskItem", "attrs": {"state": "TODO"}, "content": [{"type": "text", "text": "call the bank"}]},
            {"type": "taskItem", "attrs": {"state": "DONE"}, "content": [
                {"type": "text", "text": "sign"},
                {"type": "hardBreak"},
                {"type": "text", "text": "twice"}
            ]}
        ]},
        {"type": "decisionList", "content": [
            {"type": "decisionItem", "attrs": {"state": "DECIDED"}, "content": [{"type": "text", "text": "ship it"}]}
        ]}
    ]));
    let markdown = AdfMark::markdown(&body);
    let lines: Vec<&str> = markdown.lines().collect();
    for line in [
        "call the bank",
        "twice",
        "ship it",
        "@Sam and \u{1f389}DONE",
        "1. first",
        "    - inner",
        "```",
        "refund(order)",
        "> a note",
        "hidden words",
        "---",
    ] {
        assert!(lines.contains(&line), "{line:?} in {markdown}");
    }
    assert!(!markdown.contains("adf:"), "{markdown}");
    assert!(!markdown.contains("attachment:"), "a picture is left out");
    assert_eq!(AdfMark::markdown(&json!("two\nlines")), "two\nlines");
    assert_eq!(AdfMark::markdown(&Value::Null), "");
}

fn image(attrs: &Value) -> Value {
    json!({"type": "mediaSingle", "content": [{"type": "media", "attrs": attrs}]})
}

fn named(name: &str) -> AdfPicture {
    AdfPicture {
        id: String::new(),
        name: name.into(),
        size: None,
    }
}

#[test]
fn a_picture_ends_the_part_of_the_text_it_stands_in() {
    let shot = json!({"type": "file", "id": "6f1c", "alt": "image-1.png", "collection": "", "width": 800, "height": 400});
    let parts = AdfMark::parts(&doc(&json!([text("before"), image(&shot), text("after")])));
    assert_eq!(
        parts,
        [
            Part {
                markdown: "before\n".into(),
                pictures: vec![AdfPicture {
                    id: "6f1c".into(),
                    name: "image-1.png".into(),
                    size: Some(egui::vec2(800.0, 400.0)),
                }],
            },
            Part {
                markdown: "after\n".into(),
                pictures: Vec::new(),
            },
        ]
    );
}

#[test]
fn a_picture_in_a_table_cell_belongs_to_the_part_of_its_table() {
    let shot =
        json!({"type": "tableCell", "content": [text("Cell A1"), image(&json!({"alt": "a.png"}))]});
    let parts = AdfMark::parts(&doc(&json!([
        text("before"),
        {"type": "table", "content": [{"type": "tableRow", "content": [shot, cell("Cell B1")]}]},
        text("after")
    ])));
    assert_eq!(parts.len(), 2);
    for word in ["before", "Cell A1", "Cell B1"] {
        assert!(parts[0].markdown.contains(word), "{word}");
    }
    assert_eq!(parts[0].pictures, [named("a.png")]);
    assert_eq!(parts[1].markdown, "after\n");
}

#[test]
fn a_picture_with_no_name_in_jira_is_still_a_picture() {
    let parts = AdfMark::parts(&doc(&json!([
        {"type": "paragraph", "content": [
            {"type": "text", "text": "see "},
            {"type": "mediaInline", "attrs": {"type": "file", "id": "6f1c"}}
        ]},
        image(&json!({"type": "file", "id": "7a2d"}))
    ])));
    let pictures: Vec<_> = parts
        .iter()
        .flat_map(|part| part.pictures.clone())
        .collect();
    assert_eq!(
        pictures,
        [
            AdfPicture {
                id: "6f1c".into(),
                name: String::new(),
                size: None,
            },
            AdfPicture {
                id: "7a2d".into(),
                name: String::new(),
                size: None,
            },
        ]
    );
}

#[test]
fn a_text_without_pictures_is_one_part_with_the_same_words() {
    for body in [
        heading_and_table(),
        doc(&json!([])),
        json!("two\nlines"),
        Value::Null,
    ] {
        assert_eq!(
            AdfMark::parts(&body),
            [Part {
                markdown: AdfMark::markdown(&body),
                pictures: Vec::new(),
            }]
        );
    }
}

#[test]
fn every_word_in_a_table_cell_stays_in_its_cell() {
    let in_cell = |content: Value| json!({"type": "tableCell", "content": [content]});
    let body = doc(
        &json!([{"type": "table", "content": [{"type": "tableRow", "content": [
            in_cell(json!({"type": "bulletList", "content": [
                {"type": "listItem", "content": [text("one")]},
                {"type": "listItem", "content": [text("two")]}
            ]})),
            in_cell(json!({"type": "heading", "attrs": {"level": 3}, "content": [{"type": "text", "text": "Head"}]})),
            in_cell(json!({"type": "codeBlock", "content": [{"type": "text", "text": "run()"}]})),
            in_cell(json!({"type": "panel", "attrs": {"panelType": "info"}, "content": [text("note")]}))
        ]}]}]),
    );
    let markdown = AdfMark::markdown(&body);
    assert!(
        markdown
            .lines()
            .any(|line| line == "| one two | Head | run() | note |"),
        "{markdown}"
    );
}

fn picture(file: &str, palette: &'static Palette) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let (mut harness, _, _) = window_answering(file, vec![Ok(stages_world())]);
    pick(&mut harness, STORY);
    theme::install(&harness.ctx, palette);
    harness.run_steps(6);
    let image = harness.render().expect("draw the window");
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).unwrap();
    image.save(folder.join(file)).unwrap();
}

#[test]
fn ticket_detail_dark_picture() {
    picture("ticket-detail-dark.png", &theme::SPRING_NIGHT);
}

#[test]
fn ticket_detail_light_picture() {
    picture("ticket-detail-light.png", &SPRING);
}

#[test]
fn typed_markdown_characters_draw_as_typed() {
    let paragraph = |inline: Value| json!({"type": "paragraph", "content": [inline]});
    let body = doc(&json!([
        text("a *b* c"),
        text("# not a heading"),
        text("1. not a list"),
        text("[notes](file:///etc/hosts) and <smb://host/x>"),
        {"type": "table", "content": [{"type": "tableRow", "content": [cell("x _y_ z")]}]},
        paragraph(json!({"type": "mention", "attrs": {"text": "@*Sam*"}})),
        paragraph(json!({"type": "status", "attrs": {"text": "[DONE](file:///x)"}})),
        paragraph(json!({"type": "text", "text": "keep(*it*)", "marks": [{"type": "code"}]})),
        {"type": "codeBlock", "content": [{"type": "text", "text": "x = *y*"}]},
        paragraph(json!({"type": "text", "text": "the PR", "marks": [{"type": "link", "attrs": {"href": "https://a.example/p) [z](file:///etc"}}]}))
    ]));
    let markdown = AdfMark::markdown(&body);
    for formatting in ["*b*", "_y_", "*Sam*", "](file:", "<smb:", "# not"] {
        assert!(
            !markdown.contains(formatting),
            "{formatting:?} in {markdown}"
        );
    }
    assert!(
        !markdown.lines().any(|line| line.starts_with("1.")),
        "{markdown}"
    );
    assert!(markdown.contains("`keep(*it*)`"), "{markdown}");
    assert!(markdown.lines().any(|line| line == "x = *y*"), "{markdown}");
    assert!(!AdfMark::markdown(&json!("*a*")).contains("*a*"));
    let mut world = stages_world();
    ticket_row(&mut world, "API-212")
        .and_then(|row| row.side.as_mut())
        .expect("the story has a side")
        .doc = doc(&json!([text("a *b* c")]));
    let (mut harness, _, _) = window_answering("td-typed.json", vec![Ok(world)]);
    pick(&mut harness, STORY);
    harness
        .get_by_role_and_label(egui::Role::Button, "Description")
        .click();
    harness.run_steps(3);
    let stars = harness.query_all_by_label_contains("*").count();
    assert!(stars > 0, "the stars are drawn as typed");
}

fn painted_texts<'a>(harness: &'a Harness<'_, App>) -> Vec<&'a egui::epaint::TextShape> {
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        push_texts(&clipped.shape, &mut found);
    }
    found
}

#[test]
fn ordered_list_with_code_block_keeps_four_items_and_numbers() {
    let list_doc = doc(&json!([{
        "type": "orderedList",
        "content": [
            {"type": "listItem", "content": [text("Add an item")]},
            {"type": "listItem", "content": [
                text("Send the request:"),
                {"type": "codeBlock", "content": [{"type": "text", "text": "GET /items"}]},
                text("It answers 200.")
            ]},
            {"type": "listItem", "content": [text("Remove it")]},
            {"type": "listItem", "content": [text("Check the log")]}
        ]
    }]));
    let markdown = AdfMark::markdown(&list_doc);
    let lines: Vec<&str> = markdown.lines().collect();
    for expected in [
        "1. Add an item",
        "2. Send the request:",
        "    ```",
        "    GET /items",
        "    It answers 200.",
        "3. Remove it",
        "4. Check the log",
    ] {
        assert!(lines.contains(&expected), "{expected:?} in {markdown}");
    }

    let mut world = stages_world();
    ticket_row(&mut world, "API-212")
        .and_then(|row| row.side.as_mut())
        .expect("the story has a side")
        .doc = list_doc;
    let (mut harness, _, _) = window_answering("td-ordered-list.json", vec![Ok(world)]);
    harness
        .ctx
        .set_missing_glyph_policy(egui::epaint::text::MissingGlyphPolicy::Tofu);
    pick(&mut harness, STORY);
    harness
        .get_by_role_and_label(egui::Role::Button, "Description")
        .click();
    harness.run_steps(3);
    let texts = painted_texts(&harness);
    for num in ["1.", "2.", "3.", "4."] {
        assert!(
            texts.iter().any(|t| t.galley.text() == num),
            "missing painted marker {num:?}"
        );
    }
    let one = texts
        .iter()
        .copied()
        .find(|t| t.galley.text() == "1.")
        .expect("painted 1.");
    let item = texts
        .iter()
        .copied()
        .find(|t| t.galley.text() == "Add an item")
        .expect("painted item 1");
    assert!(
        (one.pos.y - item.pos.y).abs() < 0.5,
        "marker y={} vs item y={}",
        one.pos.y,
        item.pos.y
    );
}

#[test]
fn bullet_list_with_code_block_stays_one_list() {
    let list_doc = doc(&json!([{
        "type": "bulletList",
        "content": [
            {"type": "listItem", "content": [
                text("First step:"),
                {"type": "codeBlock", "content": [{"type": "text", "text": "echo ok"}]},
                text("After code")
            ]},
            {"type": "listItem", "content": [text("Second step")]}
        ]
    }]));
    let markdown = AdfMark::markdown(&list_doc);
    let lines: Vec<&str> = markdown.lines().collect();
    for expected in [
        "- First step:",
        "  ```",
        "  echo ok",
        "  After code",
        "- Second step",
    ] {
        assert!(lines.contains(&expected), "{expected:?} in {markdown}");
    }
}

#[test]
fn list_and_blockquote_followed_by_paragraph_keep_blank_line() {
    let body = doc(&json!([
        {"type": "bulletList", "content": [
            {"type": "listItem", "content": [
                text("outer"),
                {"type": "bulletList", "content": [{"type": "listItem", "content": [text("inner")]}]},
                text("still outer")
            ]}
        ]},
        text("After list"),
        {"type": "blockquote", "content": [text("Quoted")]},
        text("After quote")
    ]));
    let markdown = AdfMark::markdown(&body);
    assert_eq!(
        markdown,
        "- outer\n\n  - inner\n\n  still outer\n\nAfter list\n\n> Quoted\n\nAfter quote\n"
    );
}

const PICKED: &str = "Answer the bank";

fn step(by: &str, words: &str, state: StepState) -> prw_window::tickets::StepView {
    prw_window::tickets::StepView {
        by: by.into(),
        words: words.into(),
        state,
    }
}

fn mixed_steps() -> prw_window::tickets::StepsView {
    prw_window::tickets::StepsView {
        list: vec![
            step("agent", "Build the cap", StepState::Done),
            step("you", "Check the cap on staging", StepState::Open),
        ],
        mixed: true,
        pr: Some(prw_window::tickets::StepsPr {
            text: "orders#412".into(),
            url: "https://github.com/acme/orders/pull/412".into(),
        }),
        done: String::new(),
    }
}

fn with_steps(steps: prw_window::tickets::StepsView) -> prw_window::tickets::Tickets {
    let mut world = stages_world();
    let row = world
        .groups
        .iter_mut()
        .flat_map(|group| group.rows.iter_mut())
        .find(|row| row.title == PICKED)
        .expect("the picked ticket is a row");
    row.steps = Some(steps);
    world
}

#[test]
fn owner_dropdowns_show_on_mixed_all_you_and_all_agent_tickets() {
    let (mut harness, _, _) =
        window_answering("td-mixed.json", vec![Ok(with_steps(mixed_steps()))]);
    pick(&mut harness, PICKED);
    let rect = detail(&harness);
    for label in ["Agent", "You"] {
        let node = harness.get_by_role_and_label(egui::Role::ComboBox, label);
        assert!(rect.contains_rect(node.rect()), "{label} inside Detail");
        assert_eq!(node.value().as_deref(), Some(label));
        assert_eq!(buttons(&harness, label), [], "{label} is not a button");
    }

    let yours = prw_window::tickets::StepsView {
        list: vec![step("you", "Check the cap on staging", StepState::Open)],
        mixed: false,
        ..Default::default()
    };
    let (mut harness, _, _) = window_answering("td-yours.json", vec![Ok(with_steps(yours))]);
    pick(&mut harness, PICKED);
    let rect = detail(&harness);
    assert!(in_rect(&harness, "Check the cap on staging", rect));
    let you = harness.get_by_role_and_label(egui::Role::ComboBox, "You");
    assert!(rect.contains_rect(you.rect()), "You inside Detail");
    assert_eq!(you.value().as_deref(), Some("You"));
    assert_eq!(buttons(&harness, "You"), [], "You is not a button");

    let agents = prw_window::tickets::StepsView {
        list: vec![step("agent", "Build the cap", StepState::Open)],
        mixed: false,
        ..Default::default()
    };
    let (mut harness, _, _) = window_answering("td-agents.json", vec![Ok(with_steps(agents))]);
    pick(&mut harness, PICKED);
    let rect = detail(&harness);
    assert!(in_rect(&harness, "Build the cap", rect));
    let agent = harness.get_by_role_and_label(egui::Role::ComboBox, "Agent");
    assert!(rect.contains_rect(agent.rect()), "Agent inside Detail");
    assert_eq!(agent.value().as_deref(), Some("Agent"));
    assert_eq!(buttons(&harness, "Agent"), [], "Agent is not a button");
}

#[test]
fn owner_dropdown_gives_step_on_all_you_and_all_agent_tickets() {
    let cases = [
        (
            "td-give-you.json",
            step("you", "Check the cap on staging", StepState::Open),
            "You",
            "Agent",
            "Check the cap on staging",
        ),
        (
            "td-give-agent.json",
            step("agent", "Build the cap", StepState::Open),
            "Agent",
            "You",
            "Build the cap",
        ),
    ];
    for (file, one, from, to, words) in cases {
        let steps = prw_window::tickets::StepsView {
            list: vec![one],
            mixed: false,
            ..Default::default()
        };
        let (mut harness, _, handles) = window_answering(file, vec![Ok(with_steps(steps))]);
        pick(&mut harness, PICKED);
        harness
            .get_by_role_and_label(egui::Role::ComboBox, from)
            .click();
        harness.run_steps(2);
        harness
            .get_by_role_and_label(egui::Role::Button, to)
            .click();
        harness.run_steps(4);
        let sent: Vec<_> = handles
            .actions
            .lock()
            .unwrap()
            .iter()
            .filter_map(|action| match action {
                prw_window::prw::CardAction::Ticket {
                    press: prw_window::prw::TicketPress::Steps { does, step },
                    ..
                } => Some((does.clone(), step.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(sent, [("give".to_string(), words.to_string())]);
    }
}

#[test]
fn one_pr_link_and_none_on_a_step() {
    let (mut harness, _, _) = window_answering("td-link.json", vec![Ok(with_steps(mixed_steps()))]);
    pick(&mut harness, PICKED);
    let links: Vec<Rect> = harness
        .query_all_by_role_and_label(egui::Role::Link, "orders#412 \u{2197}")
        .map(|node| node.rect())
        .collect();
    assert_eq!(links.len(), 1);
    let head = harness.get_by_label("Expand ticket").rect();
    assert!((links[0].center().y - head.center().y).abs() < theme::ROW);
}

#[test]
fn a_tick_and_an_owner_word_send_their_step() {
    let (mut harness, _, handles) =
        window_answering("td-press.json", vec![Ok(with_steps(mixed_steps()))]);
    pick(&mut harness, PICKED);
    harness
        .get_by_role_and_label(egui::Role::CheckBox, "Check the cap on staging")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::ComboBox, "Agent")
        .click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::Button, "Agent")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::ComboBox, "Agent")
        .click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::Button, "You")
        .click();
    harness.run_steps(4);
    let sent: Vec<_> = handles
        .actions
        .lock()
        .unwrap()
        .iter()
        .filter_map(|action| match action {
            prw_window::prw::CardAction::Ticket {
                press: prw_window::prw::TicketPress::Steps { does, step },
                ..
            } => Some((does.clone(), step.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        sent,
        [
            ("tick".to_string(), "Check the cap on staging".to_string()),
            ("give".to_string(), "Build the cap".to_string())
        ]
    );
}

#[test]
fn mixed_steps_align_step_text_vertically() {
    let (mut harness, _, _) =
        window_answering("td-align.json", vec![Ok(with_steps(mixed_steps()))]);
    pick(&mut harness, PICKED);
    let agent_step = harness
        .get_by_role_and_label(egui::Role::Label, "Build the cap")
        .rect();
    let your_step = harness
        .get_by_role_and_label(egui::Role::Label, "Check the cap on staging")
        .rect();
    assert!(
        (agent_step.left() - your_step.left()).abs() < 0.5,
        "agent step left {} vs your step left {}",
        agent_step.left(),
        your_step.left()
    );
}

#[test]
fn step_text_formats_inline_code_and_wraps() {
    let raw =
        "Run `cargo nextest` across `crates/window` before pushing the final branch to origin";
    let expected =
        "Run cargo nextest across crates/window before pushing the final branch to origin";
    let steps = prw_window::tickets::StepsView {
        list: vec![step("agent", raw, StepState::Open)],
        mixed: true,
        ..Default::default()
    };
    let (mut harness, _, _) = window_answering("td-code.json", vec![Ok(with_steps(steps))]);
    pick(&mut harness, PICKED);
    let rect = detail(&harness);
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Label, raw)
            .is_none(),
        "raw backticks should not appear"
    );
    let got = harness
        .get_by_role_and_label(egui::Role::Label, expected)
        .rect();
    assert!(
        got.right() <= rect.right(),
        "coded step ran past pane right edge: {got:?} vs {rect:?}"
    );
}

#[test]
fn a_decision_row_keeps_its_date_words_and_link_apart() {
    let mut world = stages_world();
    let says = "Use the new retry limit across all payment adapters when the gateway times out";
    ticket_row(&mut world, "API-212")
        .and_then(|row| row.side.as_mut())
        .expect("the story has a side")
        .decisions = vec![prw_window::tickets::Decision {
        id: "d1".into(),
        at: "2026-12-06T14:00:00Z".into(),
        says: says.into(),
        link: "https://example.invalid/d/1".into(),
        ..Default::default()
    }];
    let (mut harness, _, _) = window_answering("td-decisions.json", vec![Ok(world)]);
    pick(&mut harness, STORY);
    harness
        .get_by_role_and_label(egui::Role::Button, "Decisions")
        .click();
    harness.run_steps(3);
    let rect = detail(&harness);
    let date = harness.get_by_label("2026-12-06").rect();
    let words = harness.get_by_label(says).rect();
    let link = harness.get_by_label("Source \u{2197}").rect();
    assert!(
        !date.intersects(link),
        "date {date:?} overlaps link {link:?}"
    );
    assert!(
        !date.intersects(words),
        "date {date:?} overlaps words {words:?}"
    );
    assert!(
        !words.intersects(link),
        "words {words:?} overlaps link {link:?}"
    );
    assert!(date.right() <= rect.right());
    assert!(words.right() <= rect.right());
    assert!(link.right() <= rect.right());
}

#[test]
fn detail_wraps_steps_parent_and_description_inside_the_pane() {
    let long_step = "Verify that every single retryable upload error is recorded in the audit log before the worker marks the job done";
    let long_parent =
        "Reconcile queued and partially finished orders across every warehouse and region";
    let long_context = "When an order is cancelled after a partial shipment, the service must compute the remaining balance and emit a single adjustment without exceeding the original total.";
    let mut world = stages_world();
    let row = ticket_row(&mut world, "API-212").expect("story row");
    row.steps = Some(prw_window::tickets::StepsView {
        list: vec![step("agent", long_step, StepState::Open)],
        mixed: true,
        ..Default::default()
    });
    let side = row.side.as_mut().expect("the story has a side");
    side.parent = Some(prw_window::tickets::Parent {
        key: "API-100".into(),
        title: long_parent.into(),
        url: "https://example.invalid/browse/API-100".into(),
    });
    side.doc = doc(&json!([text(long_context)]));
    let (mut harness, _, _) = window_answering("td-wrap.json", vec![Ok(world)]);
    pick(&mut harness, STORY);
    harness
        .get_by_role_and_label(egui::Role::Button, "Description")
        .click();
    harness.run_steps(3);
    let rect = detail(&harness);
    for (name, words) in [
        ("step", long_step),
        ("parent", long_parent),
        ("context", long_context),
    ] {
        let got = harness
            .get_by_role_and_label(egui::Role::Label, words)
            .rect();
        assert!(
            got.right() <= rect.right(),
            "{name} ran past the pane right edge: {got:?} vs {rect:?}"
        );
    }
}

fn painted_boxes(shapes: &[egui::epaint::ClippedShape], palette: &Palette) -> Vec<Rect> {
    let mut rects = Vec::new();
    for clipped in shapes {
        push_rects(&clipped.shape, &mut rects);
    }
    rects
        .into_iter()
        .filter(|(_, fill, stroke)| {
            *fill == palette.panel && stroke.color == palette.hair && stroke.width > 0.0
        })
        .map(|(rect, _, _)| rect)
        .collect()
}

fn body_harness(
    palette: &'static Palette,
    description: Value,
    comments: Vec<Comment>,
) -> Harness<'static, (TicketRow, ExpandView)> {
    let row = TicketRow {
        key: "API-404".into(),
        title: "Retry export without duplicates".into(),
        url: "https://jira.example/browse/API-404".into(),
        status: "In Progress".into(),
        tone: "prog".into(),
        side: Some(Side {
            doc: description,
            ..Default::default()
        }),
        ..Default::default()
    };
    let fake = Fixed::new(MyPrs::default(), STAGES_TICKETS_WORLD, REVIEWS_WORLD);
    let mut view = ExpandView::open(&fake, "API-404".into());
    view.comments = TicketComments::of(
        "API-404",
        Ok(Comments {
            ok: Some(true),
            message: String::new(),
            rows: comments,
        }),
    );
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(520.0, 900.0))
            .with_render_cursor(false)
            .build_ui_state(
                |ui, (row, view): &mut (TicketRow, ExpandView)| {
                    let t = theme::tokens(ui.ctx());
                    ui.painter().rect_filled(ui.max_rect(), 0.0, t.bg);
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            TicketBody { row, view }.show(ui);
                        });
                },
                (row, view),
            );
    theme::install(&harness.ctx, palette);
    harness.run_steps(4);
    harness
}

fn sample_comment(
    id: &str,
    parent: Option<&str>,
    who: &str,
    full: &str,
    markdown: &str,
) -> Comment {
    Comment {
        key: "API-404".into(),
        id: id.into(),
        who: who.into(),
        full: full.into(),
        url: format!("https://jira.example/browse/API-404?focusedCommentId={id}"),
        parent: parent.map(str::to_string),
        body: Value::Null,
        markdown: markdown.into(),
    }
}

#[test]
fn comment_heading_draws_no_larger_than_section_head() {
    let harness = body_harness(
        &theme::SPRING_NIGHT,
        doc(&json!([text("Export retries create duplicate rows.")])),
        vec![sample_comment(
            "1",
            None,
            "Alex Kim",
            "2026-12-01T10:02:00.000+0000",
            "## Findings\n\nThe client resends the batch after 2 s.",
        )],
    );
    let mut texts = Vec::new();
    for clipped in &harness.output().shapes {
        push_texts(&clipped.shape, &mut texts);
    }
    let height_of = |label: &str| {
        texts
            .iter()
            .find(|shape| shape.galley.text() == label)
            .unwrap_or_else(|| panic!("missing painted text {label:?}"))
            .galley
            .size()
            .y
    };
    let section = height_of("Comments \u{b7} 1");
    let description_head = height_of("Description");
    let comment_head = height_of("Findings");
    let body = height_of("The client resends the batch after 2 s.");
    assert!(
        comment_head <= section,
        "comment heading ({comment_head}) must not be larger than section head ({section})"
    );
    assert!(
        comment_head <= description_head,
        "comment heading ({comment_head}) must not be larger than Description head ({description_head})"
    );
    assert!(
        section > body,
        "section head ({section}) must be larger than body text ({body})"
    );
}

#[test]
fn ticket_body_boxes_each_part_and_draws_dark_and_light_pictures() {
    let description = doc(&json!([
        text("The Acme export writes the same row twice when a retry fires after a slow reply."),
        {"type": "heading", "attrs": {"level": 2}, "content": [{"type": "text", "text": "Steps to reproduce"}]},
        {"type": "codeBlock", "content": [{"type": "text", "text": "curl https://sandbox.example.test/api/export/start"}]}
    ]));
    let comments = vec![
        sample_comment(
            "1",
            None,
            "Lena Park",
            "2026-12-01T09:14:00.000+0000",
            "I can reproduce it in the sandbox. Two rows, same id, 40 ms apart.",
        ),
        sample_comment(
            "2",
            Some("1"),
            "Sam Rowe",
            "2026-12-01T10:40:00.000+0000",
            "Agreed. I will add a batch number and test it with a cut connection.",
        ),
        sample_comment(
            "3",
            None,
            "Mara Quist",
            "2026-12-02T08:31:00.000+0000",
            "> Rows with the same batch number count once.\n\nThat is the rule the report needs.",
        ),
    ];
    for (name, palette) in [
        ("ticket-body-dark.png", &theme::SPRING_NIGHT),
        ("ticket-body-light.png", &SPRING),
    ] {
        let mut harness = body_harness(palette, description.clone(), comments.clone());
        let boxes = painted_boxes(&harness.output().shapes, palette);
        assert_eq!(
            boxes.len(),
            4,
            "{name}: expected 4 boxes (description + 2 comments + 1 reply), got {boxes:?}"
        );
        let comments_head = harness.get_by_label("Comments \u{b7} 3").rect();
        assert!(
            boxes.iter().all(|rect| !rect.contains_rect(comments_head)),
            "{name}: Comments head must sit outside the boxes"
        );
        let parent_box = boxes[2];
        let reply_box = boxes[3];
        assert!(
            reply_box.left() > parent_box.left() + 10.0,
            "{name}: reply box ({reply_box:?}) must be indented under parent ({parent_box:?})"
        );
        if let Some(folder) = std::env::var_os("PRW_PICTURES") {
            let image = harness.render().expect("draw the ticket body");
            let folder = Path::new(&folder);
            std::fs::create_dir_all(folder).unwrap();
            image.save(folder.join(name)).unwrap();
        }
    }
}

#[test]
fn the_comments_fold_draws_the_newest_comment_above_the_oldest() {
    let comments = vec![
        sample_comment(
            "1",
            None,
            "Lena Park",
            "2026-12-08T23:13:45.123+0200",
            "The oldest word on the export.",
        ),
        sample_comment(
            "2",
            None,
            "Sam Rowe",
            "2026-12-14T09:00:00.000+0200",
            "A middle word on the export.",
        ),
        sample_comment(
            "3",
            None,
            "Mara Quist",
            "2026-12-15T16:20:00.000+0200",
            "The newest word on the export.",
        ),
    ];
    let harness = body_harness(
        &theme::SPRING_NIGHT,
        doc(&json!([text("Export retries create duplicate rows.")])),
        comments,
    );
    let mut texts = Vec::new();
    for clipped in &harness.output().shapes {
        push_texts(&clipped.shape, &mut texts);
    }
    let top_of = |words: &str| {
        texts
            .iter()
            .find(|shape| shape.galley.text() == words)
            .unwrap_or_else(|| panic!("missing painted text {words:?}"))
            .pos
            .y
    };

    let newest = top_of("The newest word on the export.");
    let middle = top_of("A middle word on the export.");
    let oldest = top_of("The oldest word on the export.");

    assert!(
        newest < middle && middle < oldest,
        "newest ({newest}) must sit above the middle one ({middle}), and that above the oldest ({oldest})"
    );
}

#[test]
fn ticket_description_and_comment_render_code_blocks_with_square_copy_code_button() {
    let description = doc(&json!([
        {"type": "codeBlock", "content": [{"type": "text", "text": "SELECT 1;"}]}
    ]));
    let comments = vec![sample_comment(
        "1",
        None,
        "Alex Kim",
        "2026-12-01T10:02:00.000+0000",
        "```sh\necho ready\n```",
    )];
    let mut harness = body_harness(&theme::SPRING_NIGHT, description, comments);
    let buttons: Vec<Rect> = harness
        .query_all_by_role_and_label(egui::Role::Button, "Copy code")
        .map(|node| node.rect())
        .collect();
    assert_eq!(
        buttons.len(),
        2,
        "expected Copy code buttons in both description and comment"
    );
    for rect in &buttons {
        assert!(
            (rect.width() - rect.height()).abs() < 0.5,
            "Copy code button should be square, got {rect:?}"
        );
    }
    harness
        .query_all_by_role_and_label(egui::Role::Button, "Copy code")
        .next()
        .expect("description Copy code")
        .click();
    harness.step();
    let copied: Vec<String> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            egui::OutputCommand::CopyText(words) => Some(words.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(copied, vec!["SELECT 1;".to_string()]);
}

#[test]
fn ticket_description_wraps_wide_table_inside_box() {
    let description = doc(&json!([{
        "type": "table",
        "content": [
            {"type": "tableRow", "content": [
                cell("Service component"),
                cell("Responsibility in pipeline"),
                cell("Failure recovery behaviour")
            ]},
            {"type": "tableRow", "content": [
                cell("Order ingestion worker"),
                cell("Validates incoming payloads and writes them to the queue"),
                cell("Retries with exponential backoff until the dead-letter cap")
            ]}
        ]
    }]));
    let harness = body_harness(&theme::SPRING_NIGHT, description, Vec::new());
    let boxes = painted_boxes(&harness.output().shapes, &theme::SPRING_NIGHT);
    assert_eq!(boxes.len(), 1);
    let desc_box = boxes[0];
    let last_cell = harness
        .get_by_label("Retries with exponential backoff until the dead-letter cap")
        .rect();
    assert!(
        last_cell.right() <= desc_box.right() + 1.0,
        "table cell ({last_cell:?}) ran past description box ({desc_box:?})"
    );
    assert!(
        last_cell.height() > theme::ROW,
        "wide table cell should wrap across lines, height={}",
        last_cell.height()
    );
}

fn secondary_folds_world() -> prw_window::tickets::Tickets {
    let mut world =
        prw_window::tickets::Tickets::parse(common::ASKS_WORLD).expect("valid asks world");
    let row = ticket_row(&mut world, "API-303").expect("API-303 row");
    row.prs = vec![prw_window::tickets::OwnerLine {
        kind: "pr".into(),
        tone: "run".into(),
        label: String::new(),
        text: "api #194".into(),
        href: "https://github.example/acme/api/pull/194".into(),
        ..prw_window::tickets::OwnerLine::default()
    }];
    row.side = Some(Side {
        kind: "Story".into(),
        sprint: "Sprint 24".into(),
        points: "2".into(),
        assignee: "Sam Ortiz".into(),
        doc: doc(&json!([text("Keep the gateway backwards compatible.")])),
        decisions: vec![prw_window::tickets::Decision {
            id: "d1".into(),
            at: "2026-10-12T10:00:00Z".into(),
            says: "Keep dual-key verification".into(),
            link: "https://example.invalid/d/1".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    if let Some(card) = row.card.as_mut() {
        card.criteria = vec![prw_window::myprs::PlanCriterion {
            text: "Verify active signing keys".into(),
            status: "done".into(),
            ..Default::default()
        }];
    }
    world
}

#[test]
fn each_secondary_fold_of_ticket_detail_opens_closes_and_keeps_its_state() {
    let (mut harness, _, _) =
        window_answering("td-fold-heads.json", vec![Ok(secondary_folds_world())]);
    harness.get_by_label("Open Detail for API-303").click();
    harness.run_steps(4);
    let heads = [
        (
            "Description",
            "description",
            "Keep the gateway backwards compatible.",
        ),
        ("Plan", "detail_plan", "Verify active signing keys"),
        ("Linked PRs", "prs", "api #194 \u{2197}"),
        ("Decisions", "decisions", "Keep dual-key verification"),
        ("Comments", "comments", "No comments yet."),
        ("Automation", "automation", "Fully automatic"),
    ];
    for (head, part, inside) in heads {
        let shown = |harness: &Harness<'static, App>| in_rect(harness, inside, detail(harness));
        let kept = |harness: &Harness<'static, App>| {
            harness
                .state()
                .state
                .folds
                .open(&Folds::ticket_part("API-303", part), false)
        };
        assert!(!shown(&harness), "{head} starts closed");
        for open in [true, false] {
            harness
                .get_by_role_and_label(egui::Role::Button, head)
                .click();
            harness.run_steps(3);
            assert_eq!(shown(&harness), open, "{head} shows its content: {open}");
            assert_eq!(kept(&harness), open, "{head} keeps its state: {open}");
        }
    }
}

#[test]
fn calm_ticket_detail_surfaces_needs_your_answer_first_and_folds_secondary_sections() {
    use prw_ui::themes::Scheme;
    let world = secondary_folds_world();

    for dark in [true, false] {
        let (mut harness, _, _) =
            window_answering(&format!("calm-td-{dark}.json"), vec![Ok(world.clone())]);
        theme::install(&harness.ctx, Scheme::default_for(dark).palette);
        harness.get_by_label("Open Detail for API-303").click();
        harness.run_steps(4);

        let rect = detail(&harness);
        assert!(in_rect(&harness, "Needs your answer", rect));
        assert!(in_rect(&harness, "Reply in Chat \u{203a}", rect));
        let answer_y = harness
            .query_all_by_label("Needs your answer")
            .find(|n| rect.contains_rect(n.rect()))
            .unwrap()
            .rect()
            .top();
        let read_y = harness
            .query_all_by_label("Read \u{2713}")
            .find(|n| rect.contains_rect(n.rect()))
            .unwrap()
            .rect()
            .top();
        assert!(
            answer_y < read_y,
            "Needs your answer ({answer_y}) sits above pipeline strip ({read_y})"
        );

        for fold in [
            "Description",
            "Plan",
            "Linked PRs",
            "Decisions",
            "Comments",
            "Automation",
        ] {
            harness.get_by_role_and_label(egui::Role::Button, fold);
        }
        assert!(
            !in_rect(&harness, "Keep the gateway backwards compatible.", rect),
            "Description starts collapsed in Detail"
        );
        assert!(
            !in_rect(&harness, "Verify active signing keys", rect),
            "Plan starts collapsed in Detail"
        );
        assert!(
            !in_rect(&harness, "api #194", rect),
            "Linked PRs starts collapsed in Detail"
        );
        assert!(
            !in_rect(&harness, "Keep dual-key verification", rect),
            "Decisions starts collapsed in Detail"
        );
        assert!(
            !in_rect(&harness, "Fully automatic", rect),
            "Automation starts collapsed in Detail"
        );

        harness.get_by_label("Expand ticket").click();
        harness.run_steps(4);
        harness.get_by_label("Keep the gateway backwards compatible.");
        harness.get_by_label("Close the ticket").click();
        harness.run_steps(4);
    }
}

#[test]
fn needs_your_answer_shows_multi_choices_and_question_reply_and_round() {
    let mut world =
        prw_window::tickets::Tickets::parse(common::ASKS_WORLD).expect("valid asks world");
    let row = ticket_row(&mut world, "API-303").expect("API-303 row");
    if let Some(card) = row.card.as_mut() {
        card.dialog = Some(prw_window::tickets::CardDialog {
            id: "d-multi".into(),
            n: 0,
            of: 1,
            text: "Pick any target services".into(),
            choices: vec!["Option A".into(), "Option B".into()],
            multi: true,
        });
        card.questions = vec![prw_window::tickets::CardQuestion {
            key: "API-303".into(),
            text: "Confirm the fallback path".into(),
            answer: None,
            reply: Some("Previous reply".into()),
            version: Some(prw_types::StateVersion::new(1)),
            drafts: Vec::new(),
            round: vec![prw_window::tickets::RoundQuestion {
                text: "Sub-question?".into(),
                recommended: "Keep it".into(),
                said: String::new(),
                ..Default::default()
            }],
            ..Default::default()
        }];
    }
    let (mut harness, _, _) = window_answering("td-multi-round.json", vec![Ok(world)]);
    harness.get_by_label("Open Detail for API-303").click();
    harness.run_steps(4);

    let rect = detail(&harness);
    assert!(in_rect(&harness, "Option A \u{b7} Option B", rect));
    assert!(in_rect(&harness, "Reply in Chat \u{203a}", rect));
    assert!(in_rect(&harness, "Previous reply", rect));
    assert!(in_rect(&harness, "Sub-question?", rect));
    assert!(in_rect(&harness, "Recommended: Keep it", rect));
}

fn talk(key: &str, threads: usize, replies: usize) -> Vec<Comment> {
    (0..threads)
        .flat_map(|thread| {
            let first = format!("{key}-{thread}");
            (0..=replies).map(move |at| Comment {
                key: key.into(),
                id: if at == 0 {
                    first.clone()
                } else {
                    format!("{first}-{at}")
                },
                who: format!("Writer {thread}.{at}"),
                full: format!("2026-12-01T{:02}:{:02}:00.000+0000", 23 - thread % 24, at),
                parent: (at > 0).then(|| first.clone()),
                body: doc(&json!([text(&format!("Words {thread}.{at} on {key}"))])),
                ..Comment::default()
            })
        })
        .collect()
}

fn fold_row(harness: &Harness<'static, App>, title: &str) -> Vec<String> {
    let row = harness
        .get_by_role_and_label(egui::Role::Button, title)
        .rect();
    painted::painted(harness)
        .into_iter()
        .filter(|text| row.contains(text.rect.center()))
        .map(|text| text.words)
        .collect()
}

fn talked_about(name: &str, comments: Vec<Comment>) -> Harness<'static, App> {
    Pictured::with(comments, &[]).window(name, "API-212").0
}

#[test]
fn an_opened_ticket_threads_its_comments_once_and_not_at_every_frame() {
    Loads::reset();
    let mut harness = talked_about("td-threads-once", talk("API-212", 10, 2));

    harness.run_steps(30);
    assert_eq!(
        fold_row(&harness, "Comments"),
        ["Comments", " \u{b7} 30", "Writer 0.0, Writer 0.1"]
    );
    assert_eq!(Loads::count(Load::CommentThreads), 1, "all folds shut");

    press(&mut harness, "Comments");
    harness.run_steps(30);
    assert!(in_rect(&harness, "Words 0.0 on API-212", detail(&harness)));
    assert_eq!(Loads::count(Load::CommentThreads), 1, "the comments open");
}

#[test]
fn an_opened_ticket_parses_each_text_once_and_its_description_only_when_opened() {
    Loads::reset();
    let mut harness = talked_about("td-texts-once", talk("API-212", 10, 2));

    press(&mut harness, "Comments");
    harness.run_steps(30);
    assert_eq!(Loads::count(Load::TicketText), 30, "one per comment");

    press(&mut harness, "Description");
    harness.run_steps(30);
    assert_eq!(Loads::count(Load::TicketText), 31, "and the description");
}

#[test]
fn only_a_real_table_gives_the_description_its_hint_and_a_new_text_is_read_again() {
    let mut world = stages_world();
    let (mut harness, _, _) = window_answering("td-spec-hint.json", vec![Ok(world.clone())]);
    pick(&mut harness, STORY);
    press(&mut harness, "Description");
    let words_only = |words: &str| doc(&json!([text(words)]));
    let nested = doc(&json!([{"type": "expand", "content": heading_and_table()["content"]}]));
    let plain = vec!["Description"];
    let tabled = vec!["Description", "with a table"];
    for (body, row, words) in [
        (words_only("table"), &plain, "table"),
        (heading_and_table(), &tabled, "Cell A1"),
        (words_only("No grid"), &plain, "No grid"),
        (nested, &tabled, "Cell B2"),
        (json!("\"table\""), &plain, "\"table\""),
    ] {
        ticket_row(&mut world, "API-212")
            .and_then(|row| row.side.as_mut())
            .expect("the story has a side")
            .doc = body;
        harness.state_mut().state.tickets.answer = Some(world.clone());
        harness.run_steps(3);
        assert_eq!(&fold_row(&harness, "Description"), row, "{words}");
        assert!(in_rect(&harness, words, detail(&harness)), "{words}");
    }
}

#[test]
fn another_ticket_shows_its_own_comments_count_and_writers() {
    let mut comments = talk("API-212", 2, 1);
    comments.extend(talk("API-213", 1, 0).into_iter().map(|one| Comment {
        who: "Ana Lopes".into(),
        ..one
    }));
    let mut harness = talked_about("td-other-ticket", comments);
    press(&mut harness, "Comments");
    assert_eq!(
        fold_row(&harness, "Comments"),
        ["Comments", " \u{b7} 4", "Writer 0.0, Writer 0.1"]
    );
    assert!(in_rect(&harness, "Words 1.1 on API-212", detail(&harness)));

    harness.state_mut().state.tickets.picked = Some("API-213".into());
    harness.run_steps(4);
    press(&mut harness, "Comments");

    assert_eq!(
        fold_row(&harness, "Comments"),
        ["Comments", " \u{b7} 1", "Ana Lopes"]
    );
    let rect = detail(&harness);
    assert!(in_rect(&harness, "Words 0.0 on API-213", rect));
    assert!(!in_rect(&harness, "Words 1.1 on API-212", rect));
}

#[test]
fn a_failed_read_of_the_comments_keeps_its_own_words() {
    let failed = |answer| match TicketComments::of("API-212", answer) {
        TicketComments::Failed(why) => why,
        TicketComments::Reading(_) | TicketComments::Read(_) => panic!("a failed read"),
    };
    assert_eq!(
        failed(Err("no network".into())),
        "Can't read Jira comments: no network"
    );
    assert_eq!(
        failed(Ok(Comments {
            ok: Some(false),
            message: "Jira says no".into(),
            rows: talk("API-212", 1, 0),
        })),
        "Jira says no"
    );
}

#[test]
fn detail_reply_in_chat_opens_subtask_questions_owning_chat_key() {
    let mut world = stages_world();
    let row = ticket_row(&mut world, "API-212").expect("the story row");
    row.card = Some(prw_window::tickets::TicketCard {
        questions: vec![prw_window::tickets::CardQuestion {
            key: "API-11".into(),
            chat_key: "API-10".into(),
            text: "Which path?".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let (mut harness, _, _) = window_answering("td-subtask-chat-key.json", vec![Ok(world)]);
    pick(&mut harness, STORY);
    press(&mut harness, "Reply in Chat \u{203a}");
    let tab = harness.state().state.chats.current().expect("a chat");
    let using = tab.using.as_ref().expect("a chat about something");
    assert_eq!(
        using.title,
        prw_window::chatstate::ChatUse::ticket("API-10").title
    );
}

#[test]
fn detail_needs_answer_shows_accept_recommended_and_omits_when_missing() {
    let mut world = stages_world();
    let row = ticket_row(&mut world, "API-212").expect("the story row");
    row.card = Some(prw_window::tickets::TicketCard {
        questions: vec![prw_window::tickets::CardQuestion {
            key: "API-11".into(),
            chat_key: "API-10".into(),
            text: "Keep the fee?".into(),
            round: vec![prw_window::tickets::RoundQuestion {
                n: Some(0),
                text: "Keep the fee?".into(),
                recommended: "Keep the fee.".into(),
                said: String::new(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    });
    let (mut harness, _, handles) = window_answering("td-accept-one.json", vec![Ok(world)]);
    *handles.answer.lock().unwrap() = None;
    pick(&mut harness, STORY);
    let rect = detail(&harness);
    assert!(in_rect(&harness, "Reply in Chat \u{203a}", rect));
    assert!(in_rect(&harness, "Accept recommended", rect));
    harness
        .query_all_by_label("Accept recommended")
        .find(|node| rect.contains_rect(node.rect()))
        .expect("Accept recommended in Detail")
        .click();
    harness.run_steps(4);
    assert!(in_rect(&harness, "Sending\u{2026}", detail(&harness)));
    assert_eq!(
        handles.actions.lock().unwrap().as_slice(),
        &[prw_window::prw::CardAction::Ticket {
            key: "API-11".into(),
            version: Some(prw_types::StateVersion(10)),
            press: prw_window::prw::TicketPress::Mark {
                marks: vec![json!({"n": 0, "accept": true})],
            },
        }]
    );

    let mut world_all = stages_world();
    let row = ticket_row(&mut world_all, "API-212").expect("the story row");
    row.card = Some(prw_window::tickets::TicketCard {
        questions: vec![prw_window::tickets::CardQuestion {
            key: "API-10".into(),
            text: "Two choices".into(),
            round: vec![
                prw_window::tickets::RoundQuestion {
                    n: Some(0),
                    text: "First?".into(),
                    recommended: "A".into(),
                    said: String::new(),
                    ..Default::default()
                },
                prw_window::tickets::RoundQuestion {
                    n: Some(1),
                    text: "Second?".into(),
                    recommended: "B".into(),
                    said: String::new(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    });
    let (mut harness, _, _) = window_answering("td-accept-all.json", vec![Ok(world_all)]);
    pick(&mut harness, STORY);
    assert!(in_rect(
        &harness,
        "Accept all recommended",
        detail(&harness)
    ));

    let mut world_missing = stages_world();
    let row = ticket_row(&mut world_missing, "API-212").expect("the story row");
    row.card = Some(prw_window::tickets::TicketCard {
        questions: vec![prw_window::tickets::CardQuestion {
            key: "API-10".into(),
            text: "No recommendation".into(),
            round: vec![prw_window::tickets::RoundQuestion {
                n: Some(0),
                text: "First?".into(),
                recommended: String::new(),
                said: String::new(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    });
    let (mut harness, _, _) = window_answering("td-accept-missing.json", vec![Ok(world_missing)]);
    pick(&mut harness, STORY);
    let rect = detail(&harness);
    assert!(!in_rect(&harness, "Accept recommended", rect));
    assert!(!in_rect(&harness, "Accept all recommended", rect));
    assert!(in_rect(&harness, "Reply in Chat \u{203a}", rect));
}

#[test]
fn detail_shows_parked_reason_and_resume_beside_stop() {
    let mut world = stages_world();
    let row = ticket_row(&mut world, "API-212").expect("the story row");
    row.stop = true;
    row.stop_ask = Some(prw_window::tickets::StopAsk {
        title: "Stop API-212?".into(),
        sub: "Ends the session.".into(),
    });
    row.button = Some(
        serde_json::from_value(json!({"label": "Resume", "act": "start", "primary": false}))
            .unwrap(),
    );
    let stage = row.stage.get_or_insert_with(Default::default);
    stage.parked = true;
    stage.text = "Planning \u{b7} parked: watch closed stuck session".into();
    let (mut harness, _, _) = window_answering("td-parked.json", vec![Ok(world)]);
    pick(&mut harness, STORY);
    let rect = detail(&harness);
    assert!(
        painted_texts(&harness).iter().any(|t| {
            t.galley.text() == "Planning \u{b7} parked: watch closed stuck session"
                && rect.contains(t.pos)
        }),
        "Detail shows parked stage + reason"
    );
    assert!(in_rect(&harness, "Resume", rect));
    assert!(in_rect(&harness, "Stop", rect));
}

#[test]
fn switching_tickets_keeps_detail_scroll_position_separate() {
    let mut world = stages_world();
    for key in ["API-212", "API-230"] {
        let row = ticket_row(&mut world, key).expect("ticket row");
        row.steps = Some(prw_window::tickets::StepsView {
            list: (0..25)
                .map(|i| step("agent", &format!("{key} step {i}"), StepState::Open))
                .collect(),
            mixed: false,
            ..Default::default()
        });
    }
    let (mut harness, _, _) = window_answering("td-scroll-separate.json", vec![Ok(world)]);
    harness.set_size(egui::vec2(1200.0, 380.0));
    harness.run_steps(4);
    pick(&mut harness, STORY);
    let top_y = harness
        .query_all_by_label(STORY)
        .map(|node| node.rect())
        .find(|rect| detail(&harness).contains(rect.center()))
        .expect("story title in detail")
        .top();

    let area = detail(&harness);
    common::wheel(&mut harness, area.center(), -300.0);
    let scrolled_y = harness
        .query_all_by_label(STORY)
        .map(|node| node.rect())
        .find(|rect| rect.left() >= area.left())
        .expect("story title after scroll")
        .top();
    assert!(
        scrolled_y < top_y - 40.0,
        "ticket A should scroll down: before={top_y}, after={scrolled_y}"
    );

    pick(&mut harness, PICKED);
    let second_y = harness
        .query_all_by_label(PICKED)
        .map(|node| node.rect())
        .find(|rect| rect.left() >= area.left())
        .expect("second ticket title in detail")
        .top();
    assert!(
        (second_y - top_y).abs() <= 1.0,
        "ticket B must start at top without inheriting ticket A scroll: second={second_y}, top={top_y}"
    );
}

#[test]
fn ready_subtask_shows_tree_link_and_green_start_button_in_detail() {
    use egui_kittest::kittest::NodeT;

    let mut world = stages_world();
    let story = ticket_row(&mut world, "API-212").expect("story");
    story.subtasks.push(TicketRow {
        key: "API-218".into(),
        title: "Wire retry metric".into(),
        url: "https://jira.example/browse/API-218".into(),
        status: "To Do".into(),
        tone: "todo".into(),
        button: Some(
            serde_json::from_value(json!({
                "label": "Start",
                "act": "start",
                "primary": false,
                "title": "Starts API-218 alone"
            }))
            .unwrap(),
        ),
        ..TicketRow::default()
    });
    let (mut harness, _, _) = window_answering("td-subtask-ready.json", vec![Ok(world)]);
    let list_rect = harness
        .state()
        .pane_rect(Pane::Tickets)
        .expect("Tickets is drawn");
    pick(&mut harness, STORY);
    pick(&mut harness, "Wire retry metric");
    let det_rect = detail(&harness);

    let tree_links: Vec<_> = harness
        .query_all_by_role_and_label(egui::Role::Link, "Start")
        .filter(|node| list_rect.contains_rect(node.rect()))
        .collect();
    assert_eq!(tree_links.len(), 1, "subtask Start is a calm link in tree");
    let tree_buttons: Vec<_> = harness
        .query_all_by_role_and_label(egui::Role::Button, "Start")
        .filter(|node| list_rect.contains_rect(node.rect()))
        .collect();
    assert!(
        tree_buttons.is_empty(),
        "subtask Start is not a green box in tree"
    );

    let detail_start = harness
        .query_all_by_role_and_label(egui::Role::Button, "Start")
        .find(|node| det_rect.contains_rect(node.rect()))
        .expect("Detail promotes subtask Start to main green button");
    assert!(!detail_start.accesskit_node().is_disabled());

    detail_start.click();
    harness.run_steps(4);
    harness.get_by_label("Start API-218");
}

#[test]
fn held_subtask_shows_no_tree_start_and_disabled_detail_start_with_tooltip() {
    use egui_kittest::kittest::NodeT;

    let mut world = stages_world();
    let story = ticket_row(&mut world, "API-212").expect("story");
    story.subtasks.push(TicketRow {
        key: "API-219".into(),
        title: "Wait for upstream schema".into(),
        url: "https://jira.example/browse/API-219".into(),
        status: "To Do".into(),
        tone: "todo".into(),
        button: None,
        start_held: Some("Blocked by API-99".into()),
        ..TicketRow::default()
    });
    let (mut harness, _, handles) = window_answering("td-subtask-held.json", vec![Ok(world)]);
    let list_rect = harness
        .state()
        .pane_rect(Pane::Tickets)
        .expect("Tickets is drawn");
    pick(&mut harness, STORY);
    pick(&mut harness, "Wait for upstream schema");
    let det_rect = detail(&harness);

    assert!(
        harness
            .query_all_by_label("Start")
            .all(|node| !list_rect.contains_rect(node.rect())),
        "held subtask keeps tree clean without Start"
    );

    let detail_start = harness
        .query_all_by_role_and_label(egui::Role::Button, "Start")
        .find(|node| det_rect.contains_rect(node.rect()))
        .expect("Detail renders disabled Start button");
    assert!(detail_start.accesskit_node().is_disabled());
    assert_eq!(
        detail_start.accesskit_node().description().as_deref(),
        Some("Blocked by API-99")
    );

    detail_start.hover();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("Blocked by API-99")
            .next()
            .is_some(),
        "hovering disabled Start shows hold reason tooltip"
    );

    harness
        .query_all_by_role_and_label(egui::Role::Button, "Start")
        .find(|node| det_rect.contains_rect(node.rect()))
        .unwrap()
        .click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Start API-219").is_none());
    assert!(handles.actions.lock().unwrap().is_empty());
}
