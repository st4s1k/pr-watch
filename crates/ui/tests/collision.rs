use egui::{
    vec2, Area, Context, FontDefinitions, FontFamily, Id, Order, Pos2, Rect, ScrollArea, Sense,
};
use prw_ui::collision::{self, Collision};
use prw_ui::icons::Icon;
use prw_ui::stripebutton::{StripeButton, StripeColours};
use prw_ui::tabs::TabMark;
use prw_ui::theme::{self, Tone, SEMIBOLD, SPRING_NIGHT};

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    let mut defs = FontDefinitions::default();
    let regular = defs.families[&FontFamily::Proportional].clone();
    defs.families
        .insert(FontFamily::Name(SEMIBOLD.into()), regular);
    ctx.set_fonts(defs);
    egui_extras::install_image_loaders(ctx);
    collision::watch(ctx);
}

#[test]
fn clipped_scroll_shapes_do_not_collide() {
    let width = 300.0;
    let height = 80.0;
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, height))
        .build_ui(|ui| {
            ScrollArea::vertical().show(ui, |ui| {
                for n in 0..20 {
                    ui.label(format!("Scrollable row number {n}"));
                }
            });
        });
    harness.run();
    collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(Pos2::ZERO, vec2(width, height)),
    );
}

#[test]
fn tooltip_layer_over_text_does_not_fail_collision_check() {
    let width = 300.0;
    let height = 100.0;
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, height))
        .build_ui(|ui| {
            ui.label("Underlying pane text");
            Area::new(Id::unique("test-tooltip"))
                .order(Order::Tooltip)
                .fixed_pos(Pos2::ZERO)
                .show(ui.ctx(), |ui| {
                    ui.label("Tooltip text right on top");
                });
        });
    harness.run();
    collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(Pos2::ZERO, vec2(width, height)),
    );
}

#[test]
fn stripe_button_badge_does_not_collide_with_label() {
    let width = 200.0;
    let height = 80.0;
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, height))
        .build_ui(|ui| {
            let t = theme::tokens(ui.ctx());
            let _ = StripeButton {
                icon: Icon::Review,
                name: "Reviews",
                label: Some("Reviews"),
                width: 140.0,
                badge: Some(("12".to_owned(), Tone::Amber)),
                mark: TabMark::None,
                colours: StripeColours::plain(t),
            }
            .show(ui, false, Sense::click());
        });
    harness.run();
    collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(Pos2::ZERO, vec2(width, height)),
    );
}

#[test]
fn stripe_button_mark_does_not_collide_with_label() {
    let width = 200.0;
    let height = 80.0;
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, height))
        .build_ui(|ui| {
            let t = theme::tokens(ui.ctx());
            let _ = StripeButton {
                icon: Icon::DevChat,
                name: "Dev chat",
                label: Some("Dev chat"),
                width: 140.0,
                badge: None,
                mark: TabMark::Unread,
                colours: StripeColours::violet(t),
            }
            .show(ui, false, Sense::click());
        });
    harness.run();
    collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(Pos2::ZERO, vec2(width, height)),
    );
}

#[test]
fn true_same_layer_overlap_fails_check() {
    let width = 300.0;
    let height = 80.0;
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, height))
        .build_ui(|ui| {
            let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), vec2(120.0, theme::ROW));
            ui.put(rect, egui::Label::new("First overlapping text"));
            ui.put(rect, egui::Label::new("Second overlapping text"));
        });
    harness.run();
    let found = collision::check(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(Pos2::ZERO, vec2(width, height)),
    );
    assert!(
        found
            .iter()
            .any(|one| matches!(one, Collision::Overlap { .. })),
        "expected overlap, got {found:?}"
    );
}

#[test]
fn left_and_right_overflow_fail_check() {
    let width = 240.0;
    let height = 80.0;
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(width, height))
        .build_ui(|ui| {
            let t = theme::tokens(ui.ctx());
            ui.painter().text(
                Pos2::new(-30.0, 16.0),
                egui::Align2::LEFT_TOP,
                "Bleeds left",
                theme::regular(theme::BODY),
                t.text,
            );
            ui.painter().text(
                Pos2::new(width - 10.0, 44.0),
                egui::Align2::LEFT_TOP,
                "Bleeds right past frame",
                theme::regular(theme::BODY),
                t.text,
            );
        });
    harness.run();
    let found = collision::check(
        &harness.ctx,
        &harness.output().shapes,
        Rect::from_min_size(Pos2::ZERO, vec2(width, height)),
    );
    let overflows = found
        .iter()
        .filter(|one| matches!(one, Collision::Overflow { .. }))
        .count();
    assert_eq!(overflows, 2, "expected 2 overflows, got {found:?}");
}
