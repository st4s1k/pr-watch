use egui::{
    epaint::{ClippedShape, Shape},
    vec2, Context, Pos2, Rect, Vec2,
};
use egui_kittest::kittest::Queryable;
use prw_ui::chatbutton::ChatButton;
use prw_ui::theme::{self, SPRING_NIGHT};

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    egui_extras::install_image_loaders(ctx);
}

fn names(words: bool, unread: bool) -> Vec<&'static str> {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(200.0, 60.0))
        .build_ui(move |ui| {
            let _ = ChatButton {
                about: "API-31",
                words,
                unread,
            }
            .show(ui);
        });
    harness.run();
    ["Chat about API-31", "Chat about API-31, new messages"]
        .into_iter()
        .filter(|name| harness.query_by_label(name).is_some())
        .collect()
}

fn unread_dot(shapes: &[ClippedShape]) -> (Pos2, Rect) {
    fn find(shape: &Shape, clip: Rect) -> Option<(Pos2, Rect)> {
        match shape {
            Shape::Circle(circle)
                if circle.fill == SPRING_NIGHT.blue
                    && (circle.radius - theme::UNREAD_DOT).abs() < 0.1 =>
            {
                Some((circle.center, clip))
            }
            Shape::Vec(many) => many.iter().find_map(|one| find(one, clip)),
            _ => None,
        }
    }
    shapes
        .iter()
        .find_map(|clipped| find(&clipped.shape, clipped.clip_rect))
        .expect("blue unread dot is painted")
}

#[test]
fn the_chat_button_is_named_by_its_thing_and_says_new_messages() {
    assert_eq!(names(false, false), ["Chat about API-31"]);
    assert_eq!(names(true, false), ["Chat about API-31"]);
    assert_eq!(
        names(false, true),
        ["Chat about API-31, new messages"],
        "new words end the name"
    );
    assert_eq!(names(true, true), ["Chat about API-31, new messages"]);
}

#[test]
fn the_unread_dot_stands_on_the_worded_buttons_top_right_corner_whole() {
    let mut button_rect = Rect::NOTHING;
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(200.0, 80.0))
        .build_ui(|ui| {
            let strip = Rect::from_min_size(Pos2::new(20.0, 20.0), vec2(120.0, theme::ROW));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(strip));
            child.set_clip_rect(strip);
            let resp = ChatButton {
                about: "API-31",
                words: true,
                unread: true,
            }
            .show(&mut child);
            button_rect = resp.rect;
        });
    harness.run();
    let (center, clip) = unread_dot(&harness.output().shapes);
    drop(harness);
    let corner = button_rect.right_top();
    let dist = (center - corner).length();
    assert!(
        dist <= 1.0,
        "worded dot at {center:?} is {dist:.2} px from top right corner {corner:?}"
    );
    let dot_box = Rect::from_center_size(center, Vec2::splat(theme::UNREAD_DOT * 2.0));
    assert!(
        clip.contains_rect(dot_box),
        "dot {dot_box:?} is clipped by {clip:?}"
    );

    let mut bare_rect = Rect::NOTHING;
    let mut bare = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(200.0, 80.0))
        .build_ui(|ui| {
            bare_rect = ChatButton {
                about: "API-31",
                words: false,
                unread: true,
            }
            .show(ui)
            .rect;
        });
    bare.run();
    let (bare_center, _) = unread_dot(&bare.output().shapes);
    drop(bare);
    let icon = Rect::from_center_size(bare_rect.center(), Vec2::splat(theme::ICON));
    assert!(
        (bare_center - icon.right_top()).length() <= 0.1,
        "bare dot at {bare_center:?} moved from icon corner {:?}",
        icon.right_top()
    );
}

#[test]
fn bare_chat_button_draws_focus_ring_when_focused() {
    use std::cell::Cell;
    use std::rc::Rc;

    fn has_focus_stroke(shape: &Shape) -> bool {
        match shape {
            Shape::Rect(rect) => rect.stroke.color == SPRING_NIGHT.focus && rect.stroke.width > 0.0,
            Shape::Vec(many) => many.iter().any(has_focus_stroke),
            _ => false,
        }
    }

    let id = Rc::new(Cell::new(None));
    let id_set = Rc::clone(&id);
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(200.0, 80.0))
        .build_ui(move |ui| {
            let resp = ChatButton {
                about: "API-31",
                words: false,
                unread: false,
            }
            .show(ui);
            id_set.set(Some(resp.id));
        });
    harness.step();
    harness.key_press(egui::Key::Tab);
    let id = id.get().expect("button id");
    harness.ctx.memory_mut(|m| m.request_focus(id));
    harness.step();
    assert!(
        harness
            .output()
            .shapes
            .iter()
            .any(|clipped| has_focus_stroke(&clipped.shape)),
        "focused bare ChatButton must paint a focus ring"
    );
}
