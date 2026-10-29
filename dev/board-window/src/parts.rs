// The small parts every card is made of, one look each: a pill; facts ("17 waiting", the number first); a callout; a
// status line; a big figure; a quiet line; the card's frame. Headers and folds are in cards.rs. The record of where
// each card was drawn is for the tests.
use crate::icons::Icon;
use crate::theme::{
    semibold, Tone, BODY, CARD_CORNER, LINE, PILL_CORNER, SMALL, SURFACE, TEXT, TEXT2, TEXT3,
};
use eframe::egui::{self, Color32, Id, Label, Margin, Rect, RichText, Stroke, Ui};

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
            ui.add_space(6.0);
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

/// A small rounded mark with words in a tone: a lane's state, a size, VIP. A spinner before the words while it runs
pub fn pill(ui: &mut Ui, words: &str, tone: Tone, busy: bool) {
    egui::Frame::new()
        .fill(tone.wash(0.16))
        .corner_radius(PILL_CORNER)
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.horizontal(|ui| {
                if busy {
                    ui.add(egui::Spinner::new().size(10.0).color(tone.colour()));
                }
                ui.add(
                    Label::new(
                        RichText::new(words)
                            .font(semibold(SMALL))
                            .color(tone.colour()),
                    )
                    .extend(),
                );
            });
        });
}

/// A note that stands out from the card: a wash of its tone, its icon, its title and what explains it
pub fn callout(ui: &mut Ui, tone: Tone, icon: Icon, title: &str, detail: &str) {
    egui::Frame::new()
        .fill(tone.wash(0.10))
        .stroke(Stroke::new(1.0, tone.wash(0.30)))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(icon.image(15.0, tone.colour()));
                ui.add(
                    Label::new(
                        RichText::new(title)
                            .font(semibold(BODY))
                            .color(tone.colour()),
                    )
                    .extend(),
                );
                if !detail.is_empty() {
                    ui.add(Label::new(RichText::new(detail).color(TEXT2)).truncate());
                }
            });
        });
}

/// A line with an icon in its tone: "Nothing stuck", "Watchdog on"
pub fn status(ui: &mut Ui, icon: Icon, tone: Tone, words: &str, more: &[Fact]) {
    ui.horizontal(|ui| {
        ui.add(icon.image(14.0, tone.colour()));
        ui.add(Label::new(RichText::new(words).color(TEXT)).extend());
        if !more.is_empty() {
            ui.add_space(4.0);
            facts(ui, more);
        }
    });
}

/// A big figure with its name over it, a pill beside it when it has one, and a line under it: the Usage card's
/// 5-hour window, week, calendar and run-out
pub fn figure(
    ui: &mut Ui,
    name: &str,
    value: &str,
    tone: Tone,
    beside: Option<(&str, Tone)>,
    under: impl FnOnce(&mut Ui),
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(name).color(TEXT2));
        let colour = if tone == Tone::Plain {
            TEXT
        } else {
            tone.colour()
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(value)
                    .font(crate::theme::display(crate::theme::BIG))
                    .color(colour),
            );
            if let Some((words, tone)) = beside {
                pill(ui, words, tone, false);
            }
        });
        under(ui);
    });
}

/// A line in the second or third text colour, cut with … where it does not fit (whole on hover)
pub fn quiet(ui: &mut Ui, words: impl Into<String>, colour: Color32) {
    ui.add(Label::new(RichText::new(words.into()).color(colour)).truncate());
}

/// The card a section's body sits in: the surface and a hairline edge (no shadow: on graphite it does not show)
pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CARD_CORNER)
        .inner_margin(Margin::symmetric(16, 12))
}
