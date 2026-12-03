mod common;

use common::*;
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::expand::{Adf, BlockKind, Comments};
use prw_window::rowactions::{Does, RowAction, RowActions, Show, Weight};
use prw_window::stages::{ArrowMark, BoxMark, StagesAnswer};
use prw_window::tickets::Tickets;

fn window(name: &str) -> (Harness<'static, App>, Handles) {
    let (harness, _, handles) = window_answering(name, vec![Ok(stages_world())]);
    (harness, handles)
}

fn asked(handles: &Handles) -> Vec<String> {
    handles.stages.lock().unwrap().clone()
}

fn press(harness: &mut Harness<'static, App>, words: &str) {
    harness.get_by_label(words).click();
    harness.run_steps(4);
}

fn expand_on(harness: &mut Harness<'static, App>, title: &str) {
    let row = harness
        .get_by_role_and_label(egui::Role::Button, title)
        .rect();
    harness
        .get_all_by_role_and_label(egui::Role::Button, "Expand ticket")
        .find(|button| row.contains_rect(button.rect()))
        .unwrap_or_else(|| panic!("{title} has Expand"))
        .click();
    harness.run_steps(4);
}

fn shown(harness: &Harness<'static, App>) -> Vec<String> {
    let view = harness
        .state()
        .state
        .stages
        .as_ref()
        .expect("a map is open");
    let mut keys: Vec<String> = view.shown.iter().cloned().collect();
    keys.sort();
    keys
}

fn has(harness: &Harness<'static, App>, words: &str) -> bool {
    harness.query_all_by_label(words).next().is_some()
}

fn row_of<'a>(tickets: &'a Tickets, key: &str) -> &'a prw_window::tickets::TicketRow {
    tickets
        .row(key)
        .unwrap_or_else(|| panic!("the world has {key}"))
}

#[test]
fn a_row_with_a_step_kept_has_stages_and_every_row_has_expand() {
    let tickets = stages_world();
    let views = |key: &str| -> Vec<(String, Weight)> {
        RowActions::of(row_of(&tickets, key), "1.0")
            .into_iter()
            .filter(|action| matches!(action.does(), Does::Show(_)))
            .map(|action| (action.label.to_string(), action.weight))
            .collect()
    };
    let expand = (
        "Expand ticket".to_string(),
        Weight::Icon(prw_ui::icons::Icon::Expand),
    );
    let chat = (
        "Chat".to_string(),
        Weight::Chat {
            words: false,
            unread: false,
        },
    );
    assert_eq!(
        views("API-212"),
        [
            ("Stages".to_string(), Weight::Chip),
            chat.clone(),
            expand.clone()
        ]
    );
    assert_eq!(
        views("API-214"),
        [
            ("Stages".to_string(), Weight::Chip),
            chat.clone(),
            expand.clone()
        ]
    );
    assert_eq!(
        views("API-230"),
        [chat, expand],
        "no step is kept for it: nothing to map"
    );
}

#[test]
fn the_row_shows_the_chip_and_the_icon_at_its_right_end() {
    let (harness, _) = window("stages-row.json");
    let story = harness
        .get_by_role_and_label(egui::Role::Button, "Refunds for lost parcels")
        .rect();
    let stages = harness
        .get_by_role_and_label(egui::Role::Button, "Stages")
        .rect();
    let expand = harness
        .get_all_by_role_and_label(egui::Role::Button, "Expand ticket")
        .map(|button| button.rect())
        .find(|rect| story.contains_rect(*rect))
        .expect("the story has Expand");
    assert!(
        story.contains_rect(stages) && story.contains_rect(expand),
        "on the row's first line"
    );
    assert!(
        stages.max.x <= expand.min.x,
        "Stages, then Expand at the very end"
    );
    assert!(expand.max.x <= story.max.x);
    assert_eq!(
        harness
            .query_all_by_role_and_label(egui::Role::Button, "Expand ticket")
            .count(),
        2,
        "the story's row and API-230's, not the subtasks' that are not shown"
    );
}

