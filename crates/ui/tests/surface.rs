use egui::accesskit::Role;
use egui::{vec2, Context, Key};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::surface::{FieldKind, Held, Look, Node, Place};
use prw_ui::surfaceview::{SurfaceGo, SurfaceView};
use prw_ui::theme::{self, SPRING_NIGHT};

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    prw_ui::kit_harness::semibold_as_regular(ctx);
    egui_extras::install_image_loaders(ctx);
}

struct Shown {
    root: Node,
    pressed: Vec<String>,
    gone: Vec<SurfaceGo>,
}

fn text(words: &str) -> Node {
    Node::Text {
        words: words.to_owned(),
        caption: false,
    }
}

fn button(id: &str, words: &str, acts: bool, open: bool) -> Node {
    Node::Button {
        id: id.to_owned(),
        face: Box::new(text(words)),
        look: Look::Main,
        acts,
        open,
    }
}

fn field(fault: &str) -> Node {
    Node::TextField {
        id: "summary".to_owned(),
        label: "Title".to_owned(),
        value: "Add".to_owned(),
        hint: "The PR's title".to_owned(),
        kind: FieldKind::Short,
        fault: fault.to_owned(),
    }
}

fn column(children: Vec<Node>) -> Node {
    Node::Column {
        children,
        place: Place::Start,
    }
}

fn showing(root: Node, pressed: &[&str]) -> Harness<'static, Shown> {
    showing_wide(root, pressed, 480.0)
}

fn showing_wide(root: Node, pressed: &[&str], width: f32) -> Harness<'static, Shown> {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, 360.0))
        .with_accessibility_check(true)
        .build_ui_state(
            |ui, shown: &mut Shown| {
                let view = SurfaceView {
                    root: &shown.root,
                    pressed: &shown.pressed,
                    busy: None,
                    fault: "",
                    text: None,
                };
                if let Some(go) = view.show(ui) {
                    shown.gone.push(go);
                }
            },
            Shown {
                root,
                pressed: pressed.iter().map(|p| (*p).to_owned()).collect(),
                gone: Vec::new(),
            },
        );
    harness.run_steps(2);
    harness
}

#[test]
fn a_widget_with_an_act_closes_by_chat_about_this_and_one_without_by_dismiss() {
    let acting = showing(
        column(vec![text("Ready"), button("make", "Create it", true, true)]),
        &[],
    );
    assert!(acting.query_by_label("Chat about this").is_some());
    assert!(acting.query_by_label("Dismiss").is_none());
    let telling = showing(column(vec![text("Auto-fix is on.")]), &[]);
    assert!(telling.query_by_label("Dismiss").is_some());
    assert!(telling.query_by_label("Chat about this").is_none());
}

#[test]
fn the_closing_button_gives_close_and_a_button_gives_its_press() {
    let mut harness = showing(column(vec![button("make", "Create it", true, true)]), &[]);
    harness.get_by_label("Create it").click();
    harness.run();
    harness.get_by_label("Chat about this").click();
    harness.run();
    assert_eq!(
        harness.state().gone,
        vec![SurfaceGo::Press("make".to_owned()), SurfaceGo::Close]
    );
}

#[test]
fn a_pressed_button_and_a_button_with_a_failing_check_give_no_press() {
    let root = column(vec![
        button("make", "Create it", true, true),
        button("post", "Post it", true, false),
    ]);
    let mut harness = showing(root, &["make"]);
    harness.get_by_label("Create it").click();
    harness.run();
    harness.get_by_label("Post it").click();
    harness.run();
    assert_eq!(harness.state().gone, Vec::<SurfaceGo>::new());
}

