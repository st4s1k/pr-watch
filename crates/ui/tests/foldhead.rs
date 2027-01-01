use egui::epaint::Shape;
use egui::{vec2, Context, Rect};
use egui_kittest::kittest::Queryable;
use prw_ui::theme::{self, SPRING_NIGHT};
use prw_ui::widgets::{
    fold_header, group_fold, setting_fold, setting_fold_with, story_header, FoldNote,
};
use std::sync::{Arc, Mutex};

const TITLE: &str = "Cancel an order when the item is sold out before packing";
const LINK: &str = "API-7 link";

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    prw_ui::kit_harness::semibold_as_regular(ctx);
}

struct Painted {
    words: String,
    rect: Rect,
    elided: bool,
    colours: Vec<(String, egui::Color32)>,
}

fn painted(
    title: &'static str,
    note: FoldNote<'static>,
    link: Option<(&'static str, &'static str)>,
) -> (Vec<Painted>, Rect) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let out = Arc::clone(&seen);
    let kept = Arc::new(Mutex::new(Rect::NOTHING));
    let room = Arc::clone(&kept);
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(400.0, 60.0))
        .build_ui(move |ui| {
            let mut open = true;
            *room.lock().unwrap() = fold_header(ui, title, "2 PRs", note, link, &mut open);
            let layer = ui.layer_id();
            let mut texts = Vec::new();
            ui.ctx().graphics(|graphics| {
                for clipped in graphics.get(layer).unwrap().all_entries() {
                    let Shape::Text(text) = &clipped.shape else {
                        continue;
                    };
                    texts.push(Painted {
                        words: text.galley.text().to_string(),
                        rect: text.visual_bounding_rect(),
                        elided: text.galley.elided,
                        colours: text
                            .galley
                            .job
                            .sections
                            .iter()
                            .map(|s| {
                                let words =
                                    &text.galley.job.text[s.byte_range.start.0..s.byte_range.end.0];
                                (words.to_string(), s.format.color)
                            })
                            .collect(),
                    });
                }
            });
            *out.lock().unwrap() = texts;
        });
    harness.run();
    let texts = std::mem::take(&mut *seen.lock().unwrap());
    let kept = *kept.lock().unwrap();
    (texts, kept)
}

fn with<'a>(texts: &'a [Painted], words: &str) -> &'a Painted {
    texts
        .iter()
        .find(|text| text.words.contains(words))
        .unwrap_or_else(|| panic!("no text with {words:?}"))
}

const LONG_NOTE: &str = "waits for the release notes, the design review and the second approval";

#[test]
fn a_long_name_keeps_half_of_the_room_and_the_long_note_is_cut() {
    let note = FoldNote {
        rest: LONG_NOTE,
        ..FoldNote::default()
    };
    let (texts, _) = painted(TITLE, note, Some((LINK, "https://example.invalid")));
    let link = with(&texts, LINK);
    let name = with(&texts, "Cancel");
    let meta = with(&texts, "2 PRs");
    let words_left = theme::PAD + theme::CARET + 2.0;
    let half = (link.rect.left() - theme::PAD - words_left) / 2.0;
    let last_letter = 10.0;
    assert!(
        name.rect.width() >= half - last_letter,
        "the name has {} of {half}",
        name.rect.width()
    );
    assert!(meta.elided, "the note ends with an ellipsis");
    assert!(name.rect.right() <= meta.rect.left());
    assert!(meta.rect.right() <= link.rect.left());
}

#[test]
fn a_name_that_fits_beside_the_count_is_whole_and_only_the_note_is_cut() {
    let title = "Cancel an order when it is sold out";
    let note = FoldNote {
        lead: "Nothing for you now:",
        rest: "Waits for Lena",
        ..FoldNote::default()
    };
    let (texts, _) = painted(title, note, None);
    assert!(!with(&texts, title).elided, "the name is whole");
    let meta = with(&texts, "2 PRs");
    assert!(meta.elided, "the note gives way");
    assert!(meta.rect.right() <= 400.0 - theme::PAD + 1.0);
}

#[test]
fn a_short_name_is_not_cut() {
    let (texts, _) = painted(
        "Retry failed uploads",
        FoldNote {
            rest: "private reviews",
            ..FoldNote::default()
        },
        None,
    );
    assert!(texts.iter().all(|text| !text.elided));
    assert!(with(&texts, "private reviews").rect.right() < 400.0);
}

