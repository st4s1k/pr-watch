use egui::{accesskit::Toggled, epaint::Shape, vec2, Color32, Context, Frame, Role, Stroke};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette, Tone, SPRING_NIGHT};
use prw_ui::themes::Scheme;
use prw_ui::widgets;

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    egui_extras::install_image_loaders(ctx);
}

fn draw_pick_face(fallback: bool) -> Harness<'static, ()> {
    let options = vec![
        "default (Only when you ask)".to_string(),
        "Full review".to_string(),
        "Comments only".to_string(),
        "Only when you ask".to_string(),
        "Not reviewed".to_string(),
    ];
    let shown = if fallback {
        "default (Only when you ask)"
    } else {
        "Full review"
    };
    let face = if fallback {
        "Only when you ask"
    } else {
        "Full review"
    };
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 220.0))
        .build_ui(move |ui| {
            let t = theme::tokens(ui.ctx());
            ui.scope(|ui| {
                if fallback {
                    ui.visuals_mut().override_text_color = Some(t.muted);
                }
                let _ = controls::pick_face(ui, "Review", shown, face, &options);
            });
        });
    harness.run_steps(3);
    harness
}

fn painted_in_combo(harness: &Harness<'static, ()>) -> Vec<(String, egui::Color32)> {
    let area = harness
        .get_by_role_and_label(Role::ComboBox, "Review")
        .rect()
        .expand(4.0);
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) if area.contains_rect(text.visual_bounding_rect()) => {
                let colour = text
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.color)
                    .filter(|c| *c != egui::Color32::PLACEHOLDER)
                    .or(text.override_text_color)
                    .unwrap_or(egui::Color32::TRANSPARENT);
                Some((text.galley.text().to_owned(), colour))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_disabled_link_that_waits_keeps_the_busy_fade() {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 120.0))
        .build_ui(|ui| {
            widgets::pending(ui, true, |ui| {
                ui.add_enabled_ui(false, |ui| widgets::stop_link(ui, "Stopping"))
                    .inner
            });
        });
    harness.run_steps(3);
    let inked = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == "Stopping" => text
                .galley
                .rows
                .iter()
                .flat_map(|placed| &placed.row.visuals.mesh.vertices)
                .map(|vertex| vertex.color)
                .next(),
            _ => None,
        })
        .expect("the link paints its words");
    assert_eq!(inked, SPRING_NIGHT.dim.gamma_multiply(theme::BUSY_OPACITY));
}

#[test]
fn a_link_disabled_twice_over_paints_solid() {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 120.0))
        .build_ui(|ui| {
            ui.add_enabled_ui(false, |ui| {
                ui.add_enabled_ui(false, |ui| widgets::stop_link(ui, "Stopping"))
            });
        });
    harness.run_steps(3);
    let inked = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == "Stopping" => text
                .galley
                .rows
                .iter()
                .flat_map(|placed| &placed.row.visuals.mesh.vertices)
                .map(|vertex| vertex.color)
                .next(),
            _ => None,
        })
        .expect("the link paints its words");
    assert_eq!(inked, SPRING_NIGHT.dim);
}

#[test]
fn a_default_pick_shows_its_short_face_when_closed_and_keeps_its_default_row_selected() {
    let mut harness = draw_pick_face(true);
    let shown = painted_in_combo(&harness);
    assert_eq!(
        shown,
        vec![("Only when you ask".to_string(), SPRING_NIGHT.muted)]
    );
    let combo = harness.get_by_role_and_label(Role::ComboBox, "Review");
    assert_eq!(
        combo.value().as_deref(),
        Some("default (Only when you ask)")
    );
    combo.click();
    harness.run_steps(3);
    let default_row = harness.get_by_role_and_label(Role::Button, "default (Only when you ask)");
    assert_eq!(
        default_row.accesskit_node().toggled(),
        Some(Toggled::True),
        "default option stays selected in list"
    );
    let plain_rows: Vec<_> = harness
        .query_all_by_role_and_label(Role::Button, "Only when you ask")
        .collect();
    assert_eq!(plain_rows.len(), 1, "the plain option row is drawn");
    assert!(
        plain_rows
            .iter()
            .all(|node| node.accesskit_node().toggled() != Some(Toggled::True)),
        "exact non-default row must not be selected"
    );

    let mut chosen = draw_pick_face(false);
    let chosen_shown = painted_in_combo(&chosen);
    assert_eq!(
        chosen_shown,
        vec![("Full review".to_string(), SPRING_NIGHT.text)]
    );
    let combo = chosen.get_by_role_and_label(Role::ComboBox, "Review");
    assert_eq!(combo.value().as_deref(), Some("Full review"));
    combo.click();
    chosen.run_steps(3);
    assert_eq!(
        chosen
            .get_by_role_and_label(Role::Button, "Full review")
            .accesskit_node()
            .toggled(),
        Some(Toggled::True)
    );
}

fn collect_shapes(shape: &Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(items) => {
            for item in items {
                collect_shapes(item, out);
            }
        }
        other => out.push(other.clone()),
    }
}

fn render_on_panel(
    palette: &'static Palette,
    mut draw: impl FnMut(&mut egui::Ui) + 'static,
) -> Vec<Shape> {
    let mut harness =
        prw_ui::kit_harness::builder(palette, prw_ui::kit_harness::semibold_as_regular)
            .with_size(vec2(260.0, 90.0))
            .build_ui(move |ui| {
                let t = theme::tokens(ui.ctx());
                Frame::new()
                    .fill(t.panel)
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        draw(ui);
                    });
            });
    harness.run_steps(2);
    let mut shapes = Vec::new();
    for clipped in &harness.output().shapes {
        collect_shapes(&clipped.shape, &mut shapes);
    }
    shapes
}

#[test]
fn widgets_switch_off_has_visible_outline_and_muted_knob_in_every_theme() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let shapes = render_on_panel(p, |ui| {
            let mut off = false;
            widgets::switch(ui, &mut off, "Auto");
        });
        let has_track_stroke = shapes.iter().any(|shape| match shape {
            Shape::Rect(rect) => {
                rect.stroke.width > 0.0
                    && rect.stroke.color != Color32::TRANSPARENT
                    && theme::contrast(rect.stroke.color, p.panel) >= 3.0
            }
            _ => false,
        });
        assert!(
            has_track_stroke,
            "{}: widgets::switch off needs >= 3:1 outline on panel",
            scheme.name
        );
        let knob = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Circle(circle) => Some(circle.fill),
                _ => None,
            })
            .expect("switch paints a knob circle");
        assert_eq!(
            knob, p.muted,
            "{}: widgets::switch off knob must use p.muted",
            scheme.name
        );
    }
}

#[test]
fn widgets_switch_on_chrome_holds_contrast_in_every_theme() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        for initial in [false, true] {
            let shapes = render_on_panel(p, move |ui| {
                let mut on = initial;
                widgets::switch_on_chrome(ui, &mut on, "Dev tools");
            });
            let holds = shapes.iter().any(|shape| match shape {
                Shape::Rect(rect) if rect.rect.width() <= 32.0 && rect.rect.height() <= 20.0 => {
                    let fill_ok = theme::contrast(rect.fill, p.chrome) >= 3.0;
                    let stroke_ok = rect.stroke.width > 0.0
                        && rect.stroke.color != Color32::TRANSPARENT
                        && theme::contrast(rect.stroke.color, p.chrome) >= 3.0;
                    fill_ok || stroke_ok
                }
                _ => false,
            });
            assert!(
                holds,
                "{}: widgets::switch (on={initial}) needs >= 3:1 contrast on chrome",
                scheme.name
            );
        }
    }
}

