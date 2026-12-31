use egui::{
    epaint::Shape, vec2, Color32, Context, Event, Id, Key, Modifiers, Role, Sense, Stroke,
    ViewportId,
};
use egui_kittest::kittest::Queryable;
use prw_ui::controls;
use prw_ui::gatecontrols::{GateControls, GateSpec, GateUnit};
use prw_ui::icons::Icon;
use prw_ui::stripebutton::{StripeButton, StripeColours};
use prw_ui::tabs::{TabMark, TabStrip};
use prw_ui::theme::{self, Palette, SPRING_NIGHT};
use prw_ui::themes::Scheme;
use prw_ui::widgets;
use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
    egui_extras::install_image_loaders(ctx);
}

fn collect_shapes<'a>(shape: &'a Shape, out: &mut Vec<&'a Shape>) {
    match shape {
        Shape::Vec(many) => {
            for one in many {
                collect_shapes(one, out);
            }
        }
        other => out.push(other),
    }
}

fn all_shapes(harness: &egui_kittest::Harness<'_, ()>) -> Vec<Shape> {
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        let mut flat = Vec::new();
        collect_shapes(&clipped.shape, &mut flat);
        out.extend(flat.into_iter().cloned());
    }
    out
}

fn has_focus_ring(shapes: &[Shape], focus_color: Color32) -> bool {
    shapes.iter().any(|shape| match shape {
        Shape::Rect(rect) => {
            rect.fill == Color32::TRANSPARENT
                && rect.stroke == Stroke::new(theme::KIT_STROKE, focus_color)
        }
        _ => false,
    })
}

fn has_menu_focus_edge(shapes: &[Shape], edge_color: Color32) -> bool {
    shapes.iter().any(|shape| match shape {
        Shape::Rect(rect) => rect.stroke == Stroke::new(theme::KIT_STROKE, edge_color),
        _ => false,
    })
}

fn set_viewport_focused(harness: &mut egui_kittest::Harness<'_, ()>, focused: Option<bool>) {
    harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .focused = focused;
}

