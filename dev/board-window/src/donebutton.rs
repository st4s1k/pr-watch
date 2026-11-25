// "Done N" in the header bar, between Status and the week (the maintainer, 2026-11-13: top bar button, 13 pt green, since
// Mark all seen, read only). N is the lanes' done added up (lanehead.rs owns that sum). A click lists each lane: its
// done and when its Mark all seen was last pressed. The popup only reads; each lane keeps its own Mark all seen.
use crate::lanehead::LaneHead;
use crate::read::Lane;
use crate::theme::{regular, semibold, Tone, BODY, RED, TEXT3};
use crate::widths::Widths;
use eframe::egui::{self, Popup, PopupCloseBehavior, RichText, Ui};
use serde_json::Value;

/// One popup row: the lane's name, its done (`None`: not read) and the words of its mark
#[derive(Debug, PartialEq)]
pub struct Row {
    pub lane: &'static str,
    pub done: Option<usize>,
    pub since: String,
}

/// A mark ("2026-11-19 14:05") in words: today shows only its time, another day its day and time, none "never marked"
pub fn since(mark: Option<&str>, today: &str) -> String {
    match mark {
        None => "never marked".into(),
        Some(m) if m.starts_with(today) => format!("since {}", m.get(11..).unwrap_or(m)),
        Some(m) => format!("since {}", m.get(5..).unwrap_or(m)),
    }
}

/// The rows, one per lane in the board's order; `today` as "2026-11-19"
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

/// The room the button takes, for the header's fit
pub fn width(ui: &Ui, b: &crate::Board) -> f32 {
    let total = LaneHead::done_total(&crate::read::lanes(&b.read));
    let n = total.map_or("?".to_string(), |n| n.to_string());
    Widths::text(ui.ctx(), "Done", regular(BODY))
        + Widths::text(ui.ctx(), &n, semibold(BODY))
        + 3.0 * ui.spacing().button_padding.x
}

/// The button, drawn inside the header's right-to-left layout
pub fn show(ui: &mut Ui, b: &crate::Board) {
    let lanes = crate::read::lanes(&b.read);
    let (n, colour) = figure(LaneHead::done_total(&lanes));
    let mut atoms = egui::Atoms::new(
        RichText::new("Done")
            .font(regular(BODY))
            .color(crate::theme::TEXT2),
    );
    atoms.push_right(RichText::new(n).font(semibold(BODY)).color(colour));
    let r = ui.add(egui::Button::new(atoms).frame_when_inactive(false));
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