#[test]
fn controls_switch_off_has_visible_outline_and_muted_knob_in_every_theme() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let shapes = render_on_panel(p, |ui| {
            let mut off = false;
            controls::switch(ui, &mut off, "Dark", "Switch theme");
        });
        let has_track_stroke = shapes.iter().any(|shape| match shape {
            Shape::Rect(rect) => {
                rect.stroke.width > 0.0
                    && rect.stroke.color != Color32::TRANSPARENT
                    && theme::contrast(rect.stroke.color, p.panel) >= 3.0
            }
            _ => false,
        });
        assert!(
            has_track_stroke,
            "{}: controls::switch off needs >= 3:1 outline on panel",
            scheme.name
        );
        let knob = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Circle(circle) => Some(circle.fill),
                _ => None,
            })
            .expect("board switch paints a knob circle");
        assert_eq!(
            knob, p.muted,
            "{}: controls::switch off knob must use p.muted",
            scheme.name
        );
    }
}

#[test]
fn chip_uses_neutral_button_look_and_red_badge_reads_on_every_theme() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let chip_shapes = render_on_panel(p, |ui| {
            let (rect, _) = ui.allocate_exact_size(theme::KIT_CHIP_SIZE, egui::Sense::hover());
            widgets::chip(ui, rect, "Stages");
        });
        let (rect_fill, rect_stroke) = chip_shapes
            .iter()
            .rev()
            .find_map(|shape| match shape {
                Shape::Rect(rect) if rect.rect.width() <= theme::KIT_CHIP_SIZE.x + 1.0 => {
                    Some((rect.fill, rect.stroke))
                }
                _ => None,
            })
            .expect("chip paints a rect");
        assert_eq!(
            rect_fill, p.face,
            "{}: chip fill must be neutral p.face",
            scheme.name
        );
        assert_eq!(
            rect_stroke,
            Stroke::new(1.0, p.raised_edge),
            "{}: chip outline must be p.raised_edge",
            scheme.name
        );
        let badge_shapes = render_on_panel(p, |ui| {
            let (r_red, _) = ui.allocate_exact_size(vec2(24.0, 18.0), egui::Sense::hover());
            widgets::badge(ui, r_red, "2", Tone::Red);
            let (r_muted, _) = ui.allocate_exact_size(vec2(24.0, 18.0), egui::Sense::hover());
            widgets::badge(ui, r_muted, "3", Tone::Muted);
        });
        let red_ink = badge_shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(text) if text.galley.text() == "2" => text
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|s| s.format.color)
                    .filter(|c| *c != Color32::PLACEHOLDER)
                    .or(text.override_text_color),
                _ => None,
            })
            .expect("red badge paints text");
        assert!(
            theme::contrast(red_ink, p.red) >= 4.5,
            "{}: red badge text must hold >= 4.5:1",
            scheme.name
        );
        let has_muted_stroke = badge_shapes.iter().any(|shape| match shape {
            Shape::Rect(rect) if rect.fill == p.raised => rect.stroke.width > 0.0,
            _ => false,
        });
        assert!(
            has_muted_stroke,
            "{}: muted badge needs visible outline on raised",
            scheme.name
        );
    }
}

#[test]
fn status_draws_a_dot_and_body_or_muted_words() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let shapes = render_on_panel(p, |ui| {
            let t = theme::tokens(ui.ctx());
            widgets::status(ui, "In Progress", t.prwatch, false);
            widgets::status(ui, "Done", t.green, true);
        });
        let prog_dot = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Circle(circle) if circle.fill == p.prwatch_mark => Some(*circle),
                _ => None,
            })
            .expect("In Progress status dot");
        let done_dot = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Circle(circle) if circle.fill == p.green_mark => Some(*circle),
                _ => None,
            })
            .expect("Done status dot");
        assert!(theme::contrast(prog_dot.fill, p.panel) >= 3.0);
        assert!(theme::contrast(done_dot.fill, p.panel) >= 3.0);
        let prog_text = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(text) if text.galley.text() == "In Progress" => Some(text.clone()),
                _ => None,
            })
            .expect("In Progress text");
        let done_text = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(text) if text.galley.text() == "Done" => Some(text.clone()),
                _ => None,
            })
            .expect("Done text");
        let text_ink = |text: &egui::epaint::TextShape| {
            text.galley
                .job
                .sections
                .first()
                .map(|s| s.format.color)
                .filter(|c| *c != Color32::PLACEHOLDER)
                .or(text.override_text_color)
                .unwrap_or(Color32::TRANSPARENT)
        };
        assert_eq!(text_ink(&prog_text), p.text, "{}: body ink", scheme.name);
        assert_eq!(text_ink(&done_text), p.muted, "{}: muted ink", scheme.name);
        assert!(theme::contrast(text_ink(&prog_text), p.panel) >= 4.5);
        assert!(theme::contrast(text_ink(&done_text), p.panel) >= 4.5);
        assert!(
            prog_text.pos.x >= prog_dot.center.x + prog_dot.radius,
            "{}: text sits after dot",
            scheme.name
        );
    }
}

#[test]
fn spring_picked_shape_and_chip_match_d2() {
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(120.0, 22.0));
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let shape = widgets::picked_shape(p, rect, 0.0);
        if scheme.id == "spring" {
            let Shape::Vec(items) = shape else {
                panic!("Spring picked_shape must be Vec with ground + left bar");
            };
            assert_eq!(items.len(), 2);
            let Shape::Rect(bar) = &items[1] else {
                panic!("Spring picked bar must be Rect");
            };
            assert_eq!(bar.rect.width(), theme::PICKED_BAR);
            assert_eq!(bar.fill, p.brand);
        } else {
            let Shape::Rect(fill) = shape else {
                panic!("{}: picked_shape must be single Rect", scheme.name);
            };
            assert_eq!(fill.fill, p.selected);
        }
        let shapes = render_on_panel(p, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 18.0), egui::Sense::hover());
            widgets::badge(ui, r, "5", Tone::Amber);
        });
        let badge_rect = shapes
            .iter()
            .rev()
            .find_map(|s| match s {
                Shape::Rect(r) if r.rect.width() <= 24.5 => Some(r.clone()),
                _ => None,
            })
            .expect("badge rect");
        assert_ne!(
            badge_rect.fill, p.chip_fill,
            "{}: amber badge must not use chip_fill",
            scheme.name
        );
        assert_eq!(
            badge_rect.fill,
            p.pill_ground(p.amber, theme::PILL_WASH),
            "{}: amber badge fill",
            scheme.name
        );
        let expected_edge = if theme::is_dark(p) {
            p.amber.gamma_multiply(0.65)
        } else {
            p.amber_mark
        };
        assert_eq!(
            badge_rect.stroke.color, expected_edge,
            "{}: amber badge edge",
            scheme.name
        );
    }
}