#[test]
fn stages_opens_the_storys_map_with_its_subtasks_and_a_legend_of_one() {
    let (mut harness, handles) = window("stages-story-open.json");
    press(&mut harness, "Stages");
    assert_eq!(
        asked(&handles),
        ["ticket:API-212"],
        "read once, when opened"
    );
    assert!(has(&harness, "Close Stages"));
    assert!(has(&harness, "API-212 \u{b7} Refunds for lost parcels"));
    assert!(has(&harness, "Subtasks"));
    for key in ["API-213", "API-214", "API-215", "API-216", "API-217"] {
        assert!(has(&harness, key), "{key} has its row");
    }
    assert!(has(
        &harness,
        "a key under a box: that subtask is there now"
    ));
    assert!(!has(&harness, "done"), "a story's legend has no done");
    assert!(!has(&harness, "faint: not on its way"), "and no faint");
}

#[test]
fn a_storys_boxes_are_all_readable_and_the_ones_holding_a_subtask_are_lit() {
    let story = StagesAnswer::parse(STAGES_STORY).unwrap();
    assert!(story
        .picture
        .boxes
        .iter()
        .all(|one| one.mark != BoxMark::Off && one.mark != BoxMark::Done));
    assert!(story
        .picture
        .arrows
        .iter()
        .all(|one| one.mark == ArrowMark::Plain));
    let holds: Vec<(&str, &[String])> = story
        .picture
        .boxes
        .iter()
        .filter(|one| one.mark == BoxMark::Holds)
        .map(|one| (one.title.as_str(), one.keys.as_slice()))
        .collect();
    assert_eq!(holds.len(), 3, "Planning, Building and Done hold a subtask");
    assert!(holds
        .iter()
        .any(|(title, keys)| *title == "Building" && keys == &["API-214", "API-215"]));
}

#[test]
fn a_prs_map_keeps_its_marks_and_its_legend() {
    let pr = StagesAnswer::parse(STAGES_PR).unwrap();
    let marks = |mark: BoxMark| {
        pr.picture
            .boxes
            .iter()
            .filter(|one| one.mark == mark)
            .count()
    };
    assert_eq!(marks(BoxMark::Now), 1);
    assert!(marks(BoxMark::Done) >= 3 && marks(BoxMark::Go) == 2 && marks(BoxMark::Off) > 0);
    let words: Vec<&str> = pr.legend.iter().map(|item| item.text.as_str()).collect();
    assert_eq!(
        words,
        [
            "done",
            "now, waits",
            "now, running",
            "to go",
            "faint: not on its way"
        ]
    );
}

#[test]
fn a_press_on_a_subtask_opens_its_map_and_back_comes_back_to_the_story() {
    let (mut harness, handles) = window("stages-subtask.json");
    press(&mut harness, "Stages");
    assert!(
        !has(&harness, "Back to API-212"),
        "the first map has nothing to go back to"
    );
    press(&mut harness, "API-214");
    assert_eq!(asked(&handles), ["ticket:API-212", "ticket:API-214"]);
    assert!(has(&harness, "Back to API-212"));
    assert!(has(&harness, "Done \u{b7} 4"));
    assert!(has(&harness, "To go \u{b7} 2"));
    press(&mut harness, "Back to API-212");
    assert_eq!(
        asked(&handles),
        ["ticket:API-212", "ticket:API-214", "ticket:API-212"]
    );
    assert!(has(&harness, "Subtasks"));
    assert!(!has(&harness, "Back to API-212"));
}

#[test]
fn a_tickets_map_lists_done_now_and_to_go_and_shows_a_rows_detail_when_pressed() {
    let (mut harness, _) = window("stages-ticket-rows.json");
    press(&mut harness, "Stages");
    press(&mut harness, "API-214");
    for words in [
        "Reading",
        "Planning",
        "Building",
        "Testing",
        "PR open",
        "Finishing",
    ] {
        assert!(has(&harness, words), "{words}");
    }
    assert!(
        shown(&harness).is_empty(),
        "a row's detail waits for a press"
    );
    press(&mut harness, "Reading");
    assert_eq!(shown(&harness), ["0-Reading"]);
    press(&mut harness, "Reading");
    assert!(shown(&harness).is_empty(), "a second press hides it");
}