fn press_key(harness: &mut egui_kittest::Harness<'_, ()>, key: Key, modifiers: Modifiers) {
    harness.input_mut().events.push(Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
    harness.run_steps(2);
}

fn click_at(harness: &mut egui_kittest::Harness<'_, ()>, pos: egui::Pos2) {
    harness.input_mut().events.push(Event::PointerMoved(pos));
    harness.input_mut().events.push(Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    harness.input_mut().events.push(Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(2);
}

#[test]
fn pointer_click_suppresses_focus_ring_and_keyboard_nav_shows_it() {
    let add_id: Rc<Cell<Option<Id>>> = Rc::new(Cell::new(None));
    let row_id: Rc<Cell<Option<Id>>> = Rc::new(Cell::new(None));
    let add_id_set = Rc::clone(&add_id);
    let row_id_set = Rc::clone(&row_id);
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(360.0, 200.0))
        .build_ui(move |ui| {
            let add_res = widgets::icon_button(ui, Icon::Plus, "Add item", false);
            add_id_set.set(Some(add_res.id));
            let tabs = vec![
                ("First tab".to_string(), TabMark::None),
                ("Second tab".to_string(), TabMark::None),
            ];
            let _ = (TabStrip {
                tabs: &tabs,
                picked: 0,
                dot: None,
            })
            .show(ui);
            let row_res = controls::menu_item_checked(ui, "Picked row", true);
            row_id_set.set(Some(row_res.id));
        });
    harness.run_steps(2);

    let add_rect = harness
        .get_by_role_and_label(Role::Button, "Add item")
        .rect();
    click_at(&mut harness, add_rect.center());
    let add = add_id.get().expect("add button id");
    harness.ctx.memory_mut(|m| m.request_focus(add));
    harness.run_steps(2);
    assert!(
        !has_focus_ring(&all_shapes(&harness), SPRING_NIGHT.focus),
        "pointer click must suppress focus ring on button even while focused"
    );

    press_key(&mut harness, Key::K, Modifiers::COMMAND);
    assert!(
        !has_focus_ring(&all_shapes(&harness), SPRING_NIGHT.focus),
        "Cmd-modified shortcut must not trigger keyboard focus mode"
    );

    press_key(&mut harness, Key::Tab, Modifiers::COMMAND);
    assert!(
        !has_focus_ring(&all_shapes(&harness), SPRING_NIGHT.focus),
        "Cmd+Tab must not trigger keyboard focus mode"
    );

    press_key(&mut harness, Key::Tab, Modifiers::NONE);
    assert!(
        has_focus_ring(&all_shapes(&harness), SPRING_NIGHT.focus),
        "unmodified Tab must show focus ring"
    );

    let tab_rect = harness
        .get_by_role_and_label(Role::Button, "First tab")
        .rect();
    click_at(&mut harness, tab_rect.center());
    harness
        .get_by_role_and_label(Role::Button, "First tab")
        .focus();
    harness.run_steps(2);
    assert!(
        !has_focus_ring(&all_shapes(&harness), SPRING_NIGHT.focus),
        "later pointer click must hide focus ring on tab"
    );

    press_key(&mut harness, Key::ArrowRight, Modifiers::NONE);
    assert!(
        widgets::focus_visible(&harness.ctx),
        "unmodified arrow key outside text editing must enable keyboard focus mode"
    );
    assert!(
        has_focus_ring(&all_shapes(&harness), SPRING_NIGHT.focus),
        "unmodified arrow key outside text editing must show focus ring"
    );

    set_viewport_focused(&mut harness, Some(false));
    harness.run_steps(2);
    assert!(
        !has_focus_ring(&all_shapes(&harness), SPRING_NIGHT.focus),
        "unfocused viewport must hide focus ring"
    );

    set_viewport_focused(&mut harness, Some(true));
    harness.run_steps(2);
    let row_rect = harness
        .get_by_role_and_label(Role::Button, "Picked row")
        .rect();
    click_at(&mut harness, row_rect.center());
    harness.hover_at(egui::pos2(350.0, 190.0));
    harness.run_steps(2);
    let row = row_id.get().expect("menu row id");
    harness.ctx.memory_mut(|m| m.request_focus(row));
    harness.run_steps(2);
    assert!(
        !has_menu_focus_edge(&all_shapes(&harness), SPRING_NIGHT.muted),
        "pointer click on menu row must suppress focus-lit edge"
    );

    press_key(&mut harness, Key::Tab, Modifiers::SHIFT);
    harness.ctx.memory_mut(|m| m.request_focus(row));
    harness.run_steps(2);
    assert!(
        has_menu_focus_edge(&all_shapes(&harness), SPRING_NIGHT.muted),
        "Shift+Tab must show focus-lit edge on menu row"
    );
}

#[test]
fn text_and_numeric_inputs_keep_focus_border_after_pointer_click() {
    let mut text = String::from("hello");
    let spec = GateSpec {
        key: "limit",
        line_key: None,
        value: 50.0,
        lo: 0.0,
        hi: 100.0,
        step: 5.0,
        unit: GateUnit::Pct,
        label: "Limit",
        hover: "",
        note: Cow::Borrowed(""),
        then: None,
        bad: None,
        read_only: false,
        amber: false,
    };
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(320.0, 160.0))
        .build_ui(move |ui| {
            let res = ui.add(controls::field(&mut text).desired_width(140.0));
            res.widget_info(|| egui::WidgetInfo::labeled(Role::TextInput, true, "Search field"));
            let _ = GateControls::numeric(ui, &spec);
        });
    harness.run_steps(2);

    let field_rect = harness
        .get_by_role_and_label(Role::TextInput, "Search field")
        .rect();
    click_at(&mut harness, field_rect.center());
    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Search field")
            .is_focused(),
        "clicked TextEdit must keep focus"
    );

    press_key(&mut harness, Key::ArrowLeft, Modifiers::NONE);
    assert!(
        !widgets::focus_visible(&harness.ctx),
        "arrow key while editing text must not enable keyboard focus mode"
    );

    let num_rect = harness
        .get_by_role_and_label(Role::SpinButton, "Limit")
        .rect();
    click_at(&mut harness, num_rect.center());
    let shapes = all_shapes(&harness);
    let numeric_has_focus_border = shapes.iter().any(|shape| match shape {
        Shape::Rect(rect) => {
            rect.stroke == Stroke::new(theme::KIT_STROKE, SPRING_NIGHT.focus)
                && rect.fill == SPRING_NIGHT.bg
        }
        _ => false,
    });
    assert!(
        numeric_has_focus_border,
        "clicked GateControls::numeric must keep t.focus border"
    );
}