#[test]
fn tooltip_stays_outside_recorded_header_and_closes_on_escape() {
    let header = egui::Rect::from_min_max(egui::pos2(0.0, 34.0), egui::pos2(360.0, 58.0));
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(360.0, 140.0))
        .build_ui(move |ui| {
            widgets::record_header(ui.ctx(), header);
            ui.horizontal(|ui| {
                ui.add_space(220.0);
                let ask = ui.button("Ask");
                let _ = widgets::tooltip(ask, "Ask: a clean chat");
            });
            ui.add_space(60.0);
            let _ = ui.label("Away");
        });
    harness.run_steps(2);
    harness.get_by_label("Ask").hover();
    harness.run_steps(6);
    let viewport = harness.ctx.viewport_rect();
    let tip = harness
        .query_all_by_label("Ask: a clean chat")
        .next()
        .expect("tooltip opens on hover")
        .rect();
    assert!(viewport.contains_rect(tip), "tooltip stays in viewport");
    assert!(
        !tip.intersects(header),
        "tooltip ({tip:?}) stays outside header ({header:?})"
    );
    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    assert!(
        harness
            .query_all_by_label("Ask: a clean chat")
            .next()
            .is_none(),
        "Escape hides tooltip while pointer remains"
    );
    harness.get_by_label("Away").hover();
    harness.run_steps(3);
    harness.get_by_label("Ask").hover();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("Ask: a clean chat")
            .next()
            .is_some(),
        "tooltip opens again after pointer leaves and re-enters"
    );
}

#[test]
fn dropdown_tooltip_stays_outside_recorded_header_and_closes_on_escape() {
    let header = egui::Rect::from_min_max(egui::pos2(0.0, 34.0), egui::pos2(480.0, 58.0));
    let options = ["1 min", "5 min"];
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(480.0, 140.0))
        .build_ui(move |ui| {
            widgets::record_header(ui.ctx(), header);
            ui.horizontal(|ui| {
                ui.add_space(120.0);
                let _ = controls::dropdown_with(
                    ui,
                    "Every",
                    "1 min",
                    &options,
                    &[],
                    Some("How often PR Watch checks GitHub"),
                    &controls::Barred::default(),
                );
            });
            ui.add_space(60.0);
            let _ = ui.label("Away");
        });
    harness.run_steps(2);
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .hover();
    harness.run_steps(6);
    let viewport = harness.ctx.viewport_rect();
    let tip = harness
        .query_all_by_label("How often PR Watch checks GitHub")
        .next()
        .expect("dropdown tooltip opens on hover")
        .rect();
    assert!(viewport.contains_rect(tip), "tooltip stays in viewport");
    assert!(
        !tip.intersects(header),
        "tooltip ({tip:?}) stays outside header ({header:?})"
    );
    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    assert!(
        harness
            .query_all_by_label("How often PR Watch checks GitHub")
            .next()
            .is_none(),
        "Escape hides dropdown tooltip while pointer remains"
    );
    harness.get_by_label("Away").hover();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .hover();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("How often PR Watch checks GitHub")
            .next()
            .is_some(),
        "dropdown tooltip opens again after pointer leaves and re-enters"
    );
}

#[test]
fn closed_tooltip_skips_text_layout() {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 120.0))
        .build_ui_state(
            move |ui, added_while_closed: &mut usize| {
                let ask = ui.button("Ask");
                let before = ui.ctx().fonts_mut(|fonts| fonts.num_galleys_in_cache());
                let _ = widgets::tooltip(ask, "Never laid out while closed");
                let after = ui.ctx().fonts_mut(|fonts| fonts.num_galleys_in_cache());
                *added_while_closed += after.saturating_sub(before);
            },
            0usize,
        );
    harness.run_steps(2);
    assert_eq!(*harness.state(), 0, "closed tooltip must not lay out text");
    harness.get_by_label("Ask").hover();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("Never laid out while closed")
            .next()
            .is_some(),
        "tooltip still opens when hovered"
    );
}

#[test]
fn disabled_tooltip_stays_outside_recorded_header_and_closes_on_escape() {
    let header = egui::Rect::from_min_max(egui::pos2(0.0, 34.0), egui::pos2(360.0, 58.0));
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(360.0, 140.0))
        .build_ui(move |ui| {
            widgets::record_header(ui.ctx(), header);
            ui.horizontal(|ui| {
                ui.add_space(220.0);
                let save = ui.add_enabled(false, egui::Button::new("Save"));
                let _ = widgets::disabled_tooltip(save, "Paste a token first");
            });
            ui.add_space(60.0);
            let _ = ui.label("Away");
        });
    harness.run_steps(2);
    harness.get_by_label("Save").hover();
    harness.run_steps(6);
    let viewport = harness.ctx.viewport_rect();
    let tip = harness
        .query_all_by_label("Paste a token first")
        .next()
        .expect("disabled tooltip opens on hover")
        .rect();
    assert!(
        viewport.contains_rect(tip),
        "disabled tooltip stays in viewport"
    );
    assert!(
        !tip.intersects(header),
        "disabled tooltip ({tip:?}) stays outside header ({header:?})"
    );
    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    assert!(
        harness
            .query_all_by_label("Paste a token first")
            .next()
            .is_none(),
        "Escape hides disabled tooltip while pointer remains"
    );
    harness.get_by_label("Away").hover();
    harness.run_steps(3);
    harness.get_by_label("Save").hover();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("Paste a token first")
            .next()
            .is_some(),
        "disabled tooltip opens again after pointer leaves and re-enters"
    );
}

#[test]
fn closed_disabled_tooltip_skips_text_layout() {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 120.0))
        .build_ui_state(
            move |ui, added_while_closed: &mut usize| {
                let save = ui.add_enabled(false, egui::Button::new("Save"));
                let before = ui.ctx().fonts_mut(|fonts| fonts.num_galleys_in_cache());
                let _ =
                    widgets::disabled_tooltip(save, "Disabled text never laid out while closed");
                let after = ui.ctx().fonts_mut(|fonts| fonts.num_galleys_in_cache());
                *added_while_closed += after.saturating_sub(before);
            },
            0usize,
        );
    harness.run_steps(2);
    assert_eq!(
        *harness.state(),
        0,
        "closed disabled tooltip must not lay out text"
    );
    harness.get_by_label("Save").hover();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("Disabled text never laid out while closed")
            .next()
            .is_some(),
        "disabled tooltip still opens when hovered"
    );
}

#[test]
fn tooltip_sets_accesskit_description_without_labeling_containers() {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 180.0))
        .build_ui(|ui| {
            let row = ui
                .horizontal(|ui| {
                    ui.label("Row item");
                })
                .response
                .interact(egui::Sense::hover());
            let _ = widgets::tooltip(row, "Container hover detail");
            let icon = ui.add(egui::Button::image(Icon::Plus.image(theme::ICON)));
            let _ = widgets::tooltip(icon, "Add an entry");
            let disabled_icon =
                ui.add_enabled(false, egui::Button::image(Icon::Cross.image(theme::ICON)));
            let _ = widgets::disabled_tooltip(disabled_icon, "Disabled close");
        });
    harness.run_steps(2);
    assert!(
        harness.query_by_label("Container hover detail").is_none(),
        "GenericContainer must not receive tooltip text as pre-hover label"
    );
    let described = harness
        .query_all_by_role(Role::GenericContainer)
        .find(|node| {
            node.accesskit_node().description().as_deref() == Some("Container hover detail")
        });
    assert!(
        described.is_some(),
        "GenericContainer must receive tooltip text as AccessKit description"
    );
    let icon = harness.get_by_role_and_label(Role::Button, "Add an entry");
    assert_eq!(
        icon.accesskit_node().description().as_deref(),
        Some("Add an entry"),
        "unlabeled non-container control must receive tooltip text as both label and description"
    );
    let disabled_icon = harness.get_by_role_and_label(Role::Button, "Disabled close");
    assert_eq!(
        disabled_icon.accesskit_node().description().as_deref(),
        Some("Disabled close"),
        "unlabeled disabled control must receive disabled tooltip text as both label and description"
    );
}

