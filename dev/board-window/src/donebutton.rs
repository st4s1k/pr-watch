use crate::lanehead::LaneHead;
use crate::read::Lane;
use crate::theme::{regular, semibold, Tone, BODY, RED, TEXT3};
use crate::widths::Widths;
use eframe::egui::{self, Popup, PopupCloseBehavior, RichText, Ui};
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub struct Row {
    pub lane: &'static str,
    pub done: Option<usize>,
    pub since: String,
}

pub fn since(mark: Option<&str>, today: &str) -> String {
    match mark {
        None => "never marked".into(),
        Some(m) if m.starts_with(today) => format!("since {}", m.get(11..).unwrap_or(m)),
        Some(m) => format!("since {}", m.get(5..).unwrap_or(m)),
    }
}

pub fn rows(r: &Value, lanes: &[Lane], today: &str) -> Vec<Row> {
    lanes
        .iter()
        .map(|l| Row {
            lane: l.name,
            done: l.done.as_ref().ok().map(Vec::len),
            since: since(r["doneMarks"][l.key].as_str(), today),
        })
        .collect()
}

fn figure(done: Option<usize>) -> (String, egui::Color32) {
    match done {
        Some(0) => ("0".into(), TEXT3),
        Some(n) => (n.to_string(), Tone::Good.colour()),
        None => ("?".into(), RED),
    }
}

pub fn width(ui: &Ui, b: &crate::Board) -> f32 {
    let total = LaneHead::done_total(&crate::read::lanes(&b.read));
    let n = total.map_or("?".to_string(), |n| n.to_string());
    Widths::text(ui.ctx(), "Done", regular(BODY))
        + Widths::text(ui.ctx(), &n, semibold(BODY))
        + 3.0 * ui.spacing().button_padding.x
}

pub fn show(ui: &mut Ui, b: &crate::Board) {
    let lanes = crate::read::lanes(&b.read);
    let (n, colour) = figure(LaneHead::done_total(&lanes));
    let mut atoms = egui::Atoms::new(
        RichText::new("Done")
            .font(regular(BODY))
            .color(crate::theme::TEXT2),
    );
    atoms.push_right(RichText::new(n).font(semibold(BODY)).color(colour));
    let r = ui.add(prw_ui::controls::button(atoms).frame_when_inactive(false));
    Popup::from_toggle_button_response(&r)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .gap(3.0)
        .frame(egui::Frame::popup(&ui.ctx().global_style()).inner_margin(8))
        .show(|ui| {
            ui.set_max_width(420.0);
            let today = jiff::Zoned::now().strftime("%Y-%m-%d").to_string();
            egui::Grid::new("done-total")
                .striped(true)
                .num_columns(3)
                .show(ui, |ui| {
                    for row in rows(&b.read, &lanes, &today) {
                        let (n, colour) = figure(row.done);
                        ui.label(RichText::new(row.lane).font(regular(BODY)));
                        ui.label(
                            RichText::new(format!("{n} done"))
                                .font(semibold(BODY))
                                .color(colour),
                        );
                        ui.label(RichText::new(row.since).font(regular(BODY)).color(TEXT3));
                        ui.end_row();
                    }
                });
        });
}
