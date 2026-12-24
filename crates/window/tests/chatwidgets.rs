use crate::common;
use common::label_shown;

use crate::common::Told;
use common::watching::{posted, window, Seen, Watching};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_action::a2ui::Drawn;
use prw_ui::surface::Node;
use prw_window::app::App;
use prw_window::chat::Fields;
use prw_window::chatstate::ChatUse;
use prw_window::chatsurface::ChatSurface;
use prw_window::pane::Pane;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const WIDGETS: &str = include_str!("worlds/chat-widget.json");

fn world(change: impl FnOnce(&mut Value)) -> Told {
    let mut body: Value = serde_json::from_str(WIDGETS).unwrap();
    change(&mut body);
    Told { ok: true, body }
}

fn widgets(name: &str, answers: Vec<Told>) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let answers = if answers.is_empty() {
        vec![world(|_| {})]
    } else {
        answers
    };
    let mut harness = window(name, prw.tool_read_answers("/api/chat", answers));
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    (harness, seen)
}

fn the_box_is_empty(harness: &Harness<'static, App>) -> bool {
    harness
        .state()
        .state
        .chats
        .current()
        .is_some_and(|chat| chat.input.text.is_empty() && chat.input.rows.is_empty())
}

fn press(harness: &mut Harness<'static, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(6);
}

#[test]
fn chat_about_this_closes_only_its_widget_and_puts_nothing_in_the_box() {
    let (mut harness, seen) = widgets("chat-widget-chat-about.json", vec![]);
    assert!(label_shown(&harness, "Rename orders #186?"));
    press(&mut harness, "Chat about this");
    assert_eq!(
        posted(&seen, "/api/chat/widget/close"),
        vec![json!({"id": "ab12cd34", "n": 2})]
    );
    assert!(!label_shown(&harness, "Rename orders #186?"));
    assert!(label_shown(&harness, "Auto-fix is on for orders #186."));
    assert!(the_box_is_empty(&harness));
}

#[test]
fn dismiss_closes_only_its_widget_and_puts_nothing_in_the_box() {
    let (mut harness, seen) = widgets("chat-widget-dismiss.json", vec![]);
    press(&mut harness, "Dismiss");
    assert_eq!(
        posted(&seen, "/api/chat/widget/close"),
        vec![json!({"id": "ab12cd34", "n": 3})]
    );
    assert!(!label_shown(&harness, "Auto-fix is on for orders #186."));
    assert!(label_shown(&harness, "Rename orders #186?"));
    assert!(the_box_is_empty(&harness));
}

#[test]
fn a_widgets_button_posts_its_action_once() {
    let (mut harness, seen) = widgets("chat-widget-press.json", vec![]);
    press(&mut harness, "Post the note");
    assert_eq!(
        posted(&seen, "/api/chat/widget"),
        vec![
            json!({"id": "ab12cd34", "n": 2, "label": "Post the note", "key": "post",
            "action": {"name": "rename", "sourceComponentId": "post",
                "context": {"pr": "orders#186", "title": "Void the payment check"}}})
        ]
    );
    assert!(the_box_is_empty(&harness));
}

fn disabled(harness: &Harness<'static, App>, label: &str) -> bool {
    harness
        .get_by_role_and_label(Role::Button, label)
        .accesskit_node()
        .is_disabled()
}

#[test]
fn a_press_on_one_row_of_a_list_of_buttons_leaves_the_other_rows_open() {
    let rows = world(|body| {
        body["messages"].as_array_mut().unwrap().push(json!({"n": 4,
            "at": "2026-11-23T14:34:00Z", "who": "session", "kind": "surface", "run": false,
            "settled": false, "buttons": [], "text": "",
            "fields": {"surfaceId": "repos", "acted": ["pick@/items/0"], "messages": [
                {"version": "1.0", "createSurface": {"surfaceId": "repos", "catalogId": "basic",
                    "components": [
                        {"id": "root", "component": "List",
                            "children": {"componentId": "pick", "path": "/items"}},
                        {"id": "pick", "component": "Button", "child": "pick-text",
                            "action": {"event": {"name": "pick",
                                "context": {"repo": {"@path": "name"}}}}},
                        {"id": "pick-text", "component": "Text",
                            "text": {"@call": "formatString",
                                "args": {"value": "Pick ${name}"}}}],
                    "dataModel": {"items": [{"name": "orders"}, {"name": "billing"}]}}}]}}));
    });
    let (mut harness, seen) = widgets("chat-widget-rows.json", vec![rows]);
    assert!(disabled(&harness, "Pick orders"), "the row pressed");
    assert!(!disabled(&harness, "Pick billing"), "another row");
    harness
        .get_by_role_and_label(Role::Button, "Pick billing")
        .click();
    harness.run_steps(6);
    assert_eq!(
        posted(&seen, "/api/chat/widget"),
        vec![
            json!({"id": "ab12cd34", "n": 4, "label": "Pick billing", "key": "pick@/items/1",
            "action": {"name": "pick", "sourceComponentId": "pick",
                "context": {"repo": "billing"}}})
        ]
    );
}

#[test]
fn text_typed_in_a_field_stays_across_a_read_and_goes_in_the_actions_context() {
    let (mut harness, seen) = widgets("chat-widget-typed.json", vec![]);
    let field = harness.get_by_role_and_label(Role::TextInput, "Title");
    field.click();
    field.type_text(" now");
    harness.run_steps(4);
    press(&mut harness, "Post the note");
    press(&mut harness, "Post the note");
    let titles: Vec<Value> = posted(&seen, "/api/chat/widget")
        .iter()
        .map(|body| body["action"]["context"]["title"].clone())
        .collect();
    assert_eq!(titles.len(), 2, "{titles:?}");
    for title in titles {
        assert!(
            title.as_str().is_some_and(|said| said.contains("now")),
            "{title}"
        );
    }
}