fn single_line_button_max(ctx: &Context) -> f32 {
    let style = ctx.global_style();
    let font = style.text_styles[&egui::TextStyle::Button].clone();
    let line = ctx.fonts_mut(|f| f.row_height(&font));
    (line + 2.0 * style.spacing.button_padding.y).max(style.spacing.interact_size.y) + 4.0
}

#[test]
fn button_face_keeps_its_label_on_one_line_and_moves_whole() {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(120.0, 120.0))
        .build_ui(|ui| {
            let t = theme::tokens(ui.ctx());
            ui.horizontal_wrapped(|ui| {
                ui.label("Ok");
                ui.add(controls::button_face(
                    Icon::Comment.image(theme::ICON),
                    "Pause all now",
                    Kind::Plain,
                    t,
                ));
            });
        });
    harness.run_steps(2);
    let max_h = single_line_button_max(&harness.ctx);
    let label = harness.get_by_label("Ok").rect();
    let button = harness
        .get_by_role_and_label(Role::Button, "Pause all now")
        .rect();
    assert!(
        button.height() <= max_h,
        "button_face wrapped: height {} > {max_h}",
        button.height()
    );
    assert!(
        button.min.y >= label.max.y - 1.0,
        "button_face did not move whole to second row: button {button:?}, label {label:?}"
    );
}

#[test]
fn walk_keeps_its_label_on_one_line_and_moves_whole() {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(120.0, 120.0))
        .build_ui(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Ok");
                let _ =
                    controls::walk(ui, Icon::External.image(theme::ICON), "Next item now", true);
            });
        });
    harness.run_steps(2);
    let max_h = single_line_button_max(&harness.ctx);
    let label = harness.get_by_label("Ok").rect();
    let button = harness
        .get_by_role_and_label(Role::Button, "Next item now")
        .rect();
    assert!(
        button.height() <= max_h,
        "walk wrapped: height {} > {max_h}",
        button.height()
    );
    assert!(
        button.min.y >= label.max.y - 1.0,
        "walk did not move whole to second row: button {button:?}, label {label:?}"
    );
}

#[test]
fn button_helpers_keep_their_labels_on_one_line() {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(120.0, 140.0))
        .build_ui(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Ok");
                ui.add(controls::button("Acknowledge all"));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Ok");
                ui.add(controls::image_button(
                    Icon::Comment.image(theme::ICON),
                    "Restart now",
                ));
            });
        });
    harness.run_steps(2);
    let max_h = single_line_button_max(&harness.ctx);
    for label in ["Acknowledge all", "Restart now"] {
        let rect = harness.get_by_role_and_label(Role::Button, label).rect();
        assert!(
            rect.height() <= max_h,
            "{label} wrapped: height {} > {max_h}",
            rect.height()
        );
    }
}

#[test]
fn a_dropdown_draws_the_down_chevron() {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 120.0))
        .build_ui(|ui| {
            let _ = controls::dropdown_with(
                ui,
                "Every",
                "1 min",
                &["1 min", "5 min"],
                &[],
                None,
                &controls::Barred::default(),
            );
        });
    harness.run_steps(2);
    harness.ctx.forget_all_images();
    harness.run_steps(2);
    assert!(harness.ctx.try_load_bytes("bytes://icon-Down.svg").is_ok());
}

#[test]
fn two_dropdowns_with_one_name_and_different_faces_let_the_window_rest() {
    let options = ["Not set", "Fixed", "Won't fix"];
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 160.0))
        .build_ui(move |ui| {
            for (row, shown) in ["Not set", "Fixed"].into_iter().enumerate() {
                let _ = controls::pick_response(
                    ui,
                    egui::IdSalt::new(("mark", row)),
                    "Mark this finding",
                    shown,
                    &options,
                );
            }
        });
    let rested = harness.try_run().map_err(|err| err.to_string());
    assert!(
        rested.is_ok(),
        "two finding rows, nothing changes, yet the window keeps asking to repaint: {rested:?}"
    );
}

#[test]
fn one_dropdown_keeps_its_face_width_and_rests() {
    let options = ["1 min", "5 min", "15 min"];
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 120.0))
        .build_ui(move |ui| {
            let _ = controls::dropdown_with(
                ui,
                "Every",
                "1 min",
                &options,
                &[],
                None,
                &controls::Barred::default(),
            );
        });
    harness.run();
    let salt = egui::IdSalt::new("Every");
    let wide = controls::face_width(&harness.ctx, salt).expect("face width recorded");
    assert!(wide > 0.0, "face width should be positive, got {wide}");
    let rect_before = harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .rect();
    assert!((rect_before.width() - wide).abs() < 1.0);
    harness.step();
    assert!(!harness.ctx.has_requested_repaint());
    let rect_after = harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .rect();
    assert!((rect_after.width() - rect_before.width()).abs() < 0.1);
}

#[test]
fn two_same_named_dropdowns_keep_separate_face_widths_and_name() {
    let options = ["OK", "Won't fix right now"];
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 160.0))
        .build_ui(move |ui| {
            for (row, shown) in ["OK", "Won't fix right now"].into_iter().enumerate() {
                let _ = controls::pick_response(
                    ui,
                    egui::IdSalt::new(("mark", row)),
                    "Mark this finding",
                    shown,
                    &options,
                );
            }
        });
    harness.run();
    let short_key = egui::IdSalt::new(("mark", 0));
    let long_key = egui::IdSalt::new(("mark", 1));
    let short_w = controls::face_width(&harness.ctx, short_key).expect("first box width");
    let long_w = controls::face_width(&harness.ctx, long_key).expect("second box width");
    assert!(
        long_w > short_w,
        "longer face ({long_w}) should be wider than shorter face ({short_w})"
    );
    assert_eq!(
        controls::widest_face(&harness.ctx, [short_key, long_key]),
        Some(long_w)
    );
    let named = harness
        .query_all_by_role_and_label(Role::ComboBox, "Mark this finding")
        .count();
    assert_eq!(named, 2);
}

fn drawn(
    palette: &'static Palette,
    enabled: bool,
    draw: fn(&mut egui::Ui),
) -> Vec<egui::epaint::ClippedShape> {
    let mut harness = prw_ui::kit_harness::builder(palette, |ctx| {
        egui_extras::install_image_loaders(ctx);
        prw_ui::kit_harness::semibold_as_regular(ctx);
    })
    .with_size(vec2(200.0, 60.0))
    .build_ui(move |ui| {
        ui.add_enabled_ui(enabled, draw);
    });
    harness.run_steps(6);
    harness.output().shapes.clone()
}