#[test]
fn a_press_on_a_box_of_the_picture_shows_its_row() {
    let (mut harness, _) = window("stages-box.json");
    press(&mut harness, "Stages");
    press(&mut harness, "API-214");
    assert_eq!(shown(&harness), Vec::<String>::new());
    press(&mut harness, "Stage Planning");
    assert_eq!(
        shown(&harness),
        ["1-Planning"],
        "the row of the box, opened"
    );
}

#[test]
fn the_pr_open_row_lists_the_tickets_prs_and_a_link_opens_that_prs_map() {
    let (mut harness, handles) = window("stages-pr-link.json");
    press(&mut harness, "Stages");
    press(&mut harness, "API-214");
    assert!(
        !has(&harness, "api #195"),
        "the row's detail waits for a press"
    );
    press(&mut harness, "PR open");
    assert!(has(&harness, "api #195"), "the PR, as a link");
    assert!(
        has(&harness, "\u{b7} Waits for GitHub"),
        "and where it stands"
    );
    press(&mut harness, "api #195");
    assert_eq!(asked(&handles).last().map(String::as_str), Some("api#195"));
    assert!(
        has(&harness, "Back to API-214"),
        "the PR's map came from the ticket's"
    );
    assert!(
        has(&harness, "Done \u{b7} 2"),
        "In review, then Staged and Pushing as one"
    );
    assert!(has(&harness, "Staged, Pushing"));
    press(&mut harness, "Back to API-214");
    assert!(has(&harness, "Done \u{b7} 4"));
}

#[test]
fn the_zoom_buttons_step_the_picture_and_fit_puts_it_back() {
    let (mut harness, _) = window("stages-zoom.json");
    press(&mut harness, "Stages");
    assert!(has(&harness, "100 %"));
    press(&mut harness, "Zoom out");
    assert!(has(&harness, "100 %"), "no smaller than the fitted size");
    press(&mut harness, "Zoom in");
    assert!(has(&harness, "125 %"));
    press(&mut harness, "Zoom in");
    assert!(has(&harness, "156 %"));
    harness.get_by_label("Fit").click();
    harness.run_steps(3);
    assert!(has(&harness, "100 %"));
    for _ in 0..10 {
        press(&mut harness, "Zoom in");
    }
    assert!(has(&harness, "400 %"), "up to 400 %, no more");
}

#[test]
fn close_and_escape_shut_the_map_and_a_dim_press_too() {
    let (mut harness, _) = window("stages-close.json");
    press(&mut harness, "Stages");
    assert!(has(&harness, "Close Stages"));
    press(&mut harness, "Close Stages");
    assert!(!has(&harness, "Close Stages"));
    press(&mut harness, "Stages");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!has(&harness, "Close Stages"), "Escape");
}

#[test]
fn a_map_prw_could_not_read_says_why() {
    let (mut harness, handles) = window("stages-failed.json");
    press(&mut harness, "Stages");
    press(&mut harness, "API-213");
    assert_eq!(
        asked(&handles).last().map(String::as_str),
        Some("ticket:API-213")
    );
    assert!(
        has(&harness, "Nothing is kept for this PR."),
        "{:?}",
        asked(&handles)
    );
}

#[test]
fn expand_opens_the_whole_ticket_with_its_facts_decisions_description_and_comments() {
    let (mut harness, handles) = window("expand-open.json");
    expand_on(&mut harness, "Refunds for lost parcels");
    assert_eq!(
        *handles.comments.lock().unwrap(),
        ["API-212"],
        "its comments are read once, when it opens"
    );
    assert!(has(&harness, "Close the ticket"));
    for words in [
        "Status",
        "In Progress",
        "Assignee",
        "Sam Ortiz",
        "Type",
        "Story",
        "Sprint",
        "Sprint 24",
        "Points",
        "8",
    ] {
        assert!(has(&harness, words), "{words}");
    }
    assert!(has(&harness, "Decisions \u{b7} 2"));
    assert!(has(&harness, "The ledger entry carries the request id."));
    assert!(has(&harness, "Description"));
    assert!(has(&harness, "A refund never exceeds the amount captured"));
    assert!(
        has(&harness, "Comments \u{b7} 2"),
        "the story's own two, not the subtask's one"
    );
    assert!(has(&harness, "Ana Lopes") && has(&harness, "Sam Ortiz"));
    assert!(has(&harness, "Thanks, merging."), "a plain-text body");
    assert!(!has(&harness, "A comment on a subtask."));
}

