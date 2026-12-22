use crate::wheel::Wheel;
use crate::Board;
use eframe::egui::{self, vec2, Color32, Id, Label, Rect, RichText, Sense, Ui};
use prw_ui::icons::Icon;
pub use prw_ui::parts::{
    code_job, cut, fill, grid, grid_least, grip, pill, pill_within, quiet, row, LOG_DEFAULT,
};
use prw_ui::theme::{self, regular, semibold, Tone, BODY, ICON_BOX, MARK_BOX, ROW_GAP};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub value: String,
    pub what: String,
    pub tone: Tone,
    pub lit: bool,
    pub tip: Option<String>,
}

pub fn fact(value: impl std::fmt::Display, what: impl Into<String>, tone: Tone) -> Fact {
    Fact {
        value: value.to_string(),
        what: what.into(),
        tone,
        lit: false,
        tip: None,
    }
}

const SPINNER: f32 = 13.0;

pub(crate) fn mark_box(ui: &mut Ui, mark: Option<Icon>, colour: Color32) {
    let (place, _) = ui.allocate_exact_size(vec2(MARK_BOX, MARK_BOX), Sense::hover());
    match mark {
        Some(icon) => icon.image(MARK_BOX).tint(colour).paint_at(ui, place),
        None => crate::spin::Spin::paint(
            ui,
            Rect::from_center_size(place.center(), vec2(SPINNER, SPINNER)),
            colour,
        ),
    }
}

pub fn facts(ui: &mut Ui, all: &[Fact]) {
    let t = theme::tokens(ui.ctx());
    for (i, f) in all.iter().enumerate() {
        if i > 0 {
            ui.add_space(ROW_GAP);
        }
        let zero = f.value == "0";
        let colour = if zero {
            t.faint
        } else if f.tone == Tone::Plain {
            t.text
        } else {
            f.tone.colour(t)
        };
        let val_res =
            ui.add(Label::new(RichText::new(&f.value).font(semibold(BODY)).color(colour)).extend());
        if let Some(tip) = f.tip.as_deref() {
            val_res.on_hover_text(tip);
        }
        if !f.what.is_empty() {
            let what_colour = if zero {
                t.faint
            } else if f.lit {
                colour
            } else {
                t.faint
            };
            let (what_res, _) = cut(ui, &f.what, regular(BODY), what_colour);
            if let Some(tip) = f.tip.as_deref() {
                what_res.on_hover_text(tip);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Drawn {
    pub key: String,
    pub frame: Rect,
    pub content: Rect,
}

fn record_id() -> Id {
    Id::unique("board-window-drawn")
}

pub fn start(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(record_id(), Vec::<Drawn>::new()));
    crate::pin::start(ctx);
}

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

pub fn callout(ui: &mut Ui, tone: Tone, icon: Icon, title: &str, detail: &str) {
    let t = theme::tokens(ui.ctx());
    prw_ui::parts::callout(
        ui,
        tone,
        icon.image(ICON_BOX).tint(tone.colour(t)),
        title,
        detail,
    );
}

pub fn log_box(ui: &mut Ui, b: &mut Board, key: &str, lines: &[String], stick: bool) {
    if lines.is_empty() {
        return;
    }
    let mut high = b.log_high.get(key).copied().unwrap_or(LOG_DEFAULT);
    let before = high;
    let selected = b.selected.as_deref() == Some(key);
    let rect = prw_ui::parts::log_box(ui, key, lines, &mut high, stick, selected);
    if Wheel::select(ui, b, key, rect) {
        Wheel::keep(ui, rect);
    }
    if (high - before).abs() > f32::EPSILON {
        b.log_high.insert(key.into(), high);
    }
}
