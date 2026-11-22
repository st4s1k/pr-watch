// The fold header: its name gives way to its count, its note and its link, and a note's lead word can be warm.
use egui::epaint::Shape;
use egui::{vec2, Context, FontDefinitions, FontFamily, Rect};
use egui_kittest::Harness;
use prw_ui::theme::{self, SEMIBOLD, SPRING_NIGHT};
use prw_ui::widgets::{fold_header, FoldNote};
use std::sync::{Arc, Mutex};

const TITLE: &str = "[API-7] Void a market when the event is cancelled before kickoff";
const LINK: &str = "API-7 link";

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    let mut defs = FontDefinitions::default();
    let regular = defs.families[&FontFamily::Proportional].clone();
    defs.families
        .insert(FontFamily::Name(SEMIBOLD.into()), regular);
    ctx.set_fonts(defs);
}

/// One piece of text the header painted: its words, where it is and its colours (one for each section).
struct Painted {
    words: String,
    rect: Rect,
    elided: bool,
    colours: Vec<(String, egui::Color32)>,
}

/// Draws a header 400 pt wide and gives back what it painted.
fn painted(
    title: &'static str,
    note: FoldNote<'static>,
    link: Option<(&'static str, &'static str)>,
) -> Vec<Painted> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let out = seen.clone();
    let mut harness = Harness::builder()
        .with_size(vec2(400.0, 60.0))
        .with_context_setup(set_up)
        .build_ui(move |ui| {
            let mut open = true;
            fold_header(ui, title, "2 PRs", note, link, &mut open);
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
    texts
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
    };
    let texts = painted(TITLE, note, Some((LINK, "https://example.invalid")));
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
    let texts = painted(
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
    };
    let texts = painted(TITLE, note, None);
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
    };
    let texts = painted(TITLE, note, None);
    let meta = with(&texts, "2 PRs");
    let faint = SPRING_NIGHT.faint;
    for (words, colour) in &meta.colours {
        if words.contains("PRs") {
            continue;
        }
        assert_eq!(*colour, faint, "{words}");
    }
}