#[test]
fn expand_shows_the_status_and_priority_the_row_leaves_out() {
    let mut world = stages_world();
    let story = world.row_mut("API-212").expect("the world has API-212");
    story.quiet.status = true;
    story.quiet.priority = true;
    let (mut harness, _, _) = window_answering("expand-quiet.json", vec![Ok(world)]);
    harness.run_steps(3);
    assert!(!has(&harness, "\u{2191} High"), "the row leaves it out");
    expand_on(&mut harness, "Refunds for lost parcels");
    for words in ["Status", "In Progress", "Priority", "\u{2191} High"] {
        assert!(has(&harness, words), "{words}");
    }
}

#[test]
fn expand_of_a_subtask_names_its_story_and_a_ticket_with_no_body_has_no_description() {
    let (mut harness, handles) = window("expand-sub.json");
    harness
        .get_by_role_and_label(egui::Role::Button, "Refunds for lost parcels")
        .click();
    harness.run_steps(3);
    expand_on(&mut harness, "Find the lost parcels");
    assert_eq!(*handles.comments.lock().unwrap(), ["API-213"]);
    assert!(has(&harness, "Parent"), "a subtask names its story");
    assert!(has(&harness, "Refunds for lost parcels"));
    assert!(!has(&harness, "Description"), "no body, no heading");
    assert!(!has(&harness, "Decisions \u{b7} 2"));
    assert!(has(&harness, "Comments \u{b7} 1"), "its own one");
    assert!(has(&harness, "A comment on a subtask."));
}

#[test]
fn close_shuts_expand_and_a_ticket_that_leaves_the_list_closes_it() {
    let (mut harness, _) = window("expand-close.json");
    expand_on(&mut harness, "Refunds for lost parcels");
    press(&mut harness, "Close the ticket");
    assert!(!has(&harness, "Close the ticket"));
    expand_on(&mut harness, "Refunds for lost parcels");
    harness.state_mut().state.tickets.answer = Some(Tickets::default());
    harness.run_steps(3);
    assert!(
        !has(&harness, "Close the ticket"),
        "the ticket left the tab's read"
    );
}

#[test]
fn jiras_blocks_read_into_paragraphs_lists_code_and_links() {
    let doc: serde_json::Value = serde_json::from_str(
        r#"{"type":"doc","version":1,"content":[
            {"type":"heading","attrs":{"level":2},"content":[{"type":"text","text":"Plan"}]},
            {"type":"paragraph","content":[{"type":"text","text":"see "},{"type":"text","text":"the PR","marks":[{"type":"link","attrs":{"href":"https://example.com/pull/7"}}]},{"type":"text","text":" and "},{"type":"text","text":"x","marks":[{"type":"link","attrs":{"href":"javascript:alert(1)"}}]}]},
            {"type":"orderedList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"first"}]},{"type":"bulletList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"inner"}]}]}]}]}]},
            {"type":"codeBlock","content":[{"type":"text","text":"refund(order)"}]},
            {"type":"rule"}
        ]}"#,
    )
    .unwrap();
    let blocks = Adf::blocks(&doc);
    let kinds: Vec<BlockKind> = blocks.iter().map(|block| block.kind).collect();
    assert_eq!(
        kinds,
        [
            BlockKind::Heading,
            BlockKind::Paragraph,
            BlockKind::Item(0),
            BlockKind::Item(1),
            BlockKind::Code,
            BlockKind::Rule
        ]
    );
    assert_eq!(blocks[2].marker, "1.");
    assert_eq!(blocks[3].marker, "\u{2022}");
    let links: Vec<Option<&str>> = blocks[1]
        .runs
        .iter()
        .map(|run| run.link.as_deref())
        .collect();
    assert_eq!(
        links,
        [None, Some("https://example.com/pull/7"), None, None],
        "only a safe address opens"
    );
    assert_eq!(
        Adf::blocks(&serde_json::json!("two\nlines"))[0].runs[0].text,
        "two\nlines"
    );
}