#[test]
fn typing_in_a_field_and_ticking_a_box_give_a_write_with_the_id() {
    let root = column(vec![
        field(""),
        Node::CheckBox {
            id: "notify".to_owned(),
            label: "Tell the reviewers".to_owned(),
            on: true,
            fault: String::new(),
        },
    ]);
    let mut harness = showing(root, &[]);
    let input = harness.get_by_role_and_label(Role::TextInput, "Title");
    input.click();
    input.type_text("s");
    harness.run_steps(2);
    harness.get_by_label("Tell the reviewers").click();
    harness.run();
    let gone = &harness.state().gone;
    assert!(
        gone.iter().any(|go| matches!(
            go,
            SurfaceGo::Write(id, Held::Text(now)) if id == "summary" && now.contains('s')
        )),
        "{gone:?}"
    );
    assert!(
        gone.contains(&SurfaceGo::Write("notify".to_owned(), Held::Flag(false))),
        "{gone:?}"
    );
}

#[test]
fn a_field_with_a_fault_shows_its_message() {
    let quiet = showing(column(vec![field("")]), &[]);
    assert!(quiet.query_by_label("Write a title.").is_none());
    let faulty = showing(column(vec![field("Write a title.")]), &[]);
    assert!(faulty.query_by_label("Write a title.").is_some());
}

#[test]
fn a_modal_opens_on_its_trigger_and_closes_on_esc() {
    let root = Node::Modal {
        id: "details".to_owned(),
        trigger: Box::new(button("open", "Open details", false, true)),
        content: Box::new(text("Inside the dialog")),
    };
    let mut harness = showing(root, &[]);
    assert!(harness.query_by_label("Inside the dialog").is_none());
    harness.get_by_label("Open details").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Inside the dialog").is_some());
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert!(harness.query_by_label("Inside the dialog").is_none());
    assert_eq!(harness.state().gone, Vec::<SurfaceGo>::new());
}

#[test]
fn tabs_show_only_the_picked_child() {
    let root = Node::Tabs {
        id: "views".to_owned(),
        tabs: vec![
            ("First".to_owned(), text("One body")),
            ("Second".to_owned(), text("Two body")),
        ],
    };
    let mut harness = showing(root, &[]);
    assert!(harness.query_by_label("One body").is_some());
    assert!(harness.query_by_label("Two body").is_none());
    harness.get_by_label("Second").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("One body").is_none());
    assert!(harness.query_by_label("Two body").is_some());
}

#[test]
fn every_node_kind_draws_with_no_unnamed_widget() {
    let root = column(vec![
        Node::Row {
            children: vec![text("Left"), Node::Divider { upright: true }, text("Right")],
            place: Place::Center,
        },
        Node::List {
            children: vec![text("One"), text("Two")],
            across: true,
        },
        Node::Card(Box::new(field(""))),
        Node::Divider { upright: false },
        Node::CheckBox {
            id: "tick".to_owned(),
            label: "Tick".to_owned(),
            on: false,
            fault: String::new(),
        },
        Node::Choice {
            id: "who".to_owned(),
            label: "Reviewers".to_owned(),
            options: vec![
                ("ana".to_owned(), "Ana".to_owned()),
                ("bo".to_owned(), "Bo".to_owned()),
            ],
            picked: vec!["ana".to_owned()],
            many: true,
            chips: true,
            search: true,
            fault: String::new(),
        },
        Node::Slider {
            id: "depth".to_owned(),
            label: "Depth".to_owned(),
            value: 2.0,
            min: 0.0,
            max: 4.0,
            steps: 4,
            fault: String::new(),
        },
        Node::Modal {
            id: "more".to_owned(),
            trigger: Box::new(button("more", "More", false, true)),
            content: Box::new(text("More words")),
        },
        Node::Tabs {
            id: "tabs".to_owned(),
            tabs: vec![("Only".to_owned(), text("Only body"))],
        },
    ]);
    let harness = showing(root, &[]);
    let unnamed = harness.unnamed_widgets();
    assert!(unnamed.is_empty(), "unnamed widgets: {unnamed:?}");
}

fn tabbed(names: &[&str]) -> Node {
    Node::Tabs {
        id: "steps".to_owned(),
        tabs: names
            .iter()
            .map(|name| ((*name).to_owned(), text(&format!("{name} body"))))
            .collect(),
    }
}

