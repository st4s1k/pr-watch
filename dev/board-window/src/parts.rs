// The small parts every card is made of, one look each: a pill; facts ("17 waiting", the number first); a callout; a
// status line; a figure's row; a quiet line; a striped grid of facts. Title rows, folds and the lines between sections
// are in cards.rs. The record of where each card was drawn is for the tests.
use crate::icons::Icon;
use crate::theme::{
    semibold, Tone, BODY, CONTROL_HIGH, PILL_CORNER, SMALL, TEXT, TEXT2, TEXT3,
};
use eframe::egui::{
    self, accesskit::Role, pos2, vec2, Color32, Id, Label, Margin, Rect, Response, RichText, Sense, Ui,
    WidgetInfo,
};

/// Where one card was drawn: its whole frame, and what its words took
#[derive(Clone, Debug)]
pub struct Drawn {
    pub key: String,
    pub frame: Rect,
    pub content: Rect,
}

fn record_id() -> Id {
    Id::unique("board-window-drawn")
}

/// Forgets the last frame's cards
pub fn start(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(record_id(), Vec::<Drawn>::new()));
    crate::pin::start(ctx);
}

/// The cards of the last frame, in the order drawn
pub fn drawn(ctx: &egui::Context) -> Vec<Drawn> {
    ctx.data(|d| d.get_temp::<Vec<Drawn>>(record_id()))
        .unwrap_or_default()
}

pub fn record(ui: &Ui, key: &str, frame: Rect, content: Rect) {
    let d = Drawn {
        key: key.into(),
        frame,
        content,
    };
    ui.ctx()
        .data_mut(|m| m.get_temp_mut_or_default::<Vec<Drawn>>(record_id()).push(d));
}

/// One fact: a number (or a short word) and what it counts, "17 waiting"; the number takes the tone
#[derive(Clone)]
pub struct Fact {
    pub value: String,
    pub what: String,
    pub tone: Tone,
}

pub fn fact(value: impl ToString, what: impl Into<String>, tone: Tone) -> Fact {
    Fact {
        value: value.to_string(),
        what: what.into(),
        tone,
    }
}

/// Facts in a row, each its number then its words, room between them instead of dots
pub fn facts(ui: &mut Ui, all: &[Fact]) {
    for (i, f) in all.iter().enumerate() {
        if i > 0 {
            ui.add_space(4.0);
        }
        let colour = if f.tone == Tone::Plain {
            TEXT
        } else {
            f.tone.colour()
        };
        ui.add(Label::new(RichText::new(&f.value).font(semibold(BODY)).color(colour)).extend());
        if !f.what.is_empty() {
            ui.add(Label::new(RichText::new(&f.what).color(TEXT3)).truncate());
        }
    }
}

/// A small mark with words in a tone, 17 pt high with a 3 pt corner: a lane's state, a size, VIP. A spinner before the
/// words while it runs. One allocated box with its fill and words painted in it, so it sits in the middle of a 22 pt
/// table row; a frame with a row inside would be as high as a control
pub fn pill(ui: &mut Ui, words: &str, tone: Tone, busy: bool) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(words.to_string(), semibold(SMALL), tone.colour());
    let spin = if busy { SPINNER + 5.0 } else { 0.0 };
    let size = vec2(galley.size().x + spin + 12.0, galley.size().y + 1.0);
    let (rect, res) = ui.allocate_exact_size(size, Sense::hover());
    res.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    ui.painter()
        .rect_filled(rect, PILL_CORNER, tone.wash(0.14));
    if busy {
        let at = Rect::from_center_size(pos2(rect.left() + 6.0 + SPINNER / 2.0, rect.center().y), vec2(SPINNER, SPINNER));
        crate::spin::paint(ui, at, tone.colour());
    }
    let at = pos2(rect.left() + 6.0 + spin, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, tone.colour());
    res
}

const SPINNER: f32 = 10.0;

