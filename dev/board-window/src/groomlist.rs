// The Groom row of "Waiting on the side": the groom's asks counted by item, and the list the row opens, one line per
// item: its title, then its reasons (the asks' own words, each once, in one line). The check's words are plain
// (cmds/groomcheck/checks.rs); a model-written ask brings its own.
use crate::cards::chevron;
use crate::parts::{cut, fill, grid};
use crate::reader::waiting::Ask;
use crate::theme::{regular, BODY, TEXT, TEXT2, TEXT3};
use eframe::egui::{self, Label, RichText, Sense, Ui};

/// The asks by item, in the order the titles first come, each reason once
pub fn by_item(asks: &[Ask]) -> Vec<(&str, Vec<&str>)> {
    let mut out: Vec<(&str, Vec<&str>)> = vec![];
    for a in asks {
        let at = out.iter().position(|(t, _)| *t == a.title).unwrap_or_else(|| {
            out.push((a.title.as_str(), vec![]));
            out.len() - 1
        });
        if !out[at].1.contains(&a.why.as_str()) {
            out[at].1.push(a.why.as_str());
        }
    }
    out
}

fn open_id() -> egui::Id {
    egui::Id::unique("groom-list-open")
}

/// The row's last cell: the fold and "· 3 items" (a click on either opens the list); true while it is open
pub fn cell(ui: &mut Ui, items: usize) -> bool {
    let open = ui.data(|d| d.get_temp::<bool>(open_id())).unwrap_or(false);
    let words = format!("· {items} item{}", if items == 1 { "" } else { "s" });
    let mut flip = chevron(ui, if open { 1.0 } else { 0.0 }, 12.0, "Groom");
    let res = ui.add(Label::new(RichText::new(words).font(regular(BODY)).color(TEXT3)).sense(Sense::click()));
    flip |= res.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    ui.data_mut(|d| d.insert_temp(open_id(), open != flip));
    open != flip
}

/// The list under the row: a line per item, its title and then its reasons joined by "; "
pub fn list(ui: &mut Ui, items: &[(&str, Vec<&str>)]) {
    egui::Frame::new().inner_margin(egui::Margin { left: 16, ..Default::default() }).show(ui, |ui| {
        let half = ui.available_width() * 0.45;
        grid(ui, "groom-list", 2, |ui| {
            for (title, why) in items {
                ui.scope(|ui| {
                    ui.set_max_width(half);
                    cut(ui, title, regular(BODY), TEXT);
                });
                ui.horizontal(|ui| {
                    fill(ui);
                    cut(ui, &why.join("; "), regular(BODY), TEXT2);
                });
                ui.end_row();
            }
        });
    });
}
