use prw_window::myprs::Card;
use prw_window::waitform::WaitForm;

fn form() -> WaitForm {
    WaitForm::new(&Card {
        key: "api#221".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(221),
        wait_ticket: "API-12".into(),
        ..Card::default()
    })
}

#[test]
fn set_waits_for_who_and_what() {
    let mut one = form();
    assert!(!one.filled());
    one.who = "Lena".into();
    assert!(!one.filled());
    one.what = "which orders count as gifts?".into();
    assert!(one.filled());
    one.who = "  ".into();
    assert!(!one.filled());
}

#[test]
fn wait_form_selected_radio_uses_brand_ink_in_spring() {
    use eframe::egui::{vec2, Role, Shape};
    use egui_kittest::kittest::Queryable;
    use prw_ui::themes::SPRING;

    let mut harness = prw_ui::kit_harness::builder(&SPRING, crate::common::setup)
        .with_size(vec2(520.0, 420.0))
        .build_ui_state(
            |ui, slot: &mut Option<WaitForm>| {
                let _ = WaitForm::show(ui.ctx(), slot);
            },
            Some(form()),
        );
    harness.run_steps(4);
    let selected = harness
        .get_by_role_and_label(Role::RadioButton, "This PR and the ones on it")
        .rect();
    let has_brand_dot = harness.output().shapes.iter().any(|clipped| {
        fn find_dot(shape: &Shape, area: eframe::egui::Rect, want: eframe::egui::Color32) -> bool {
            match shape {
                Shape::Vec(items) => items.iter().any(|item| find_dot(item, area, want)),
                Shape::Circle(circle) => circle.fill == want && area.contains(circle.center),
                _ => false,
            }
        }
        find_dot(&clipped.shape, selected, SPRING.brand_edge)
    });
    assert!(
        has_brand_dot,
        "selected WaitForm radio must paint Spring brand_edge ink"
    );
}
