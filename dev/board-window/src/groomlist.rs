// The Groom row of "Waiting on the side": the groom's asks counted by item, and the list the row opens, one line per
// item: its title, then its reasons (the asks' own words, each once, in one line). The check's words are plain
// (cmds/groomcheck/checks.rs); a model-written ask brings its own.
use crate::cards::chevron;
use crate::controls::{action, button_face, Kind};
use crate::icons::Icon;
use crate::parts::{cut, fill};
use crate::reader::groomclock::GroomClock;
use crate::reader::waiting::Ask;
use crate::run::cmd;
use crate::tips::tip;
use crate::widths::width;
use crate::theme::{regular, BODY, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{self, Align, Label, Layout, RichText, Sense, Ui};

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

/// The Groom row's end: the Run now button at the edge, the code check's clock left of it, and `left` (the count and the
/// fold) in what is left. Run starts the model sweep now (`groom-check start`); while a sweep's session lives it reads
/// "Running", greyed, and starts nothing
pub fn with_clock<R>(ui: &mut Ui, b: &mut Board, clock: &GroomClock, left: impl FnOnce(&mut Ui) -> R) -> R {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if clock.running {
            ui.add_enabled(false, button_face(Icon::Play, "Running", Kind::Plain)).on_disabled_hover_text(tip("Running", "groom"));
        } else {
            action(ui, b, Icon::Play, "Run now", "groom", Kind::Plain, cmd(&["groom-check", "start"]));
        }
        let line = ui.add(Label::new(RichText::new(&clock.line).font(regular(BODY)).color(TEXT3)).truncate());
        if !clock.tip.is_empty() {
            line.on_hover_text(&clock.tip);
        }
        ui.with_layout(Layout::left_to_right(Align::Center), left).inner
    })
    .inner
}

fn open_id() -> egui::Id {
    egui::Id::unique("groom-list-open")
}

/// The row's last cell: "· 3 items" and the fold after it (a click on either opens the list); true while it is open
pub fn cell(ui: &mut Ui, items: usize) -> bool {
    let open = ui.data(|d| d.get_temp::<bool>(open_id())).unwrap_or(false);
    let words = format!("· {items} item{}", if items == 1 { "" } else { "s" });
    let res = ui.add(Label::new(RichText::new(words).font(regular(BODY)).color(TEXT3)).sense(Sense::click()));
    let flip = chevron(ui, if open { 1.0 } else { 0.0 }, 12.0, "Groom") | res.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    ui.data_mut(|d| d.insert_temp(open_id(), open != flip));
    open != flip
}

/// The rows right under the Groom row, in its grid: a line per item, its title and then its reasons joined by "; "
pub fn rows(ui: &mut Ui, items: &[(&str, Vec<&str>)]) {
    // the titles' column: as wide as the longest title, up to a third of the window, so the reasons line up
    let widest = items.iter().map(|(t, _)| width(ui.ctx(), t, regular(BODY))).fold(0.0, f32::max);
    let col = widest.min(ui.ctx().content_rect().width() * 0.3) + 2.0;
    for (title, why) in items {
        ui.label("");
        ui.label("");
        ui.horizontal(|ui| {
            fill(ui);
            ui.add_space(16.0);
            ui.scope(|ui| {
                ui.set_width(col);
                cut(ui, title, regular(BODY), TEXT);
            });
            cut(ui, &why.join("; "), regular(BODY), TEXT2);
        });
        ui.end_row();
    }
}
