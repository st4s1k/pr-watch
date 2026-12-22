use eframe::egui::{Color32, Shape};
use prw_dev::prioritypill::PriorityPill;
use prw_dev::reader::items::Priority;
use prw_ui::theme::{contrast, over};
use prw_ui::themes::Scheme;

fn faces(shape: &Shape, wash: &mut Vec<Color32>, ink: &mut Vec<Color32>) {
    match shape {
        Shape::Rect(r) => wash.push(r.fill),
        Shape::Text(t) => ink.push(t.galley.rows[0].visuals.mesh.vertices[0].color),
        Shape::Vec(all) => all.iter().for_each(|s| faces(s, wash, ink)),
        _ => {}
    }
}

#[test]
fn every_priority_can_be_read_in_every_theme() {
    for scheme in Scheme::ALL {
        for level in Priority::ALL {
            let mut h = egui_kittest::Harness::builder()
                .allow_missing_glyphs()
                .build_ui(move |ui| {
                    prw_ui::theme::install(ui.ctx(), scheme.palette);
                    prw_dev::fonts::Fonts::install(ui.ctx());
                    PriorityPill(level).show(ui);
                });
            h.run_steps(3);
            let (mut wash, mut ink) = (vec![], vec![]);
            for clipped in &h.output().shapes {
                faces(&clipped.shape, &mut wash, &mut ink);
            }
            let ground = over(*wash.last().unwrap(), scheme.palette.panel);
            let seen = contrast(over(ink[0], ground), ground);
            assert!(
                seen >= 4.5,
                "{} reads {seen:.2}:1 in {}",
                level.label(),
                scheme.id
            );
        }
    }
}
