use crate::common;

use common::*;
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::expand::Comments;
use prw_window::stages::{ArrowMark, BoxMark, StagesAnswer};
use prw_window::tickets::Tickets;

fn window(name: &str) -> (Harness<'static, App>, Handles) {
    let (mut harness, _, handles) = window_answering(name, vec![Ok(stages_world())]);
    harness
        .state_mut()
        .focus_pane(prw_window::pane::Pane::Detail);
    harness
        .state_mut()
        .focus_pane(prw_window::pane::Pane::Tickets);
    harness.run_steps(4);
    (harness, handles)
}

fn asked(handles: &Handles) -> Vec<String> {
    handles.stages.lock().unwrap().clone()
}

fn press(harness: &mut Harness<'static, App>, words: &str) {
    harness.get_by_label(words).click();
    harness.run_steps(4);
}

fn stages_of_the_story(harness: &mut Harness<'static, App>) {
    harness.state_mut().state.tickets.picked = Some("API-212".into());
    harness.run_steps(3);
    press(harness, "Stages");
}

fn expand_on(harness: &mut Harness<'static, App>, title: &str) {
    harness
        .get_by_role_and_label(egui::Role::Button, title)
        .click();
    harness.run_steps(4);
    press(harness, "Expand ticket");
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

#[test]
fn stages_opens_the_storys_map_with_its_subtasks_and_a_legend_of_one() {
    let (mut harness, handles) = window("stages-story-open.json");
    stages_of_the_story(&mut harness);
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
    let story = serde_json::from_str::<StagesAnswer>(STAGES_STORY).unwrap();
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
    let pr = serde_json::from_str::<StagesAnswer>(STAGES_PR).unwrap();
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
    stages_of_the_story(&mut harness);
    assert!(
        !has(&harness, "\u{2039} Back to API-212"),
        "the first map has nothing to go back to"
    );
    press(&mut harness, "API-214");
    assert_eq!(asked(&handles), ["ticket:API-212", "ticket:API-214"]);
    assert!(has(&harness, "\u{2039} Back to API-212"));
    assert!(has(&harness, "Done \u{b7} 4"));
    assert!(has(&harness, "To go \u{b7} 2"));
    press(&mut harness, "\u{2039} Back to API-212");
    assert_eq!(
        asked(&handles),
        ["ticket:API-212", "ticket:API-214", "ticket:API-212"]
    );
    assert!(has(&harness, "Subtasks"));
    assert!(!has(&harness, "\u{2039} Back to API-212"));
}

#[test]
fn a_tickets_map_lists_done_now_and_to_go_and_shows_a_rows_detail_when_pressed() {
    let (mut harness, _) = window("stages-ticket-rows.json");
    stages_of_the_story(&mut harness);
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
    stages_of_the_story(&mut harness);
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
    stages_of_the_story(&mut harness);
    press(&mut harness, "API-214");
    assert!(
        !has(&harness, "api #195"),
        "the row's detail waits for a press"
    );
    press(&mut harness, "PR open");
    assert!(has(&harness, "api #195"), "the PR, as a link");
    assert!(
        has(&harness, "\u{b7} Waits for approval"),
        "and where it stands"
    );
    press(&mut harness, "api #195");
    assert_eq!(asked(&handles).last().map(String::as_str), Some("api#195"));
    assert!(
        has(&harness, "\u{2039} Back to API-214"),
        "the PR's map came from the ticket's"
    );
    assert!(
        has(&harness, "Done \u{b7} 2"),
        "In review, then Staged and Pushing as one"
    );
    assert!(has(&harness, "Staged, Pushing"));
    press(&mut harness, "\u{2039} Back to API-214");
    assert!(has(&harness, "Done \u{b7} 4"));
}

#[test]
fn the_zoom_buttons_step_the_picture_and_fit_puts_it_back() {
    let (mut harness, _) = window("stages-zoom.json");
    stages_of_the_story(&mut harness);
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
    stages_of_the_story(&mut harness);
    assert!(has(&harness, "Close Stages"));
    press(&mut harness, "Close Stages");
    assert!(!has(&harness, "Close Stages"));
    stages_of_the_story(&mut harness);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!has(&harness, "Close Stages"), "Escape");
}