#[test]
fn comments_are_threads_one_level_deep_and_none_is_lost() {
    let all = Comments::parse(include_str!("worlds/ticket-comments.json")).unwrap();
    let threads = all.threads_of("API-212");
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].0.who, "Ana Lopes");
    assert_eq!(
        threads[0]
            .1
            .iter()
            .map(|reply| reply.who.as_str())
            .collect::<Vec<_>>(),
        ["Sam Ortiz"]
    );
    let orphan = Comments::parse(
        r#"{"ok":true,"rows":[{"key":"A-1","id":"9","parent":"8","who":"Z","full":"","body":"orphan"}]}"#,
    )
    .unwrap();
    assert_eq!(
        orphan.threads_of("A-1").len(),
        1,
        "a reply whose first comment is gone shows as a first"
    );
}

#[test]
fn the_buttons_open_the_views_of_their_row() {
    let tickets = stages_world();
    let actions = RowActions::of(row_of(&tickets, "API-212"), "1.0");
    let does: Vec<Does> = actions.iter().map(RowAction::does).collect();
    assert!(does.contains(&Does::Show(Show::Stages("API-212".into()))));
    assert!(does.contains(&Does::Show(Show::Expand("API-212".into()))));
}

#[test]
fn a_storys_picture_fits_its_pane_with_every_box_in_it_and_big_enough_to_read() {
    let (mut harness, _) = window("stages-fit.json");
    press(&mut harness, "Stages");
    let story = StagesAnswer::parse(STAGES_STORY).unwrap();
    let close = harness.get_by_label("Close Stages").rect();
    let list = harness.get_by_label("Subtasks").rect();
    let mut seen = 0;
    for one in &story.picture.boxes {
        let rect = harness.get_by_label(&format!("Stage {}", one.title)).rect();
        assert!(
            rect.min.x > list.max.x && rect.max.x <= close.max.x,
            "{} is in the picture's pane: {rect:?}",
            one.title
        );
        assert!(
            rect.width() >= 60.0 && rect.height() >= 28.0,
            "{} is large enough to read: {rect:?}",
            one.title
        );
        seen += 1;
    }
    assert_eq!(seen, 15, "every state has its box");
    let zoomed =
        |harness: &mut Harness<'static, App>| harness.get_by_label("Stage Building").rect().width();
    let fitted = zoomed(&mut harness);
    press(&mut harness, "Zoom in");
    assert!(
        zoomed(&mut harness) > fitted * 1.2,
        "zoomed in, a box is larger"
    );
    press(&mut harness, "Fit");
    assert!(
        (zoomed(&mut harness) - fitted).abs() < 1.0,
        "Fit puts it back"
    );
}

#[test]
fn the_pointer_resting_on_a_box_says_when_by_whom_and_why_and_a_storys_box_says_nothing() {
    let (mut harness, _) = window("stages-hover.json");
    press(&mut harness, "Stages");
    harness.get_by_label("Stage Building").hover();
    harness.run_steps(30);
    assert!(harness
        .query_all_by_label("Stage Building")
        .next()
        .is_some());
    assert!(
        !has(&harness, "now \u{b7} since"),
        "a story's boxes have no words on hover"
    );
    press(&mut harness, "API-214");
    harness.get_by_label("Stage Reading").hover();
    harness.run_steps(30);
    assert!(has(&harness, "07:00 \u{b7} session"), "when and by whom");
}

fn crossing_of(
    a1: [f32; 2],
    a2: [f32; 2],
    b1: [f32; 2],
    b2: [f32; 2],
) -> Option<(egui::Pos2, bool)> {
    let (ax, ay) = (a2[0] - a1[0], a2[1] - a1[1]);
    let (bx, by) = (b2[0] - b1[0], b2[1] - b1[1]);
    let denom = ax * by - ay * bx;
    if denom.abs() < 1e-3 {
        return None;
    }
    let (dx, dy) = (b1[0] - a1[0], b1[1] - a1[1]);
    let t = (dx * by - dy * bx) / denom;
    let u = (dx * ay - dy * ax) / denom;
    let eps = 0.01;
    let interior = (t > eps && t < 1.0 - eps && u > -eps && u < 1.0 + eps)
        || (u > eps && u < 1.0 - eps && t > -eps && t < 1.0 + eps);
    if !interior {
        return None;
    }
    let square = (ax * bx + ay * by).abs() < 1e-2;
    Some((egui::pos2(a1[0] + t * ax, a1[1] + t * ay), square))
}