fn words_ink(shapes: &[egui::epaint::ClippedShape]) -> Color32 {
    let ink = shapes.iter().find_map(|clipped| match &clipped.shape {
        Shape::Text(text) => {
            let vertices = &text.galley.rows[0].visuals.mesh.vertices;
            let own = vertices.iter().map(|vertex| vertex.color).next()?;
            Some(match text.override_text_color {
                Some(ink) => ink,
                None if own == Color32::PLACEHOLDER => text.fallback_color,
                None => own,
            })
        }
        _ => None,
    });
    ink.expect("painted words")
}

fn icon_ink(shapes: &[egui::epaint::ClippedShape]) -> Color32 {
    let ink = shapes.iter().find_map(|clipped| match &clipped.shape {
        Shape::Rect(rect) if rect.brush.is_some() => Some(rect.fill),
        Shape::Mesh(mesh) => mesh.vertices.first().map(|vertex| vertex.color),
        _ => None,
    });
    ink.expect("a painted icon")
}

type Face = (&'static str, fn(&mut egui::Ui));

const FACES_WITH_AN_ICON: [Face; 4] = [
    ("danger button", |ui| {
        let _ = controls::danger_button(ui, Some(Icon::Power.image(theme::ICON)), "Shut down");
    }),
    ("plain danger button", |ui| {
        let icon = Icon::Cross.image(theme::ICON);
        let _ = controls::plain_button(ui, icon, "Remove", Kind::Danger);
    }),
    ("row button", |ui| {
        let icon = Icon::Park.image(theme::ICON);
        let _ = controls::row_button(ui, icon, "Park", true, "", None);
    }),
    ("flat chevron", |ui| {
        let face = controls::flat_chevron_face("Folder", theme::tokens(ui.ctx()));
        let _ = ui.add(face);
    }),
];

#[test]
fn a_buttons_icon_has_the_colour_of_its_words() {
    for scheme in Scheme::ALL {
        for (name, draw) in FACES_WITH_AN_ICON {
            let shapes = drawn(scheme.palette, true, draw);
            assert_eq!(
                icon_ink(&shapes),
                words_ink(&shapes),
                "{}: {name}",
                scheme.name
            );
        }
    }
}

const FRAMED: [Face; 4] = [
    ("main button", |ui| {
        let _ = widgets::main_button(ui, "Start");
    }),
    ("box button", |ui| {
        let _ = controls::box_button(ui, "Cancel");
    }),
    ("danger button", |ui| {
        let _ = controls::danger_button(ui, None, "Stop");
    }),
    ("plain button", |ui| {
        let icon = Icon::Check.image(theme::ICON);
        let _ = controls::plain_button(ui, icon, "Test", Kind::Plain);
    }),
];

#[test]
fn every_framed_button_has_one_disabled_look() {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Look {
        fill: Color32,
        edge: Color32,
        ink: Color32,
    }
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let mut shared: Option<Look> = None;
        for (name, draw) in FRAMED {
            let shapes = drawn(p, false, draw);
            let frame = shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    Shape::Rect(rect) if rect.brush.is_none() && rect.stroke.width > 0.0 => {
                        Some((rect.fill, rect.stroke.color))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{}: {name} has a disabled frame", scheme.name));
            let (fill, edge) = frame;
            assert!(
                !shapes.iter().any(|clipped| matches!(
                    &clipped.shape,
                    Shape::Rect(rect) if rect.brush.is_none() && rect.fill == p.raised
                )),
                "{}: {name} must not paint an elevated raised fill",
                scheme.name
            );
            assert_eq!(
                fill,
                Color32::TRANSPARENT,
                "{}: {name} disabled fill must be flat transparent",
                scheme.name
            );
            assert_eq!(
                edge, p.edge,
                "{}: {name} disabled edge must be subtle edge",
                scheme.name
            );
            for (ground_name, ground) in [("bg", p.bg), ("panel", p.panel)] {
                assert!(
                    theme::contrast(edge, ground) < theme::contrast(p.raised_edge, ground),
                    "{}: {name} disabled edge on {ground_name} must be quieter than raised_edge",
                    scheme.name
                );
            }
            let ink = words_ink(&shapes);
            assert_eq!(
                ink, p.dim,
                "{}: {name} disabled ink must be dim",
                scheme.name
            );
            for (ground_name, ground) in [("bg", p.bg), ("panel", p.panel)] {
                assert!(
                    theme::contrast(ink, ground) < theme::contrast(p.faint, ground),
                    "{}: {name} disabled ink on {ground_name} must be dimmer than faint",
                    scheme.name
                );
                assert!(
                    theme::contrast(ink, ground) < theme::contrast(p.text, ground),
                    "{}: {name} disabled ink on {ground_name} must be dimmer than text",
                    scheme.name
                );
            }
            if name == "plain button" {
                assert_eq!(
                    icon_ink(&shapes),
                    ink,
                    "{}: {name} disabled icon matches disabled words",
                    scheme.name
                );
            }
            let look = Look { fill, edge, ink };
            if let Some(first) = shared {
                assert_eq!(
                    look, first,
                    "{}: {name} must share one disabled look",
                    scheme.name
                );
            } else {
                shared = Some(look);
            }
        }
    }
}

#[test]
fn disabled_buttons_keep_hover_tooltip_with_default_cursor() {
    let why = "No finished error to clear.";
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, |ctx| {
        set_up(ctx);
        prw_ui::kit_harness::semibold_as_regular(ctx);
    })
    .with_size(vec2(360.0, 120.0))
    .build_ui(move |ui| {
        ui.horizontal(|ui| {
            ui.add_enabled_ui(false, |ui| {
                let _ = widgets::main_button(ui, "Start").on_disabled_hover_text(why);
                let _ = controls::box_button(ui, "Cancel").on_disabled_hover_text(why);
                let _ = controls::danger_button(ui, None, "Stop").on_disabled_hover_text(why);
                let icon = Icon::Check.image(theme::ICON);
                let _ = controls::plain_button(ui, icon, "Clear done", Kind::Plain)
                    .on_disabled_hover_text(why);
            });
        });
    });
    harness.run_steps(3);
    for label in ["Start", "Cancel", "Stop", "Clear done"] {
        harness.get_by_role_and_label(Role::Button, label).hover();
        harness.run_steps(6);
        assert!(
            harness.query_all_by_label(why).next().is_some(),
            "{label}: disabled hover tooltip must show"
        );
        assert_eq!(
            harness.output().platform_output.cursor_icon,
            egui::CursorIcon::Default,
            "{label}: disabled button keeps default arrow cursor"
        );
    }
}

#[test]
fn a_disabled_web_link_is_dim_words_that_do_not_fade() {
    let shapes = drawn(&SPRING_NIGHT, false, |ui| {
        controls::web_link(ui, "View docs", "https://example.invalid");
    });
    assert_eq!(words_ink(&shapes), SPRING_NIGHT.dim);
}