#[test]
fn a_map_prw_could_not_read_says_why() {
    let (mut harness, handles) = window("stages-failed.json");
    stages_of_the_story(&mut harness);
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
        ["API-212", "API-212"],
        "read once for the Detail at the pick, once for Expand when it opens"
    );
    assert!(has(&harness, "Close the ticket"));
    for words in [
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
    let story = ticket_row(&mut world, "API-212").expect("the world has API-212");
    story.quiet.status = true;
    story.quiet.priority = true;
    let (mut harness, _, _) = window_answering("expand-quiet.json", vec![Ok(world)]);
    harness
        .state_mut()
        .focus_pane(prw_window::pane::Pane::Detail);
    harness
        .state_mut()
        .focus_pane(prw_window::pane::Pane::Tickets);
    harness.run_steps(4);
    assert!(!has(&harness, "\u{2191} High"), "the row leaves it out");
    expand_on(&mut harness, "Refunds for lost parcels");
    assert!(has(&harness, "In Progress"));
    let mut facts = harness.query_all_by_label_contains("\u{b7} \u{2191}\u{a0}High");
    assert!(facts.next().is_some(), "the priority follows the status");
}

#[test]
fn expand_of_a_subtask_names_its_story_and_a_ticket_with_no_body_has_no_description() {
    let (mut harness, handles) = window("expand-sub.json");
    harness
        .get_by_role_and_label(egui::Role::Button, "Refunds for lost parcels")
        .click();
    harness.run_steps(3);
    expand_on(&mut harness, "Find the lost parcels");
    assert_eq!(
        *handles.comments.lock().unwrap(),
        ["API-212", "API-213", "API-213"]
    );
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
fn comments_are_threads_one_level_deep_and_none_is_lost() {
    let all =
        serde_json::from_str::<Comments>(include_str!("worlds/ticket-comments.json")).unwrap();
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
    let orphan = serde_json::from_str::<Comments>(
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
fn a_storys_picture_fits_its_pane_with_every_box_in_it_and_big_enough_to_read() {
    let (mut harness, _) = window("stages-fit.json");
    stages_of_the_story(&mut harness);
    let story = serde_json::from_str::<StagesAnswer>(STAGES_STORY).unwrap();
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
    assert_eq!(seen, 16, "every state has its box");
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
    stages_of_the_story(&mut harness);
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
        ("pr", STAGES_PR, 7usize),
        ("story", STAGES_STORY, 0usize),
        ("ticket", STAGES_TICKET, 0usize),
        ("review", include_str!("worlds/stages-review.json"), 0usize),
    ] {
        let picture = serde_json::from_str::<StagesAnswer>(raw).unwrap().picture;
        let scale = (960.0 / picture.view[2].max(1.0)).min(700.0 / picture.view[3].max(1.0));
        let size = prw_ui::theme::MAP_SMALL * scale;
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

#[test]
fn the_pr_picker_picks_another_pr() {
    let (mut harness, handles) = window("stages-pr-picker.json");
    stages_of_the_story(&mut harness);
    press(&mut harness, "API-214");
    press(&mut harness, "PR open");
    press(&mut harness, "api #195");
    harness
        .get_by_role_and_label(egui::Role::ComboBox, "Pick a PR")
        .click();
    harness.run_steps(4);
    press(&mut harness, "PR #196");
    assert_eq!(asked(&handles).last().map(String::as_str), Some("api#196"));
}

#[test]
fn waiting_for_gate_renders_in_all_three_stages_maps() {
    let review = include_str!("worlds/stages-review.json");
    for (name, raw) in [
        ("story", STAGES_STORY),
        ("ticket", STAGES_TICKET),
        ("pr", STAGES_PR),
        ("review", review),
    ] {
        let answer = serde_json::from_str::<StagesAnswer>(raw).unwrap();
        let found = answer
            .picture
            .boxes
            .iter()
            .find(|one| one.title == "Waiting for gate");
        assert!(found.is_some(), "{name}: missing Waiting for gate box");
    }

    let (mut harness, _) = window("stages-waiting-for-gate.json");
    stages_of_the_story(&mut harness);
    let gate_ticket = harness.get_by_label("Stage Waiting for gate").rect();
    assert!(
        gate_ticket.width() >= 60.0 && gate_ticket.height() >= 28.0,
        "ticket Waiting for gate renders cleanly: {gate_ticket:?}"
    );
    press(&mut harness, "API-214");
    press(&mut harness, "PR open");
    press(&mut harness, "api #195");
    let gate_pr = harness.get_by_label("Stage Waiting for gate").rect();
    assert!(
        gate_pr.width() >= 60.0 && gate_pr.height() >= 28.0,
        "pr Waiting for gate renders cleanly: {gate_pr:?}"
    );
}

#[test]
fn stages_diagram_paints_panel_backdrop_plate_behind_subtask_keys() {
    use prw_ui::theme;
    use prw_window::stages::Zoom;
    use prw_window::stagesdiagram::Diagram;

    let picture = serde_json::from_str::<StagesAnswer>(STAGES_STORY)
        .unwrap()
        .picture;
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(1100.0, 700.0))
        .build_ui(move |ui| {
            let mut zoom = Zoom::default();
            let _ = Diagram {
                picture: &picture,
                zoom: &mut zoom,
            }
            .ui(ui);
        });
    harness.run_steps(4);

    let shapes = &harness.output().shapes;
    let last_arrow = shapes
        .iter()
        .enumerate()
        .filter_map(|(i, clipped)| match &clipped.shape {
            egui::Shape::Path(path) if path.points.len() >= 2 => Some(i),
            _ => None,
        })
        .max()
        .expect("diagram paints arrows");

    let want_corner = egui::CornerRadius::same(theme::CONTROL_CORNER);
    for key in ["API-213", "API-214", "API-215", "API-217"] {
        let (text_idx, text_rect) = shapes
            .iter()
            .enumerate()
            .find_map(|(i, clipped)| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == key => {
                    Some((i, egui::Rect::from_min_size(text.pos, text.galley.size())))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("key {key} painted"));

        let plate_idx = shapes[..text_idx]
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, clipped)| match &clipped.shape {
                egui::Shape::Rect(rect)
                    if rect.fill == theme::SPRING_NIGHT.panel
                        && rect.corner_radius == want_corner
                        && rect.rect.contains_rect(text_rect)
                        && (rect.rect.left() - (text_rect.left() - theme::ROW_GAP)).abs()
                            <= 0.5
                        && (rect.rect.right() - (text_rect.right() + theme::ROW_GAP)).abs()
                            <= 0.5 =>
                {
                    Some(i)
                }
                _ => None,
            });
        let plate_idx = plate_idx.unwrap_or_else(|| {
            panic!("key {key} ({text_rect:?}) missing t.panel backdrop plate before text")
        });
        assert!(
            plate_idx > last_arrow,
            "key {key} backdrop plate ({plate_idx}) must paint after arrows ({last_arrow})"
        );
    }
}

#[test]
fn stages_dialog_pads_summary_strip_and_draws_vertical_column_divider() {
    use prw_ui::theme;

    let (mut harness, _) = window("stages-dialog-layout.json");
    stages_of_the_story(&mut harness);
    press(&mut harness, "API-214");

    let ticket: StagesAnswer = serde_json::from_str(STAGES_TICKET).unwrap();
    let summary_text: String = ticket.line.iter().map(|piece| piece.t.as_str()).collect();
    let shapes = &harness.output().shapes;
    let summary_rect = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == summary_text => {
                Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("summary strip text `{summary_text}` painted"));

    let mut hlines: Vec<f32> = Vec::new();
    let mut vlines: Vec<(f32, f32, f32)> = Vec::new();
    for clipped in shapes {
        if let egui::Shape::LineSegment { points, stroke } = &clipped.shape {
            if stroke.color == theme::SPRING_NIGHT.hair {
                let dx = (points[0].x - points[1].x).abs();
                let dy = (points[0].y - points[1].y).abs();
                if dy <= 0.5 && dx > 400.0 {
                    hlines.push(points[0].y);
                }
                if dx <= 0.5 && dy > 200.0 && (stroke.width - theme::KIT_STROKE).abs() <= 0.1 {
                    vlines.push((
                        points[0].x,
                        points[0].y.min(points[1].y),
                        points[0].y.max(points[1].y),
                    ));
                }
            }
        }
    }

    let above = hlines
        .iter()
        .copied()
        .filter(|y| *y < summary_rect.top())
        .fold(f32::NEG_INFINITY, f32::max);
    let below = hlines
        .iter()
        .copied()
        .filter(|y| *y > summary_rect.bottom())
        .fold(f32::INFINITY, f32::min);
    assert!(
        above.is_finite() && below.is_finite(),
        "summary strip must sit between two hair rules (above={above}, below={below})"
    );
    let min_gap = 6.0 + theme::ROW_GAP - 0.5;
    assert!(
        summary_rect.top() - above >= min_gap,
        "summary top gap {} must include ROW_GAP padding (>= {min_gap})",
        summary_rect.top() - above
    );
    assert!(
        below - summary_rect.bottom() >= min_gap,
        "summary bottom gap {} must include ROW_GAP padding (>= {min_gap})",
        below - summary_rect.bottom()
    );

    let list_row = harness
        .get_by_role_and_label(egui::Role::Button, "Reading")
        .rect();
    let diagram_box = harness.get_by_label("Stage Reading").rect();
    let has_divider = vlines
        .iter()
        .any(|(x, _, _)| (*x - list_row.right()).abs() <= 2.0 && *x < diagram_box.left());
    assert!(
        has_divider,
        "expected 1 px t.hair vertical divider at list right edge ({}) before diagram ({}); found {vlines:?}",
        list_row.right(),
        diagram_box.left()
    );
}

#[test]
fn stages_list_paints_caret_on_expandable_rows_and_chevron_on_subtask_rows() {
    use prw_ui::theme;
    use prw_window::stageslist::List as StagesList;
    use std::collections::HashSet;

    let ticket: StagesAnswer = serde_json::from_str(STAGES_TICKET).unwrap();
    let done_label = ticket.done[0].label.clone();
    let done_key = ticket.done[0].key.clone();
    let now_label = ticket.now.as_ref().expect("now row").label.clone();
    let to_go_label = ticket.to_go[0].label.clone();

    let caret_in = |harness: &Harness<'static, ()>, row: egui::Rect| -> Option<Vec<egui::Pos2>> {
        harness
            .output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Path(path)
                    if path.points.len() == 3
                        && path.points.iter().all(|p| row.contains(*p))
                        && (path.stroke.width - 1.4).abs() < 0.1 =>
                {
                    Some(path.points.clone())
                }
                _ => None,
            })
    };

    let ticket_closed = ticket.clone();
    let mut closed_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(theme::STAGES_LIST, 480.0))
        .build_ui(move |ui| {
            let shown = HashSet::new();
            let _ = StagesList {
                answer: &ticket_closed,
                shown: &shown,
            }
            .ui(ui);
        });
    closed_h.run_steps(3);

    let done_rect = closed_h
        .get_by_role_and_label(egui::Role::Button, &done_label)
        .rect();
    let now_rect = closed_h
        .get_by_role_and_label(egui::Role::Button, &now_label)
        .rect();
    let to_go_rect = closed_h
        .get_by_role_and_label(egui::Role::Label, &to_go_label)
        .rect();

    let done_closed_pts = caret_in(&closed_h, done_rect).expect("Done row paints fold caret");
    assert!(
        done_closed_pts[1].x > done_closed_pts[0].x,
        "closed Done caret points right: {done_closed_pts:?}"
    );
    assert!(
        caret_in(&closed_h, now_rect).is_some(),
        "Now row paints fold caret"
    );
    assert!(
        caret_in(&closed_h, to_go_rect).is_none(),
        "To go row paints no fold caret"
    );

    let mut open_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(theme::STAGES_LIST, 480.0))
        .build_ui(move |ui| {
            let shown = HashSet::from([done_key.clone()]);
            let _ = StagesList {
                answer: &ticket,
                shown: &shown,
            }
            .ui(ui);
        });
    open_h.run_steps(3);
    let done_open_rect = open_h
        .get_by_role_and_label(egui::Role::Button, &done_label)
        .rect();
    let done_open_pts = caret_in(&open_h, done_open_rect).expect("open Done row paints fold caret");
    assert!(
        done_open_pts[1].y > done_open_pts[0].y,
        "open Done caret points down: {done_open_pts:?}"
    );

    let story: StagesAnswer = serde_json::from_str(STAGES_STORY).unwrap();
    let sub_key = story.subtasks[0].key.clone();
    let mut story_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(theme::STAGES_LIST, 480.0))
        .build_ui(move |ui| {
            let shown = HashSet::new();
            let _ = StagesList {
                answer: &story,
                shown: &shown,
            }
            .ui(ui);
        });
    story_h.run_steps(4);

    let sub_rect = story_h
        .get_by_role_and_label(egui::Role::Button, &sub_key)
        .rect();
    let expected_x = sub_rect.right() - f32::from(theme::PANE_PAD) - theme::CARET / 2.0;
    let has_chevron = story_h.output().shapes.iter().any(|clipped| {
        let bounds = match &clipped.shape {
            egui::Shape::Rect(rect) if rect.brush.is_some() => Some(rect.rect),
            egui::Shape::Mesh(mesh) => Some(mesh.calc_bounds()),
            _ => None,
        };
        bounds
            .is_some_and(|b| sub_rect.contains_rect(b) && (b.center().x - expected_x).abs() <= 2.0)
    });
    assert!(
        has_chevron,
        "Subtasks row {sub_key} ({sub_rect:?}) must paint right-aligned chevron near x={expected_x}"
    );
}