#[test]
fn stages_labels_do_not_overlap_each_other_or_boxes() {
    use num_traits::ToPrimitive;
    let ctx = egui::Context::default();
    prw_window::window::Window::setup(&ctx);
    let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
    out.textures_delta.clear();
    for (name, raw, max_crossings) in [
        ("pr", STAGES_PR, 5usize),
        ("story", STAGES_STORY, 0usize),
        ("ticket", STAGES_TICKET, 0usize),
    ] {
        let picture = StagesAnswer::parse(raw).unwrap().picture;
        let scale = (960.0 / picture.view[2].max(1.0)).min(700.0 / picture.view[3].max(1.0));
        let size = (prw_ui::theme::MAP_SMALL * scale).max(prw_ui::theme::MAP_MIN_TEXT);
        let font = prw_ui::theme::regular(size);
        let labels: Vec<(String, egui::Rect)> = ctx.fonts_mut(|fonts| {
            picture
                .arrows
                .iter()
                .filter_map(|arrow| {
                    arrow.label.as_ref().map(|label| {
                        let mut bounds = egui::Rect::NOTHING;
                        for (n, line) in label.lines.iter().enumerate() {
                            let galley = fonts.layout_no_wrap(
                                line.clone(),
                                font.clone(),
                                egui::Color32::WHITE,
                            );
                            let w = galley.size().x / scale;
                            let h = galley.size().y / scale;
                            if label.rotated {
                                bounds = bounds.union(egui::Rect::from_min_max(
                                    egui::pos2(label.x - h * 0.18, label.y - w / 2.0),
                                    egui::pos2(label.x + h * 0.82, label.y + w / 2.0),
                                ));
                            } else {
                                let y = label.y + 13.0 * n.to_f32().unwrap_or_default();
                                let left = match label.anchor.as_str() {
                                    "middle" => label.x - w / 2.0,
                                    "end" => label.x - w,
                                    _ => label.x,
                                };
                                let top = y - h * 0.82;
                                bounds = bounds.union(egui::Rect::from_min_max(
                                    egui::pos2(left, top),
                                    egui::pos2(left + w, top + h),
                                ));
                            }
                        }
                        (label.lines.join(" "), bounds)
                    })
                })
                .collect()
        });
        for (i, (text_a, rect_a)) in labels.iter().enumerate() {
            for (text_b, rect_b) in &labels[i + 1..] {
                assert!(
                    !rect_a.intersects(*rect_b),
                    "{name}: label '{text_a}' ({rect_a:?}) overlaps '{text_b}' ({rect_b:?})"
                );
            }
            for one in &picture.boxes {
                let box_rect =
                    egui::Rect::from_min_size(egui::pos2(one.x, one.y), egui::vec2(one.w, one.h));
                assert!(
                    !rect_a.intersects(box_rect),
                    "{name}: label '{text_a}' ({rect_a:?}) overlaps box '{}' ({box_rect:?})",
                    one.title
                );
            }
        }
        let mut crossings = Vec::new();
        for (i, arrow_a) in picture.arrows.iter().enumerate() {
            for arrow_b in &picture.arrows[i + 1..] {
                for sa in arrow_a.points.windows(2) {
                    for sb in arrow_b.points.windows(2) {
                        if let Some((at, square)) = crossing_of(sa[0], sa[1], sb[0], sb[1]) {
                            crossings.push((at, square));
                        }
                    }
                }
            }
        }
        assert!(
            crossings.len() <= max_crossings,
            "{name}: expected at most {max_crossings} crossings, found {}: {crossings:?}",
            crossings.len()
        );
        for (at, square) in &crossings {
            assert!(*square, "{name}: non-square crossing at {at:?}");
            for (text, rect) in &labels {
                assert!(
                    !rect.expand(6.0).contains(*at),
                    "{name}: crossing at {at:?} sits under label '{text}' ({rect:?})"
                );
            }
        }
    }
}