fn render_inactive_sample(p: &'static Palette, focused: Option<bool>) -> (Vec<Shape>, egui::Rect) {
    let main_rect = Rc::new(Cell::new(egui::Rect::NOTHING));
    let main_rect_set = Rc::clone(&main_rect);
    let mut harness = prw_ui::kit_harness::builder(p, move |ctx| {
        ctx.set_fonts(prw_ui::fonts::SystemFont::definitions().clone());
        theme::install(ctx, p);
        egui_extras::install_image_loaders(ctx);
    })
    .with_size(vec2(380.0, 220.0))
    .build_ui(move |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(160.0, theme::ROW), Sense::hover());
        ui.painter()
            .add(widgets::picked_shape_in(ui, rect, theme::corner()));
        let _ = (StripeButton {
            icon: Icon::Comment,
            name: "Chat",
            label: Some("Chat"),
            width: 120.0,
            badge: None,
            mark: TabMark::None,
            colours: StripeColours::violet(p),
        })
        .show(ui, true, Sense::click());
        let tabs = vec![("Main".to_string(), TabMark::None)];
        let _ = (TabStrip {
            tabs: &tabs,
            picked: 0,
            dot: None,
        })
        .show(ui);
        let main_res = widgets::main_button(ui, "Check now");
        main_rect_set.set(main_res.rect);
    });
    set_viewport_focused(&mut harness, focused);
    harness.run_steps(2);
    (all_shapes(&harness), main_rect.get())
}

#[test]
fn unfocused_viewport_dims_accents_with_contrast_across_all_themes() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let (active_none, main_none) = render_inactive_sample(p, None);
        let (active_true, main_true) = render_inactive_sample(p, Some(true));
        let (inactive, main_inactive) = render_inactive_sample(p, Some(false));

        let has_fill = |shapes: &[Shape], color: Color32| {
            shapes
                .iter()
                .any(|s| matches!(s, Shape::Rect(r) if r.fill == color))
        };
        let has_fill_at = |shapes: &[Shape], rect: egui::Rect, color: Color32| {
            shapes
                .iter()
                .any(|s| matches!(s, Shape::Rect(r) if r.rect == rect && r.fill == color))
        };

        assert!(
            has_fill_at(&active_none, main_none, p.main_fill),
            "{}: focused=None must keep main_fill",
            scheme.name
        );
        assert!(
            has_fill_at(&active_true, main_true, p.main_fill),
            "{}: focused=Some(true) must keep main_fill",
            scheme.name
        );
        assert!(
            !has_fill_at(&inactive, main_inactive, p.main_fill),
            "{}: focused=Some(false) must dim main_fill",
            scheme.name
        );
        assert!(
            has_fill_at(&inactive, main_inactive, p.inactive_main_fill()),
            "{}: focused=Some(false) must paint inactive_main_fill",
            scheme.name
        );
        assert!(
            has_fill(&inactive, p.inactive_selected()),
            "{}: focused=Some(false) must paint inactive_selected",
            scheme.name
        );
        assert!(
            has_fill(&inactive, p.inactive_picked()),
            "{}: focused=Some(false) must paint inactive_picked",
            scheme.name
        );

        let inactive_sel = p.inactive_selected();
        assert_ne!(
            inactive_sel, p.bg,
            "{}: inactive_selected must stay distinct from bg",
            scheme.name
        );
        assert_ne!(
            inactive_sel, p.selected,
            "{}: inactive_selected must differ from active selected",
            scheme.name
        );
        assert!(
            theme::contrast(p.text, inactive_sel) >= 4.5,
            "{}: text on inactive_selected contrast {:.2} < 4.5",
            scheme.name,
            theme::contrast(p.text, inactive_sel)
        );
        assert!(
            theme::contrast(p.text, p.inactive_picked()) >= 4.5,
            "{}: text on inactive_picked contrast {:.2} < 4.5",
            scheme.name,
            theme::contrast(p.text, p.inactive_picked())
        );
        let main_fill = p.inactive_main_fill();
        let main_ink = p.inactive_main_ink();
        assert!(
            theme::contrast(main_ink, main_fill) >= 4.5,
            "{}: inactive_main_ink on inactive_main_fill contrast {:.2} < 4.5",
            scheme.name,
            theme::contrast(main_ink, main_fill)
        );
        assert!(
            theme::contrast(main_fill, p.bg) >= 3.0,
            "{}: inactive_main_fill on bg contrast {:.2} < 3.0",
            scheme.name,
            theme::contrast(main_fill, p.bg)
        );
        assert!(
            theme::contrast(p.inactive_brand(), p.bg) >= 3.0,
            "{}: inactive_brand on bg contrast {:.2} < 3.0",
            scheme.name,
            theme::contrast(p.inactive_brand(), p.bg)
        );
    }
}