#[test]
fn a_warm_lead_is_amber_and_the_rest_of_the_note_faint() {
    let note = FoldNote {
        lead: "You:",
        warm: true,
        rest: "2 findings",
        ..FoldNote::default()
    };
    let (texts, _) = painted(TITLE, note, None);
    let t = &SPRING_NIGHT;
    let meta = with(&texts, "2 PRs");
    let colour_of = |words: &str| {
        meta.colours
            .iter()
            .find(|(section, _)| section.contains(words))
            .unwrap_or_else(|| panic!("no section with {words:?}"))
            .1
    };
    assert_eq!(colour_of("2 PRs"), t.muted);
    assert_eq!(colour_of("You:"), t.amber);
    assert_eq!(colour_of("2 findings"), t.faint);
}

#[test]
fn a_lead_that_is_not_warm_is_as_faint_as_the_rest() {
    let note = FoldNote {
        lead: "Nothing for you now:",
        warm: false,
        rest: "Waits for Lena",
        ..FoldNote::default()
    };
    let (texts, _) = painted(TITLE, note, None);
    let meta = with(&texts, "2 PRs");
    let faint = SPRING_NIGHT.faint;
    for (words, colour) in &meta.colours {
        if words.contains("PRs") {
            continue;
        }
        assert_eq!(*colour, faint, "{words}");
    }
}

#[test]
fn the_link_stands_left_of_the_room_kept_for_a_control() {
    let note = FoldNote {
        rest: "2 findings",
        room: 28.0,
        ..FoldNote::default()
    };
    let (texts, kept) = painted(TITLE, note, Some((LINK, "https://example.invalid")));
    assert_eq!(kept.width(), 28.0, "the room is kept at the right end");
    let link = with(&texts, LINK);
    assert!(
        link.rect.right() <= kept.left(),
        "the link ends before the room: {} over {}",
        link.rect.right(),
        kept.left()
    );
    assert!(with(&texts, "2 PRs").rect.right() <= link.rect.left());
}

#[test]
fn story_header_is_story_head_tall_and_fold_header_keeps_head_row() {
    let seen = Arc::new(Mutex::new((Rect::NOTHING, Rect::NOTHING, Vec::new())));
    let out = Arc::clone(&seen);
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(400.0, 100.0))
        .build_ui(move |ui| {
            let mut open_story = true;
            let mut open_fold = true;
            let story = story_header(
                ui,
                "Cancel an order",
                "3 PRs",
                FoldNote::default(),
                None,
                &mut open_story,
            );
            let fold_room = fold_header(
                ui,
                "In Progress",
                "3",
                FoldNote::default(),
                None,
                &mut open_fold,
            );
            let layer = ui.layer_id();
            let mut fills = Vec::new();
            ui.ctx().graphics(|graphics| {
                for clipped in graphics.get(layer).unwrap().all_entries() {
                    if let Shape::Rect(rect) = &clipped.shape {
                        fills.push(rect.fill);
                    }
                }
            });
            *out.lock().unwrap() = (story.row, fold_room, fills);
        });
    harness.run();
    let (story_row, fold_room, fills) = seen.lock().unwrap().clone();
    assert_eq!(story_row.height(), theme::STORY_HEAD);
    assert_eq!(fold_room.height(), theme::HEAD_ROW);
    assert!(fills.contains(&SPRING_NIGHT.story_band));
    assert!(fills.contains(&SPRING_NIGHT.head));
}

#[test]
fn a_note_with_no_count_stands_one_pad_from_the_name() {
    let mut open = true;
    let texts = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&texts);
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(400.0, 60.0))
        .build_ui(move |ui| {
            let note = FoldNote {
                rest: "private",
                ..FoldNote::default()
            };
            fold_header(ui, "Your turn", "", note, None, &mut open);
            let layer = ui.layer_id();
            ui.ctx().graphics(|graphics| {
                *seen.lock().unwrap() = graphics
                    .get(layer)
                    .unwrap()
                    .all_entries()
                    .filter_map(|clipped| match &clipped.shape {
                        Shape::Text(text) => {
                            Some((text.galley.text().to_string(), text.visual_bounding_rect()))
                        }
                        _ => None,
                    })
                    .collect();
            });
        });
    harness.run();
    let texts = texts.lock().unwrap();
    let at = |words: &str| texts.iter().find(|(said, _)| said == words).unwrap().1;
    let gap = at("private").left() - at("Your turn").right();
    assert!((gap - theme::PAD).abs() <= 2.0, "the gap is {gap}");
}

