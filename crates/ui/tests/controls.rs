use egui::{accesskit::Toggled, vec2, Context, Role, Shape};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::controls;
use prw_ui::theme::{self, SPRING_NIGHT};
use prw_ui::widgets;

fn set_up(ctx: &Context) {
    theme::install(ctx, &SPRING_NIGHT);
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
    let mut harness = Harness::builder()
        .with_size(vec2(320.0, 220.0))
        .with_context_setup(set_up)
        .build_ui(move |ui| {
            let t = theme::tokens(ui.ctx());
            ui.scope(|ui| {
                if fallback {
                    ui.visuals_mut().override_text_color = Some(t.muted);
                }
                let _ =
                    controls::pick_face(ui, "Review", shown, face, &options, |ui, rect, open| {
                        widgets::caret(ui, rect.center(), open);
                    });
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
    assert!(
        harness
            .query_all_by_role_and_label(Role::Button, "Only when you ask")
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