#[test]
fn a_picked_tab_stays_picked_when_a_tab_is_added_before_it() {
    let mut harness = showing(tabbed(&["Summary", "Files", "Log"]), &[]);
    harness.get_by_label("Log").click();
    harness.run();
    assert!(harness.query_by_label("Log body").is_some());
    harness.state_mut().root = tabbed(&["Checks", "Summary", "Files", "Log"]);
    harness.run();
    let shown: Vec<&str> = ["Checks body", "Summary body", "Files body", "Log body"]
        .into_iter()
        .filter(|body| harness.query_by_label(body).is_some())
        .collect();
    assert_eq!(shown, vec!["Log body"]);
}

#[test]
fn a_removed_picked_tab_falls_back_to_the_first_tab() {
    let mut harness = showing(tabbed(&["Summary", "Files", "Log"]), &[]);
    harness.get_by_label("Files").click();
    harness.run();
    assert!(harness.query_by_label("Files body").is_some());
    harness.state_mut().root = tabbed(&["Summary", "Log"]);
    harness.run();
    let shown: Vec<&str> = ["Summary body", "Files body", "Log body"]
        .into_iter()
        .filter(|body| harness.query_by_label(body).is_some())
        .collect();
    assert_eq!(shown, vec!["Summary body"]);
}

#[test]
fn a_first_time_tab_set_opens_on_the_first_tab() {
    let harness = showing(tabbed(&["Summary", "Files", "Log"]), &[]);
    let shown: Vec<&str> = ["Summary body", "Files body", "Log body"]
        .into_iter()
        .filter(|body| harness.query_by_label(body).is_some())
        .collect();
    assert_eq!(shown, vec!["Summary body"]);
}

#[test]
fn root_card_unwraps_and_splits_trailing_actions_into_divided_quiet_footer() {
    use egui_kittest::kittest::NodeT;

    fn walk(
        shape: &egui::Shape,
        close_rect: egui::Rect,
        nested_cards: &mut usize,
        dividers: &mut Vec<f32>,
        close_boxes: &mut usize,
    ) {
        match shape {
            egui::Shape::Rect(r) => {
                if r.fill == SPRING_NIGHT.raised && r.stroke.color == SPRING_NIGHT.raised_edge {
                    *nested_cards += 1;
                }
                if r.stroke != egui::Stroke::NONE && r.rect.contains(close_rect.center()) {
                    *close_boxes += 1;
                }
            }
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == SPRING_NIGHT.hair
                    && (points[0].y - points[1].y).abs() < 0.5
                    && (points[1].x - points[0].x).abs() > 40.0 =>
            {
                dividers.push(points[0].y);
            }
            egui::Shape::Vec(all) => {
                for s in all {
                    walk(s, close_rect, nested_cards, dividers, close_boxes);
                }
            }
            _ => {}
        }
    }

    let root = Node::Card(Box::new(column(vec![
        text("Comment body"),
        Node::Row {
            children: vec![button("post", "Post it", true, true)],
            place: Place::End,
        },
    ])));
    let mut harness = showing(root.clone(), &[]);
    let body_rect = harness.get_by_label("Comment body").rect();
    let post_rect = harness.get_by_label("Post it").rect();
    let close_node = harness.get_by_label("Chat about this");
    let close_rect = close_node.rect();
    assert_eq!(
        close_node.accesskit_node().role(),
        Role::Link,
        "Chat about this should render as a quiet link"
    );
    assert!(
        (post_rect.center().y - close_rect.center().y).abs() <= 2.0
            && post_rect.right() < close_rect.left(),
        "Post it ({post_rect:?}) should sit left of Chat about this ({close_rect:?}) on the same footer row"
    );
    let mut nested_cards = 0usize;
    let mut dividers: Vec<f32> = Vec::new();
    let mut close_boxes = 0usize;
    for clipped in &harness.output().shapes {
        walk(
            &clipped.shape,
            close_rect,
            &mut nested_cards,
            &mut dividers,
            &mut close_boxes,
        );
    }
    assert_eq!(
        nested_cards, 0,
        "root Node::Card must unwrap instead of drawing an inner raised card frame"
    );
    assert_eq!(
        close_boxes, 0,
        "Chat about this must render borderless without a box button stroke"
    );
    let divider_y = dividers
        .into_iter()
        .find(|&y| y > body_rect.bottom() && y < close_rect.top())
        .expect("1 px t.hair horizontal divider between body and footer");
    let above = divider_y - body_rect.bottom();
    let below = close_rect.top() - divider_y;
    assert!(
        above >= theme::BAR_GAP - 1.0,
        "gap above divider ({above}) should be at least BAR_GAP ({})",
        theme::BAR_GAP
    );
    assert!(
        below >= theme::SECTION_GAP - 1.0,
        "gap below divider ({below}) should be at least SECTION_GAP ({})",
        theme::SECTION_GAP
    );
    harness.get_by_label("Chat about this").click();
    harness.run();
    assert_eq!(harness.state().gone, vec![SurfaceGo::Close]);
}