fn is_whole_in_its_tooltip(title: &str, tip: &str, draw: impl FnMut(&mut egui::Ui) + 'static) {
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(300.0, 120.0))
        .build_ui(draw);
    harness.run_steps(2);
    let count = |harness: &egui_kittest::Harness<'_>| harness.query_all_by_label(tip).count();
    let before = count(&harness);
    harness
        .get_by_role_and_label(egui::Role::Button, title)
        .hover();
    harness.run_steps(6);
    assert_eq!(count(&harness), before + 1);
}

#[test]
fn a_heads_cut_name_is_whole_in_its_tooltip() {
    is_whole_in_its_tooltip(TITLE, TITLE, |ui| {
        fold_header(ui, TITLE, "2 PRs", FoldNote::default(), None, &mut true);
    });
}

#[test]
fn a_groups_cut_name_is_whole_in_its_tooltip() {
    is_whole_in_its_tooltip(TITLE, TITLE, |ui| {
        group_fold(ui, TITLE, "2", "", &mut true);
    });
}

#[test]
fn a_heads_cut_note_is_whole_in_its_tooltip() {
    let tip = format!("2 PRs You: {LONG_NOTE}");
    is_whole_in_its_tooltip("Cancel an order", &tip, |ui| {
        let note = FoldNote {
            lead: "You:",
            warm: true,
            rest: LONG_NOTE,
            ..FoldNote::default()
        };
        fold_header(ui, "Cancel an order", "2 PRs", note, None, &mut true);
    });
}

fn has_chevron_line(harness: &egui_kittest::Harness<'_>, fold_left: f32, body_rect: Rect) -> bool {
    let want_x = fold_left + theme::PAD + theme::CARET / 2.0;
    harness.output().shapes.iter().any(|clipped| {
        let Shape::LineSegment {
            points: [a, b],
            stroke,
        } = &clipped.shape
        else {
            return false;
        };
        let top = a.y.min(b.y);
        let bottom = a.y.max(b.y);
        stroke.color == SPRING_NIGHT.hair
            && (a.x - b.x).abs() <= 0.5
            && (a.x - want_x).abs() <= 1.0
            && top <= body_rect.top() + 2.0
            && bottom >= body_rect.bottom() - 2.0
    })
}

fn text_rect(harness: &egui_kittest::Harness<'_>, words: &str) -> Rect {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == words => Some(text.visual_bounding_rect()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{words:?} is not painted"))
}

#[test]
fn setting_fold_indents_body_after_chevron_with_line_and_hides_when_closed() {
    let mut open_harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(400.0, 120.0))
        .build_ui(|ui| {
            let mut open = true;
            setting_fold(ui, "Advanced", &mut open, |ui| {
                ui.label("Outside the hours");
            });
        });
    open_harness.run_steps(3);
    let fold_rect = open_harness
        .get_by_role_and_label(egui::Role::Button, "Advanced")
        .rect();
    let title = text_rect(&open_harness, "Advanced");
    let body = text_rect(&open_harness, "Outside the hours");
    assert!(
        (title.left() - body.left()).abs() <= 1.0,
        "{title:?} {body:?}"
    );
    assert!(
        has_chevron_line(&open_harness, fold_rect.left(), body),
        "setting_fold missing vertical hairline under chevron"
    );

    let mut closed_harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(400.0, 120.0))
        .build_ui(|ui| {
            let mut open = false;
            setting_fold(ui, "Advanced", &mut open, |ui| {
                ui.label("Outside the hours");
            });
        });
    closed_harness.run_steps(3);
    assert!(closed_harness.query_by_label("Outside the hours").is_none());
}

#[test]
fn setting_fold_with_places_side_control_beside_header_and_indents_body() {
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(400.0, 120.0))
        .build_ui(|ui| {
            let mut open = true;
            setting_fold_with(
                ui,
                "Model per kind",
                &mut open,
                |ui| {
                    let _ = prw_ui::controls::box_button(ui, "Auto-pick");
                },
                |ui| {
                    ui.label("Full review");
                },
            );
        });
    harness.run_steps(3);
    let fold_rect = harness
        .get_by_role_and_label(egui::Role::Button, "Model per kind")
        .rect();
    let side_rect = harness
        .get_by_role_and_label(egui::Role::Button, "Auto-pick")
        .rect();
    assert!(
        side_rect.left() >= fold_rect.right(),
        "{side_rect:?} overlaps {fold_rect:?}"
    );
    let title = text_rect(&harness, "Model per kind");
    let body = text_rect(&harness, "Full review");
    assert!(
        (title.left() - body.left()).abs() <= 1.0,
        "{title:?} {body:?}"
    );
    assert!(
        has_chevron_line(&harness, fold_rect.left(), body),
        "setting_fold_with missing vertical hairline under chevron"
    );
}