#[test]
fn every_framed_button_is_as_high_as_the_ones_beside_it() {
    let heights = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = std::rc::Rc::clone(&heights);
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, |ctx| {
        set_up(ctx);
        prw_ui::kit_harness::semibold_as_regular(ctx);
    })
    .with_size(vec2(400.0, 60.0))
    .build_ui(move |ui| {
        ui.horizontal(|ui| {
            *seen.borrow_mut() = vec![
                widgets::main_button(ui, "Start").rect.height(),
                controls::box_button(ui, "Cancel").rect.height(),
                controls::danger_button(ui, None, "Stop").rect.height(),
            ];
        });
    });
    harness.run_steps(2);
    assert_eq!(*heights.borrow(), [theme::CONTROL_HIGH; 3]);
}

#[test]
fn a_checkbox_stands_at_the_first_line_of_its_words_and_the_words_tick_it() {
    let words = "Turn the flag on in the test shop, then look at two carts that hold a voucher";
    let on = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = std::rc::Rc::clone(&on);
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, |ctx| {
        prw_ui::kit_harness::semibold_as_regular(ctx);
    })
    .with_size(vec2(200.0, 160.0))
    .build_ui(move |ui| {
        let mut ticked = seen.get();
        if controls::checkbox(ui, &mut ticked, words).changed() {
            seen.set(ticked);
        }
    });
    harness.run_steps(2);
    let shapes = harness.output().shapes.clone();
    let side = harness.ctx.global_style().spacing.icon_width;
    let mark = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if (rect.rect.width() - side).abs() < 1.0 => Some(rect.rect),
            _ => None,
        })
        .expect("the box");
    let first = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) => {
                assert!(text.galley.rows.len() > 1, "the words wrap");
                Some(text.galley.rows[0].rect().translate(text.pos.to_vec2()))
            }
            _ => None,
        })
        .expect("the words");
    let off = (mark.center().y - first.center().y).abs();
    assert!(off <= 2.0, "the box is {off} from the first line");

    let node = harness.get_by_role_and_label(egui::Role::CheckBox, words);
    let end = node.rect().right_bottom() - vec2(30.0, 6.0);
    harness.hover_at(end);
    harness.drag_at(end);
    harness.drop_at(end);
    harness.run_steps(2);
    assert!(on.get(), "a press on the last line ticks it");
}

fn striped_theme() -> &'static Palette {
    Scheme::ALL
        .iter()
        .map(|scheme| scheme.palette)
        .find(|p| p.shapes.picked_row == theme::PickedRow::Bar)
        .expect("a theme that marks a picked row with a bar")
}

fn brand_rects(harness: &Harness<'static, ()>, brand: Color32) -> Vec<egui::Rect> {
    let mut shapes = Vec::new();
    for clipped in &harness.output().shapes {
        collect_shapes(&clipped.shape, &mut shapes);
    }
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(one) if one.fill == brand => Some(one.rect),
            _ => None,
        })
        .collect()
}

#[test]
fn a_menu_row_is_as_wide_as_its_menu() {
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 220.0))
        .build_ui(|ui| {
            ui.set_width(200.0);
            controls::menu_item(ui, "Copy");
            controls::menu_item_checked(ui, "1 h", true);
        });
    harness.run_steps(2);
    for name in ["Copy", "1 h"] {
        let row = harness.get_by_role_and_label(Role::Button, name).rect();
        assert_eq!(row.width(), 200.0, "{name}");
    }
}

#[test]
fn a_dropdown_marks_its_chosen_row_at_the_left_edge_and_not_along_its_top() {
    let palette = striped_theme();
    let options = ["Full review", "Comments only"];
    let notes = ["reads all of it".to_string(), String::new()];
    for (shown, noted) in [("Full review", true), ("Comments only", false)] {
        let notes = notes.clone();
        let mut harness = prw_ui::kit_harness::builder(palette, |ctx| {
            egui_extras::install_image_loaders(ctx);
        })
        .with_size(vec2(320.0, 220.0))
        .build_ui(move |ui| {
            let _ = controls::dropdown_face(ui, "Review", shown, shown, &options, &notes);
        });
        harness.run_steps(3);
        harness
            .get_by_role_and_label(Role::ComboBox, "Review")
            .click();
        harness.run_steps(4);
        let row = harness.get_by_role_and_label(Role::Button, shown).rect();
        let other = harness
            .get_by_role_and_label(Role::Button, options[usize::from(noted)])
            .rect();
        assert_eq!(row.width(), other.width(), "the rows are equally wide");
        let bar = egui::Rect::from_min_size(row.min, vec2(theme::PICKED_BAR, row.height()));
        assert_eq!(brand_rects(&harness, palette.brand), [bar], "{shown}");
    }
}

#[test]
fn a_toggle_face_on_the_bar_is_as_wide_open_as_closed() {
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 220.0))
        .build_ui_state(
            |ui, wanted: &mut f32| {
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                let t = theme::tokens(ui.ctx());
                let words =
                    prw_ui::parts::text_width(ui.ctx(), "Every", theme::regular(theme::BODY));
                *wanted = words + controls::toggle_face_around(ui);
                for open in [false, true] {
                    ui.add(controls::toggle_face("Every", open, t));
                }
            },
            0.0,
        );
    harness.run_steps(2);
    let widths: Vec<f32> = harness
        .query_all_by_label("Every")
        .map(|node| node.rect().width())
        .collect();
    assert_eq!(widths.len(), 2);
    for width in widths {
        assert!((width - harness.state()).abs() < 0.1, "{width}");
    }
}

fn two_rows(palette: &'static Palette) -> Harness<'static, ()> {
    let mut harness = prw_ui::kit_harness::builder(palette, |ctx| {
        egui_extras::install_image_loaders(ctx);
    })
    .with_size(vec2(320.0, 220.0))
    .build_ui(|ui| {
        ui.set_width(200.0);
        controls::menu_item_checked(ui, "1 h", true);
        controls::menu_item_checked(ui, "5 min", false);
    });
    harness.run_steps(2);
    harness
}

fn edged_rows(harness: &Harness<'static, ()>, palette: &Palette) -> Vec<egui::Rect> {
    let mut shapes = Vec::new();
    for clipped in &harness.output().shapes {
        collect_shapes(&clipped.shape, &mut shapes);
    }
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(one) if one.stroke == Stroke::new(theme::KIT_STROKE, palette.muted) => {
                Some(one.rect)
            }
            _ => None,
        })
        .collect()
}

fn menu_row(harness: &Harness<'static, ()>, name: &str) -> egui::Rect {
    harness.get_by_role_and_label(Role::Button, name).rect()
}

#[test]
fn the_chosen_menu_row_has_an_edge_only_while_the_keyboard_is_on_it() {
    for palette in [&SPRING_NIGHT, striped_theme()] {
        let mut harness = two_rows(palette);
        assert_eq!(edged_rows(&harness, palette), [], "at rest");
        harness.key_press(egui::Key::Tab);
        harness.run_steps(2);
        let chosen = harness.get_by_role_and_label(Role::Button, "1 h");
        assert!(chosen.is_focused());
        let row = menu_row(&harness, "1 h");
        assert_eq!(edged_rows(&harness, palette), [row], "Tab is on it");
        harness.key_press(egui::Key::Tab);
        harness.run_steps(2);
        assert_eq!(edged_rows(&harness, palette), [], "Tab went on");
    }
}

