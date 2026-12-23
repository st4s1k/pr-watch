use egui::vec2;
use prw_ui::theme::{self, SPRING_NIGHT};
use prw_ui::wholefacts::WholeFacts;

#[test]
fn whole_facts_glues_fitting_facts_and_leaves_oversized_fact_breakable() {
    let mut got = (String::new(), String::new());
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, |_| {})
        .with_size(vec2(400.0, 120.0))
        .build_ui(|ui| {
            let font = theme::regular(theme::BODY);
            got.0 = WholeFacts::of(ui, "set by you, 11:40 · idle since 01:12", 400.0, &font);
            got.1 = WholeFacts::of(
                ui,
                "a very long single fact that cannot fit · short",
                80.0,
                &font,
            );
        });
    harness.run_steps(2);
    drop(harness);
    assert_eq!(
        got.0,
        "set\u{00A0}by\u{00A0}you,\u{00A0}11:40\u{00A0}· idle\u{00A0}since\u{00A0}01:12"
    );
    assert!(
        got.1
            .starts_with("a very long single fact that cannot fit\u{00A0}· short"),
        "oversized fact keeps normal spaces, got {:?}",
        got.1
    );
}