/// A flat line in its tone: its icon, title, what explains it
pub fn callout(ui: &mut Ui, tone: Tone, icon: Icon, title: &str, detail: &str) {
    ui.horizontal(|ui| {
        ui.add(icon.image(16.0, tone.colour()));
        ui.add(Label::new(RichText::new(title).font(semibold(BODY)).color(tone.colour())).extend());
        if !detail.is_empty() {
            ui.add(Label::new(RichText::new(detail).color(TEXT2)).truncate());
        }
    });
}

/// A line with an icon in its tone: "Nothing stuck", "Watchdog on"
pub fn status(ui: &mut Ui, icon: Icon, tone: Tone, words: &str, more: &[Fact]) {
    ui.horizontal(|ui| {
        ui.add(icon.image(16.0, tone.colour()));
        ui.add(Label::new(RichText::new(words).color(TEXT)).extend());
        if !more.is_empty() {
            ui.add_space(4.0);
            facts(ui, more);
        }
    });
}

/// One row of the Usage card's figures, as a row of a properties panel: its name in the dim colour, its value in
/// semibold at the body's size (in its tone), pills after the value (each with a hover text), and a note in the dimmest colour.
/// Cells of an `egui::Grid`: the caller's grid lines the names, the values and the notes up
pub fn figure(
    ui: &mut Ui,
    name: &str,
    value: &str,
    tone: Tone,
    beside: &[(String, Tone, String)], // pills after the value: words, tone, hover text (none when empty)
    note: &str,
) {
    ui.label(RichText::new(name).color(TEXT2));
    let colour = if tone == Tone::Plain {
        TEXT
    } else {
        tone.colour()
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(value).font(semibold(BODY)).color(colour));
        for (words, tone, hover) in beside {
            let res = pill(ui, words, *tone, false);
            if !hover.is_empty() {
                res.on_hover_text(hover);
            }
        }
    });
    ui.horizontal(|ui| {
        fill(ui);
        quiet(ui, note, TEXT3); // cut with … where it does not fit, so a second pill never widens the card
    });
    ui.end_row();
}

/// A line in the second or third text colour, cut with … where it does not fit (whole on hover)
pub fn quiet(ui: &mut Ui, words: impl Into<String>, colour: Color32) {
    ui.add(Label::new(RichText::new(words.into()).color(colour)).truncate());
}

/// Facts as the egui demo's widget gallery has them: a grid, a name at the left of each row, its value after it, the
/// rows striped and as high as a control, the last column running to the section's edge so a stripe does. A row is the
/// cells the caller adds, then `ui.end_row()`; in the last cell, `fill` makes it as wide as what is left
pub fn grid<R>(ui: &mut Ui, id: &str, columns: usize, rows: impl FnOnce(&mut Ui) -> R) -> R {
    // egui paints a stripe 2 pt past the grid on each side: inset by that, so a stripe ends where a table's does
    egui::Frame::new()
        .inner_margin(Margin::symmetric(2, 0))
        .show(ui, |ui| {
            egui::Grid::new(id)
                .num_columns(columns) // the last one may then take what is left (`fill`)
                .striped(true)
                .spacing(vec2(12.0, 0.0))
                .min_row_height(CONTROL_HIGH)
                .show(ui, rows)
                .inner
        })
        .inner
}

/// A row of a facts grid: its name in the dim colour, then its value, a cell as wide as what is left so the stripe
/// runs to the section's edge
pub fn row(ui: &mut Ui, name: &str, value: impl FnOnce(&mut Ui)) {
    ui.label(RichText::new(name).color(TEXT2));
    ui.horizontal(|ui| {
        fill(ui);
        value(ui);
    });
    ui.end_row();
}

/// The last cell of a grid row: as wide as what is left of the grid, so its stripe runs to the edge
pub fn fill(ui: &mut Ui) {
    ui.set_min_width(ui.available_width());
}
