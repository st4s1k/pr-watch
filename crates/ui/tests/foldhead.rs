use egui::epaint::Shape;
use egui::{vec2, Context, Rect};
use egui_kittest::kittest::Queryable;
use prw_ui::theme::{self, SPRING_NIGHT};
use prw_ui::widgets::{fold_header, group_fold, story_header, FoldNote};
use std::sync::{Arc, Mutex};

const TITLE: &str = "[API-7] Cancel an order when the item is sold out before packing";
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

#[test]
fn a_long_name_gives_way_to_the_count_the_note_and_the_link() {
    let note = FoldNote {
        lead: "You:",
        warm: true,
        rest: "2 findings",
        ..FoldNote::default()
    };
    let (texts, _) = painted(TITLE, note, Some((LINK, "https://example.invalid")));
    let link = with(&texts, LINK);
    let name = with(&texts, "[API-7]");
    let meta = with(&texts, "2 PRs");
    assert!(name.elided, "the name is cut with an ellipsis");
    assert!(!meta.elided, "the count and the note stay whole");
    assert!(
        name.rect.right() <= meta.rect.left(),
        "the name ends before the count"
    );
    assert!(
        meta.rect.right() <= link.rect.left(),
        "the note ends before the link: {} over {}",
        meta.rect.right(),
        link.rect.left()
    );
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
                "[API-5] Cancel an order",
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
fn a_long_note_leaves_the_name_half_of_the_room() {
    let note = FoldNote {
        rest: "waits for the release notes, the design review and the second approval",
        ..FoldNote::default()
    };
    let (texts, _) = painted(TITLE, note, Some((LINK, "https://example.invalid")));
    let name = with(&texts, "[API-7]");
    let meta = with(&texts, "2 PRs");
    let link = with(&texts, LINK);
    assert!(name.rect.width() >= (link.rect.left() - name.rect.left()) * 0.4);
    assert!(meta.rect.right() + theme::PAD <= link.rect.left() + 1.0);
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

fn is_whole_in_its_tooltip(draw: fn(&mut egui::Ui)) {
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(300.0, 120.0))
        .build_ui(draw);
    harness.run_steps(2);
    let count = |harness: &egui_kittest::Harness<'_>| harness.query_all_by_label(TITLE).count();
    let before = count(&harness);
    harness
        .get_by_role_and_label(egui::Role::Button, TITLE)
        .hover();
    harness.run_steps(6);
    assert_eq!(count(&harness), before + 1);
}

#[test]
fn a_heads_cut_name_is_whole_in_its_tooltip() {
    is_whole_in_its_tooltip(|ui| {
        fold_header(ui, TITLE, "2 PRs", FoldNote::default(), None, &mut true);
    });
}

#[test]
fn a_groups_cut_name_is_whole_in_its_tooltip() {
    is_whole_in_its_tooltip(|ui| {
        group_fold(ui, TITLE, "2", "", &mut true);
    });
}