#[test]
fn action_only_column_omits_top_divider_and_blank_gap() {
    fn count_dividers(shape: &egui::Shape, dividers: &mut usize) {
        match shape {
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == SPRING_NIGHT.hair
                    && (points[0].y - points[1].y).abs() < 0.5
                    && (points[1].x - points[0].x).abs() > 40.0 =>
            {
                *dividers += 1;
            }
            egui::Shape::Vec(all) => {
                for s in all {
                    count_dividers(s, dividers);
                }
            }
            _ => {}
        }
    }

    let root = column(vec![button("make", "Create it", true, true)]);
    let harness = showing(root, &[]);
    let mut dividers = 0usize;
    for clipped in &harness.output().shapes {
        count_dividers(&clipped.shape, &mut dividers);
    }
    assert_eq!(
        dividers, 0,
        "action-only column with no body or fault must not draw a top divider"
    );
    let create = harness.get_by_label("Create it").rect();
    let close = harness.get_by_label("Chat about this").rect();
    assert!(
        (create.center().y - close.center().y).abs() <= 2.0 && create.right() < close.left(),
        "Create it ({create:?}) should sit left of Chat about this ({close:?}) on the footer row"
    );
    assert!(
        create.top() <= 12.0,
        "action-only footer top ({}) should sit at the top of the panel without blank divider space",
        create.top()
    );
}

#[test]
fn narrow_footer_wraps_actions_and_puts_chat_link_below_without_overlap() {
    let first_label = "Approve and merge pull request";
    let second_label = "Request changes from author";
    let root = column(vec![
        text("Comment body"),
        Node::Row {
            children: vec![
                button("approve", first_label, true, true),
                button("changes", second_label, true, true),
            ],
            place: Place::Start,
        },
    ]);
    let harness = showing_wide(root, &[], 280.0);
    let first = harness.get_by_label(first_label).rect();
    let second = harness.get_by_label(second_label).rect();
    let close = harness.get_by_label("Chat about this").rect();
    assert!(
        !close.intersects(first),
        "Chat about this ({close:?}) must not overlap first action ({first:?})"
    );
    assert!(
        !close.intersects(second),
        "Chat about this ({close:?}) must not overlap second action ({second:?})"
    );
    assert!(
        !first.intersects(second),
        "wrapped action buttons must not overlap: first ({first:?}), second ({second:?})"
    );
    assert!(
        second.top() >= first.bottom() - 1.0 && second.right() <= 280.0,
        "second action ({second:?}) should wrap onto the next row below first ({first:?}) without clipping"
    );
    assert!(
        close.top() >= first.bottom() - 1.0 && close.top() >= second.bottom() - 1.0,
        "Chat about this ({close:?}) should render below wrapped actions ({first:?}, {second:?})"
    );
    assert!(
        close.left() > first.left() && close.right() <= 280.0,
        "Chat about this ({close:?}) should be right-aligned on its own row"
    );
}