#[test]
fn a_data_update_changes_the_widget_shown_in_place() {
    let later = world(|body| {
        body["messages"][2]["fields"]["messages"]
            .as_array_mut()
            .unwrap()
            .push(
                json!({"version": "1.0", "updateDataModel": {"surfaceId": "switch",
                "path": "/line", "value": "Auto-fix is off for orders #186."}}),
            );
    });
    let (mut harness, _) = widgets("chat-widget-update.json", vec![world(|_| {}), later]);
    assert!(label_shown(&harness, "Auto-fix is on for orders #186."));
    press(&mut harness, "Post the note");
    assert!(label_shown(&harness, "Auto-fix is off for orders #186."));
    assert!(!label_shown(&harness, "Auto-fix is on for orders #186."));
}

#[test]
fn a_press_reads_as_your_bubble_with_its_label() {
    let pressed = world(|body| {
        body["messages"].as_array_mut().unwrap().push(json!({"n": 4,
            "at": "2026-11-23T14:35:00Z", "who": "you", "kind": "action", "run": false,
            "settled": false, "buttons": [], "text": "Post the note",
            "fields": {"a2ui": {"version": "1.0", "action": {"name": "rename"}}}}));
    });
    let (harness, _) = widgets("chat-widget-bubble.json", vec![pressed]);
    let label = harness
        .query_all_by_label("Post the note")
        .find(|node| node.accesskit_node().role() != Role::Button);
    assert!(label.is_some(), "the press reads as a bubble");
    assert!(
        !label_shown(&harness, "action"),
        "no card label for a press"
    );
}

fn kind(node: &Node) -> &'static str {
    match node {
        Node::Text { .. } => "Text",
        Node::Row { .. } => "Row",
        Node::Column { .. } => "Column",
        Node::List { .. } => "List",
        Node::Card(_) => "Card",
        Node::Divider { .. } => "Divider",
        Node::Button { .. } => "Button",
        Node::TextField { .. } => "TextField",
        Node::CheckBox { .. } => "CheckBox",
        Node::Choice { .. } => "ChoicePicker",
        Node::Slider { .. } => "Slider",
        Node::Modal { .. } => "Modal",
        Node::Tabs { .. } => "Tabs",
    }
}

#[test]
fn every_component_of_drawn_gives_its_own_node() {
    let mut components = vec![json!({"id": "label", "component": "Text", "text": "Words"})];
    let mut ids = Vec::new();
    for name in Drawn::COMPONENTS {
        let id = format!("a-{name}");
        components.push(json!({"id": id, "component": name, "text": "Words",
            "children": ["label"], "child": "label", "trigger": "label", "content": "label",
            "tabs": [{"title": "One", "child": "label"}], "options": [],
            "action": {"event": {"name": "go"}}, "label": "Words", "value": "x"}));
        ids.push(id);
    }
    ids.push("a-Video".into());
    components.push(json!({"id": "a-Video", "component": "Video", "url": "x"}));
    components.push(json!({"id": "root", "component": "Column", "children": ids}));
    let fields = Fields {
        messages: vec![
            json!({"version": "1.0", "createSurface": {"surfaceId": "all",
            "catalogId": "basic", "components": components}}),
        ],
        ..Fields::default()
    };
    let mut surface = ChatSurface::default();
    surface.take(&fields);
    let Node::Column { children, .. } = surface.node() else {
        panic!("the root is a Column");
    };
    let kinds: Vec<&str> = children.iter().map(kind).collect();
    let mut want: Vec<&str> = Drawn::COMPONENTS.to_vec();
    want.push("Text");
    assert_eq!(kinds, want);
    assert_eq!(
        children.last(),
        Some(&Node::Text {
            words: "Video".into(),
            caption: true
        })
    );
}

#[test]
fn surface_card_draws_single_raised_frame_with_split_footer() {
    let (harness, _) = widgets("chat-widget-single-frame.json", vec![]);
    let t = prw_ui::theme::tokens(&harness.ctx);
    let ask = harness.get_by_label("Rename orders #186?").rect();
    let post = harness.get_by_label("Post the note").rect();
    let close = harness.get_by_label("Chat about this");
    let close_rect = close.rect();
    assert_eq!(close.accesskit_node().role(), Role::Link);
    assert!(
        (post.center().y - close_rect.center().y).abs() <= 2.0 && post.right() < close_rect.left(),
        "Post the note ({post:?}) must sit left of Chat about this ({close_rect:?}) on the same footer row"
    );
    let frames: Vec<_> = common::painted::shapes(&harness.output().shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            eframe::egui::Shape::Rect(r)
                if r.rect.contains_rect(ask)
                    && r.stroke != eframe::egui::Stroke::NONE
                    && r.rect.height() < 320.0 =>
            {
                Some(r)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        frames.len(),
        1,
        "surface with root Node::Card must draw one outer frame, got {frames:?}"
    );
    let card = frames[0];
    assert_eq!(card.fill, t.raised, "surface card fill must be t.raised");
    assert_eq!(
        card.stroke.color, t.hair,
        "surface card border must be 1 px t.hair"
    );
    let left_pad = ask.left() - card.rect.left();
    let top_pad = ask.top() - card.rect.top();
    assert!(
        (left_pad - f32::from(prw_ui::theme::CARD_PAD_X)).abs() <= 1.5,
        "surface card left pad ({left_pad}) should match CARD_PAD_X"
    );
    assert!(
        (top_pad - f32::from(prw_ui::theme::CARD_PAD_Y)).abs() <= 1.5,
        "surface card top pad ({top_pad}) should match CARD_PAD_Y"
    );
}
