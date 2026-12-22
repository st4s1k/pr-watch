use crate::common;

use common::painted::{painted, Painted};
use common::watching::STAGES_REVIEW_WORLD;
use common::{STAGES_PR, STAGES_STORY, STAGES_TICKET};
use eframe::egui::{self, Rect, Shape};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_window::stages::{BoxMark, MapBox, Picture, StagesAnswer, Zoom};
use prw_window::stagesdiagram::Diagram;

const MAPS: [(&str, &str); 4] = [
    ("pr", STAGES_PR),
    ("review", STAGES_REVIEW_WORLD),
    ("ticket", STAGES_TICKET),
    ("story", STAGES_STORY),
];
const PANES: [egui::Vec2; 2] = [egui::vec2(1100.0, 700.0), egui::vec2(2900.0, 1800.0)];
const FREE: f32 = 6.0;

fn map(raw: &str, mark: BoxMark) -> Picture {
    let mut picture = serde_json::from_str::<StagesAnswer>(raw)
        .expect("valid stages world fixture")
        .picture;
    for one in &mut picture.boxes {
        one.mark = mark;
    }
    picture
}

fn drawn(picture: Picture, pane: egui::Vec2) -> Harness<'static, ()> {
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(pane)
        .build_ui(move |ui| {
            let mut zoom = Zoom::default();
            let _ = Diagram {
                picture: &picture,
                zoom: &mut zoom,
            }
            .ui(ui);
        });
    harness.run_steps(6);
    harness
}

struct DrawnBox {
    name: String,
    unit: f32,
    texts: Vec<Painted>,
    ticks: Vec<Rect>,
}

impl DrawnBox {
    fn of(harness: &Harness<'static, ()>, one: &MapBox) -> DrawnBox {
        let area = harness.get_by_label(&format!("Stage {}", one.title)).rect();
        let inside = |rect: Rect| area.contains(rect.left_center());
        DrawnBox {
            name: one.title.clone(),
            unit: area.width() / one.w,
            texts: painted(harness)
                .into_iter()
                .filter(|text| inside(text.rect))
                .collect(),
            ticks: harness
                .output()
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Rect(shape) if shape.brush.is_some() => Some(shape.rect),
                    Shape::Mesh(mesh) => Some(mesh.calc_bounds()),
                    _ => None,
                })
                .filter(|rect| inside(*rect))
                .collect(),
        }
    }

    fn apart(&self, tag: Rect, place: &str) {
        for text in self.texts.iter().filter(|text| text.words != "now") {
            let one_line = text.rect.y_range().intersects(tag.y_range());
            let free = (tag.left() - text.rect.right()) / self.unit;
            assert!(
                !one_line || free >= FREE - 0.01,
                "{place}, {}: {free} units between {:?} and the tag",
                self.name,
                text.words
            );
        }
    }
}

#[test]
fn now_leaves_the_words_of_every_box_free() {
    for (name, raw) in MAPS {
        for pane in PANES {
            let picture = map(raw, BoxMark::Now);
            let harness = drawn(picture.clone(), pane);
            for one in &picture.boxes {
                let shown = DrawnBox::of(&harness, one);
                let now = shown.texts.iter().find(|text| text.words == "now");
                let now = now.unwrap_or_else(|| panic!("{name}: {} says now", one.title));
                shown.apart(now.rect, name);
            }
        }
    }
}

#[test]
fn the_tick_leaves_the_words_of_every_box_free() {
    for (name, raw) in MAPS {
        for pane in PANES {
            let picture = map(raw, BoxMark::Done);
            let harness = drawn(picture.clone(), pane);
            for one in &picture.boxes {
                let shown = DrawnBox::of(&harness, one);
                assert_eq!(shown.ticks.len(), 1, "{name}: {}", one.title);
                shown.apart(shown.ticks[0], name);
            }
        }
    }
}

fn boxes_of_every_width() -> Picture {
    let mut picture = map(STAGES_TICKET, BoxMark::Now);
    let reading = picture.boxes[0].clone();
    picture.arrows.clear();
    picture.groups.clear();
    picture.starts.clear();
    picture.boxes = (0..96u8)
        .map(|n| MapBox {
            id: format!("reading-{n}"),
            title: format!("Reading {n}"),
            x: 10.0 + 160.0 * f32::from(n / 12),
            y: 2.0 + 60.0 * f32::from(n % 12),
            w: 80.0 + 0.6 * f32::from(n),
            ..reading.clone()
        })
        .collect();
    picture
}

#[test]
fn a_cut_title_leaves_now_free_at_every_width_of_the_box() {
    for pane in PANES {
        let picture = boxes_of_every_width();
        let harness = drawn(picture.clone(), pane);
        let mut cut = 0;
        for one in &picture.boxes {
            let shown = DrawnBox::of(&harness, one);
            let now = shown.texts.iter().find(|text| text.words == "now");
            let now = now.unwrap_or_else(|| panic!("{} wide says now", one.w));
            shown.apart(now.rect, &format!("{} wide", one.w));
            cut += usize::from(shown.texts.iter().any(|text| text.cut));
        }
        assert!(cut > 20, "{cut} titles are cut");
    }
}

#[test]
fn a_title_with_no_room_beside_now_on_either_line_is_cut_and_says_itself_on_hover() {
    const LONG: &str = "Waits for the shared environment";
    let mut picture = map(STAGES_TICKET, BoxMark::Now);
    let one = &mut picture.boxes[0];
    one.title = LONG.into();
    one.owner = Some("the owner of the shared environment".into());
    one.say = "now \u{b7} since 11:00".into();
    let one = one.clone();
    let mut harness = drawn(picture, PANES[0]);
    let title = |harness: &Harness<'static, ()>| {
        let shown = DrawnBox::of(harness, &one);
        shown.texts.into_iter().find(|text| text.words == LONG)
    };
    assert!(title(&harness).expect("the title").cut);
    let area = harness.get_by_label(&format!("Stage {LONG}")).rect();
    harness.hover_at(area.center());
    harness.run_steps(40);
    let whole = format!("{LONG} \u{b7} now \u{b7} since 11:00");
    assert_eq!(harness.query_all_by_label(&whole).count(), 1);
}