#[test]
fn the_chosen_menu_row_has_an_edge_only_while_the_pointer_is_on_it() {
    for palette in [&SPRING_NIGHT, striped_theme()] {
        let mut harness = two_rows(palette);
        let (chosen, other) = (menu_row(&harness, "1 h"), menu_row(&harness, "5 min"));
        harness.hover_at(chosen.center());
        harness.run_steps(2);
        assert_eq!(edged_rows(&harness, palette), [chosen]);
        harness.hover_at(other.center());
        harness.run_steps(2);
        assert_eq!(edged_rows(&harness, palette), []);
    }
}

#[test]
fn the_words_of_a_menu_row_start_one_pad_from_its_left_edge() {
    let harness = two_rows(&SPRING_NIGHT);
    let mut shapes = Vec::new();
    for clipped in &harness.output().shapes {
        collect_shapes(&clipped.shape, &mut shapes);
    }
    for name in ["1 h", "5 min"] {
        let words = shapes.iter().find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == name => Some(text.pos.x),
            _ => None,
        });
        assert_eq!(words, Some(menu_row(&harness, name).left() + theme::PAD));
    }
}

#[test]
fn a_text_field_centres_its_text_hint_and_cursor_in_every_theme() {
    for scheme in Scheme::ALL {
        let palette = scheme.palette;
        let mut harness = prw_ui::kit_harness::builder(palette, move |ctx| {
            theme::install(ctx, palette);
            egui_extras::install_image_loaders(ctx);
        })
        .with_size(vec2(320.0, 140.0))
        .build_ui(|ui| {
            let mut value = "08:00".to_string();
            let res = ui.add(controls::field(&mut value).desired_width(120.0));
            res.widget_info(|| egui::WidgetInfo::labeled(Role::TextInput, true, "Value field"));
            let mut hint_only = String::new();
            let res = ui.add(
                controls::field(&mut hint_only)
                    .hint_text("19:00")
                    .desired_width(120.0),
            );
            res.widget_info(|| egui::WidgetInfo::labeled(Role::TextInput, true, "Hint field"));
            let mut empty = String::new();
            let res = ui.add(controls::field(&mut empty).desired_width(120.0));
            res.widget_info(|| egui::WidgetInfo::labeled(Role::TextInput, true, "Cursor field"));
            res.request_focus();
        });
        harness.run_steps(3);
        let mut shapes = Vec::new();
        for clipped in &harness.output().shapes {
            collect_shapes(&clipped.shape, &mut shapes);
        }
        let value_rect = harness
            .get_by_role_and_label(Role::TextInput, "Value field")
            .rect();
        let value_text = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(text)
                    if text.galley.text() == "08:00"
                        && value_rect
                            .expand(4.0)
                            .contains(text.visual_bounding_rect().center()) =>
                {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("value text is painted");
        let value_offset = value_text.center().y - value_rect.center().y;
        assert!(
            value_offset.abs() <= 0.5,
            "{scheme:?}: value text center {} vs field center {} (offset {value_offset:.2} px)",
            value_text.center().y,
            value_rect.center().y
        );

        let hint_rect = harness
            .get_by_role_and_label(Role::TextInput, "Hint field")
            .rect();
        let hint_text = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(text)
                    if text.galley.text() == "19:00"
                        && hint_rect
                            .expand(4.0)
                            .contains(text.visual_bounding_rect().center()) =>
                {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("hint text is painted");
        let hint_offset = hint_text.center().y - hint_rect.center().y;
        assert!(
            hint_offset.abs() <= 0.5,
            "{scheme:?}: hint text center {} vs field center {} (offset {hint_offset:.2} px)",
            hint_text.center().y,
            hint_rect.center().y
        );

        let cursor_rect = harness
            .get_by_role_and_label(Role::TextInput, "Cursor field")
            .rect();
        let cursor_y = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::LineSegment { points, .. }
                    if cursor_rect.contains(points[0])
                        && cursor_rect.contains(points[1])
                        && (points[0].x - points[1].x).abs() < 1.0
                        && (points[0].y - points[1].y).abs() > 4.0 =>
                {
                    Some(points[0].y.midpoint(points[1].y))
                }
                Shape::Rect(rect)
                    if cursor_rect.contains_rect(rect.rect)
                        && rect.rect.width() <= 3.0
                        && rect.rect.height() > 4.0 =>
                {
                    Some(rect.rect.center().y)
                }
                _ => None,
            })
            .expect("cursor is painted in focused empty field");
        let cursor_offset = cursor_y - cursor_rect.center().y;
        assert!(
            cursor_offset.abs() <= 0.5,
            "{scheme:?}: cursor center {cursor_y} vs field center {} (offset {cursor_offset:.2} px)",
            cursor_rect.center().y
        );
    }
}

#[test]
fn main_button_paints_main_ink_focus_ring_and_dark_chrome_border() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let mut harness = prw_ui::kit_harness::builder(p, move |ctx| {
            ctx.set_fonts(prw_ui::fonts::SystemFont::definitions().clone());
            theme::install(ctx, p);
            egui_extras::install_image_loaders(ctx);
        })
        .with_size(vec2(260.0, 120.0))
        .build_ui(|ui| {
            let res = widgets::main_button(ui, "Check now");
            res.request_focus();
        });
        harness.key_press(egui::Key::Tab);
        harness.run_steps(2);
        let mut shapes = Vec::new();
        for clipped in &harness.output().shapes {
            collect_shapes(&clipped.shape, &mut shapes);
        }
        let has_focus = shapes.iter().any(|shape| match shape {
            Shape::Rect(rect) => {
                rect.fill == Color32::TRANSPARENT
                    && rect.stroke == Stroke::new(theme::KIT_STROKE, p.main_ink)
            }
            _ => false,
        });
        assert!(
            has_focus,
            "{}: focused main_button must paint focus ring in main_ink",
            scheme.name
        );
    }
    let ocean = Scheme::pick("oceanbreezelight", false).palette;
    let shapes = render_on_panel(ocean, |ui| {
        let _ = widgets::main_button(ui, "Check now");
    });
    let has_chrome_edge = shapes.iter().any(|shape| match shape {
        Shape::Rect(rect) => {
            rect.fill == ocean.main_fill
                && rect.stroke == Stroke::new(theme::KIT_STROKE, ocean.on_chrome)
        }
        _ => false,
    });
    assert!(
        has_chrome_edge,
        "Ocean Breeze Light main_button must paint on_chrome border"
    );
}

#[test]
fn danger_button_pill_face_and_green_face_use_expected_borders() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let danger = render_on_panel(p, |ui| {
            let _ = controls::danger_button(ui, None, "Stop");
        });
        assert!(
            danger.iter().any(|shape| match shape {
                Shape::Rect(rect) => {
                    rect.fill == p.power_fill
                        && rect.stroke == Stroke::new(theme::KIT_STROKE, p.power_edge)
                }
                _ => false,
            }),
            "{}: danger_button must use power_fill and power_edge",
            scheme.name
        );
        let pill = render_on_panel(p, |ui| {
            let t = theme::tokens(ui.ctx());
            let _ = ui.add(controls::pill_face("Filter", false, t));
        });
        assert!(
            pill.iter().any(|shape| match shape {
                Shape::Rect(rect) => {
                    rect.stroke == Stroke::new(theme::KIT_STROKE, p.raised_edge)
                }
                _ => false,
            }),
            "{}: pill_face must use raised_edge stroke",
            scheme.name
        );
        let green = render_on_panel(p, |ui| {
            let t = theme::tokens(ui.ctx());
            let _ = ui.add(controls::green_face("Power on", t));
        });
        assert!(
            green.iter().any(|shape| match shape {
                Shape::Rect(rect) => {
                    rect.fill == p.green_wash
                        && rect.stroke == Stroke::new(theme::KIT_STROKE, p.brand_edge)
                }
                _ => false,
            }),
            "{}: green_face must use brand_edge stroke",
            scheme.name
        );
    }
}

#[test]
fn gate_numeric_uses_raised_edge_at_rest_and_focus_when_focused() {
    use prw_ui::gatecontrols::{GateControls, GateSpec, GateUnit};

    let spec = |read_only: bool| GateSpec {
        key: "ahead",
        line_key: None,
        value: 5.0,
        lo: 0.0,
        hi: 20.0,
        step: 1.0,
        unit: GateUnit::Pct,
        label: "Ahead at most",
        hover: "",
        note: "".into(),
        then: None,
        bad: None,
        read_only,
        amber: false,
    };
    let p = Scheme::pick("spring", false).palette;
    for read_only in [false, true] {
        let shapes = render_on_panel(p, move |ui| {
            let _ = GateControls::numeric(ui, &spec(read_only));
        });
        assert!(
            shapes.iter().any(|shape| match shape {
                Shape::Rect(rect) => {
                    rect.fill == p.raised
                        && rect.stroke == Stroke::new(theme::KIT_STROKE, p.raised_edge)
                }
                _ => false,
            }),
            "read_only={read_only}: resting border must use raised_edge"
        );
        if !read_only {
            assert!(
                shapes.iter().any(|shape| match shape {
                    Shape::LineSegment { stroke, .. } => {
                        *stroke == Stroke::new(theme::KIT_STROKE, p.edge)
                    }
                    _ => false,
                }),
                "stepper divider must use solid edge stroke"
            );
        }
    }
    let mut harness = prw_ui::kit_harness::builder(p, prw_ui::kit_harness::semibold_as_regular)
        .with_size(vec2(260.0, 90.0))
        .build_ui(move |ui| {
            let _ = GateControls::numeric(ui, &spec(false));
        });
    harness.run_steps(2);
    harness
        .get_by_role_and_label(Role::SpinButton, "Ahead at most")
        .focus();
    harness.run_steps(2);
    let mut shapes = Vec::new();
    for clipped in &harness.output().shapes {
        collect_shapes(&clipped.shape, &mut shapes);
    }
    assert!(
        shapes.iter().any(|shape| match shape {
            Shape::Rect(rect) => {
                rect.fill == p.bg && rect.stroke == Stroke::new(theme::KIT_STROKE, p.focus)
            }
            _ => false,
        }),
        "focused GateControls::numeric must use t.focus border"
    );
}

#[test]
fn draft_row_uses_card_pad_and_hair_stroke() {
    use prw_ui::draftrow::DraftRow;

    let p = Scheme::pick("spring", false).palette;
    let shapes = render_on_panel(p, |ui| {
        let _ = DraftRow::Open {
            heading: "Create in Jira",
            place: "Task",
            title: "Retry failed upload",
            answers: "",
            needs: "",
            refusal: "",
            press: "Create it",
            busy: false,
            presses: false,
        }
        .show(ui);
    });
    let frame = shapes
        .iter()
        .find_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill == p.raised => Some(rect.clone()),
            _ => None,
        })
        .expect("DraftRow frame");
    assert_eq!(frame.stroke, Stroke::new(theme::KIT_STROKE, p.hair));
    let heading = shapes
        .iter()
        .find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == "Create in Jira" => Some(text.pos),
            _ => None,
        })
        .expect("DraftRow heading");
    let title = shapes
        .iter()
        .find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == "Retry failed upload" => {
                Some(text.pos.y + text.galley.size().y)
            }
            _ => None,
        })
        .expect("DraftRow title");
    assert!(
        (heading.x - frame.rect.left() - f32::from(theme::CARD_PAD_X)).abs() <= 1.0,
        "horizontal padding must match CARD_PAD_X"
    );
    assert!(
        (frame.rect.bottom() - title - f32::from(theme::CARD_PAD_Y)).abs() <= 1.5,
        "vertical padding must match CARD_PAD_Y"
    );
}

#[test]
fn hovered_pill_link_keeps_wash_and_paints_mark_stroke() {
    let p = Scheme::pick("spring", false).palette;
    let shapes = render_on_panel(p, |ui| {
        theme::with_forced_hover(ui, |ui| {
            let _ = prw_ui::parts::pill_link(ui, "Checks", Tone::Blue, false);
        });
    });
    assert!(
        shapes.iter().any(|shape| match shape {
            Shape::Rect(rect) => {
                rect.fill == p.pill_ground(p.blue, theme::PILL_HOVER_WASH)
                    && rect.stroke == Stroke::new(theme::KIT_STROKE, p.mark(p.blue))
            }
            _ => false,
        }),
        "hovered pill_link must keep PILL_HOVER_WASH fill and paint mark stroke"
    );
}

#[test]
fn custom_widgets_report_switch_role_and_paint_focus_rings_and_accessible_info_icon() {
    let p = &theme::SPRING_NIGHT;
    let mut on = false;
    let mut focus_target = 0usize;
    let mut harness = prw_ui::kit_harness::builder(p, set_up)
        .with_size(vec2(420.0, 220.0))
        .build_ui(move |ui| {
            let sw = prw_ui::widgets::switch(ui, &mut on, "Auto review");
            let lk = prw_ui::widgets::link(ui, "Open link", false);
            let ib = prw_ui::widgets::icon_button(ui, prw_ui::icons::Icon::Plus, "Add item", false);
            prw_ui::controls::info_icon(ui, "Interval", "How often PR Watch checks.");
            if focus_target == 0 {
                sw.request_focus();
                focus_target = 1;
            }
            let _ = (lk, ib);
        });
    harness.key_press(egui::Key::Tab);
    harness.run_steps(3);

    harness.get_by_role_and_label(egui::Role::Switch, "Auto review");
    let info = harness.get_by_role_and_label(egui::Role::Button, "More about Interval");
    assert_eq!(
        info.accesskit_node().description().as_deref(),
        Some("How often PR Watch checks.")
    );
    let has_focus_ring = harness.output().shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            Shape::Rect(rect) if rect.fill == Color32::TRANSPARENT && rect.stroke.color == p.focus
        )
    });
    assert!(
        has_focus_ring,
        "focused widgets::switch must paint Palette.focus ring"
    );

    info.focus();
    harness.run_steps(3);
    harness.get_by_label("How often PR Watch checks.");
}

#[test]
fn system_font_definitions_register_system_and_semibold_families() {
    let defs = prw_ui::fonts::SystemFont::definitions();
    let regular = defs
        .families
        .get(&egui::FontFamily::Proportional)
        .expect("proportional family");
    let semibold = defs
        .families
        .get(&egui::FontFamily::Name(theme::SEMIBOLD.into()))
        .expect("semibold family");
    assert_ne!(regular.len(), 0);
    assert_ne!(semibold.len(), 0);
}
