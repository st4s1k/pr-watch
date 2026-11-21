// The small parts every card and pane shares: a pill, facts ("17 waiting", the number first), a callout, a quiet line,
// cut text that keeps its trailing time whole, inline backtick code, and unstriped facts grids.
use crate::spin::Spin;
use crate::theme::{self, board::Tone, regular, semibold, BODY, CONTROL_HIGH, PILL_CORNER, SMALL};
use egui::{
    self,
    accesskit::Role,
    pos2,
    text::{LayoutJob, TextFormat, TextWrapping},
    vec2, Color32, Context, FontId, Image, Label, Rect, Response, RichText, Sense, Ui, WidgetInfo,
};

const SPINNER: f32 = 10.0;
const AIR: f32 = 3.0; // between the cut head's … and the end that stays

/// One fact: a number (or a short word) and what it counts, "17 waiting"; the number takes the tone
#[derive(Clone)]
pub struct Fact {
    pub value: String,
    pub what: String,
    pub tone: Tone,
    /// The words after the number take the tone too (a new Done), else they stay dim
    pub lit: bool,
}

pub fn fact(value: impl ToString, what: impl Into<String>, tone: Tone) -> Fact {
    Fact {
        value: value.to_string(),
        what: what.into(),
        tone,
        lit: false,
    }
}

/// The width of `words` in `font`, measured with the context's fonts
pub fn text_width(ctx: &Context, words: &str, font: FontId) -> f32 {
    let colour = theme::tokens(ctx).text;
    ctx.fonts_mut(|f| f.layout_no_wrap(words.into(), font, colour).size().x)
}

/// Facts in a row, each its number then its words, room between them instead of dots
pub fn facts(ui: &mut Ui, all: &[Fact]) {
    let t = theme::tokens(ui.ctx());
    for (i, f) in all.iter().enumerate() {
        if i > 0 {
            ui.add_space(4.0);
        }
        let zero = f.value == "0";
        let colour = if zero {
            t.dim
        } else if f.tone == Tone::Plain {
            t.text
        } else {
            f.tone.colour_in(t)
        };
        ui.add(Label::new(RichText::new(&f.value).font(semibold(BODY)).color(colour)).extend());
        if !f.what.is_empty() {
            let what_colour = if zero {
                t.dim
            } else if f.lit {
                colour
            } else {
                t.faint
            };
            cut(ui, &f.what, regular(BODY), what_colour);
        }
    }
}

/// A small mark with words in a tone, 17 pt high with a 3 pt corner: a lane's state, a size, VIP. A spinner before the
/// words while it runs. One allocated box with its fill and words painted in it, so it sits in the middle of a 22 pt
/// table row; a frame with a row inside would be as high as a control
pub fn pill(ui: &mut Ui, words: &str, tone: Tone, busy: bool) -> Response {
    pill_within(ui, words, tone, busy, f32::INFINITY)
}

/// The same pill, one line at most `room` wide: words that do not fit end in "…" (the whole words are on the pill's label)
pub fn pill_within(ui: &mut Ui, words: &str, tone: Tone, busy: bool, room: f32) -> Response {
    let t = theme::tokens(ui.ctx());
    let colour = tone.colour_in(t);
    let spin = if busy { SPINNER + 5.0 } else { 0.0 };
    let mut job = LayoutJob::simple_singleline(words.to_string(), semibold(SMALL), colour);
    job.wrap = TextWrapping {
        max_width: (room - spin - 12.0).max(0.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ui.painter().layout_job(job);
    let size = vec2(galley.size().x + spin + 12.0, galley.size().y + 1.0);
    let (rect, res) = ui.allocate_exact_size(size, Sense::hover());
    res.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    ui.painter()
        .rect_filled(rect, PILL_CORNER, colour.gamma_multiply(0.14));
    if busy {
        let at = Rect::from_center_size(
            pos2(rect.left() + 6.0 + SPINNER / 2.0, rect.center().y),
            vec2(SPINNER, SPINNER),
        );
        Spin::paint(ui, at, colour);
    }
    let at = pos2(
        rect.left() + 6.0 + spin,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, colour);
    res
}

/// A flat line in its tone: its icon, title, what explains it
pub fn callout(ui: &mut Ui, tone: Tone, icon: Image<'_>, title: &str, detail: &str) {
    let t = theme::tokens(ui.ctx());
    let colour = tone.colour_in(t);
    ui.horizontal(|ui| {
        ui.add(icon);
        ui.add(Label::new(RichText::new(title).font(semibold(BODY)).color(colour)).extend());
        if !detail.is_empty() {
            cut(ui, detail, regular(BODY), t.muted);
        }
    });
}

/// A line in the second or third text colour, cut with … where it does not fit (whole on hover), its time never
pub fn quiet(ui: &mut Ui, words: impl Into<String>, colour: Color32) {
    cut(ui, &words.into(), regular(BODY), colour);
}

/// Where a time or a date at the end of `words` starts (a byte): "14:41", "Mon 07:00", "yesterday 14:41", "26 Sept 14:41",
/// "Thu 4 Oct 07:00", or a date alone ("26 Sept"); a ")" or "." after it is part of it. None when the words end in neither
pub fn time_tail(words: &str) -> Option<usize> {
    const DAYS: [&str; 10] = [
        "Mon",
        "Tue",
        "Wed",
        "Thu",
        "Fri",
        "Sat",
        "Sun",
        "today",
        "yesterday",
        "tomorrow",
    ];
    const MONTHS: [&str; 13] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Sept", "Oct", "Nov", "Dec",
    ];
    let mut words_at: Vec<(usize, &str)> = vec![];
    let mut from = 0;
    for w in words.split(' ') {
        if !w.is_empty() {
            words_at.push((from, w));
        }
        from += w.len() + 1;
    }
    let bare = |i: usize| {
        words_at
            .get(i)
            .map_or("", |(_, w)| w.trim_end_matches([')', '.']))
    };
    let is = |i: usize, list: &[&str]| list.contains(&bare(i));
    let is_date = |i: usize| {
        i > 0
            && is(i, &MONTHS)
            && bare(i - 1).len() <= 2
            && bare(i - 1).bytes().all(|c| c.is_ascii_digit())
    };
    let last = words_at.len().checked_sub(1)?;
    let clock = bare(last);
    let b = clock.as_bytes();
    let is_clock =
        b.len() == 5 && b[2] == b':' && [0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit());
    let (mut first, before) = match (is_clock, last) {
        (true, 0) => (0, None),
        (true, l) => (l, Some(l - 1)),
        (false, l) if is_date(l) => (l - 1, Some(l - 1)),
        _ => return None,
    };
    if let Some(i) = before {
        if is(i, &DAYS) {
            first = i;
        } else if is_date(i) {
            first = i - 1;
        }
    }
    if first > 0 && is(first - 1, &DAYS) && !is(first, &DAYS) {
        first -= 1; // the day's name before a date: "Thu 4 Oct"
    }
    Some(words_at[first].0)
}

/// `words` cut into (piece, is code): what stands between two backticks is code. A last mark with no mate stays plain text
fn pieces(words: &str) -> Vec<(&str, bool)> {
    let lone = if words.matches('`').count() % 2 == 1 {
        words.rfind('`')
    } else {
        None
    };
    let (paired, rest) = words.split_at(lone.unwrap_or(words.len()));
    let mut out: Vec<_> = paired
        .split('`')
        .enumerate()
        .map(|(i, p)| (p, i % 2 == 1))
        .collect();
    out.push((rest, false));
    out.retain(|(p, _)| !p.is_empty());
    out
}

/// `words` as one line of text where what stands between two backticks is code: in the monospace, on the code ground,
/// with no backtick marks
pub fn code_job(words: &str, font: FontId, colour: Color32, ui: &Ui) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (piece, code) in pieces(words) {
        let format = TextFormat {
            font_id: if code {
                FontId::monospace(font.size)
            } else {
                font.clone()
            },
            color: colour,
            background: if code {
                ui.visuals().code_bg_color
            } else {
                Color32::TRANSPARENT
            },
            ..Default::default()
        };
        job.append(piece, 0.0, format);
    }
    job
}

/// `words` without the marks of its code pieces: what a tip says
fn plain(words: &str) -> String {
    pieces(words).iter().map(|(p, _)| *p).collect()
}

/// `words` on one line, cut with … where it does not fit (whole on hover) but never in its time or date: that end
/// gives way last, the words before it first. Says whether it was cut
pub fn cut(ui: &mut Ui, words: &str, font: FontId, colour: Color32) -> (Response, bool) {
    let label = |ui: &Ui, w: &str| Label::new(code_job(w, font.clone(), colour, ui));
    let width = |ui: &Ui, w: &str| {
        ui.fonts_mut(|f| f.layout_job(code_job(w, font.clone(), colour, ui)).size().x)
    };
    let room = ui.available_width();
    let fits = width(ui, words) <= room;
    let Some(at) = time_tail(words).filter(|_| !fits) else {
        return (ui.add(label(ui, words).truncate()), !fits); // a cut label shows its whole text itself
    };
    let (head, tail) = words.split_at(at);
    let left = room - width(ui, tail) - AIR;
    if left < 0.0 {
        return (ui.add(label(ui, words).truncate()), true); // not even the end fits: cut as any text
    }
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let high = ui.fonts_mut(|f| f.row_height(&font)); // one line high, so the cell centres it as it does any text
    let res = ui
        .allocate_ui_with_layout(vec2(room, high), layout, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if left >= text_width(ui.ctx(), "…", font.clone()) {
                ui.allocate_ui_with_layout(vec2(left, high), layout, |ui| {
                    ui.add(label(ui, head).truncate().show_tooltip_when_elided(false))
                });
                ui.add_space(AIR);
            }
            ui.add(label(ui, tail).extend())
        })
        .response
        .on_hover_text(plain(words));
    (res, true)
}

/// Facts as the egui demo's widget gallery has them: a grid, a name at the left of each row, its value after it, the
/// rows as high as a control, the last column running to the section's edge. No stripes.
pub fn grid<R>(ui: &mut Ui, id: &str, columns: usize, rows: impl FnOnce(&mut Ui) -> R) -> R {
    let least = ui.spacing().interact_size.x;
    grid_least(ui, id, columns, least, rows)
}

/// A grid whose columns are at least `least` wide: two grids with a block between them keep their names in line
pub fn grid_least<R>(
    ui: &mut Ui,
    id: &str,
    columns: usize,
    least: f32,
    rows: impl FnOnce(&mut Ui) -> R,
) -> R {
    egui::Grid::new(id)
        .min_col_width(least)
        .num_columns(columns) // the last one may then take what is left (`fill`)
        .spacing(vec2(12.0, 0.0))
        .min_row_height(CONTROL_HIGH)
        .show(ui, rows)
        .inner
}

/// A row of a facts grid: its name in the dim colour, then its value, a cell as wide as what is left
pub fn row(ui: &mut Ui, name: &str, value: impl FnOnce(&mut Ui)) {
    let t = theme::tokens(ui.ctx());
    ui.label(RichText::new(name).color(t.muted));
    ui.horizontal(|ui| {
        fill(ui);
        value(ui);
    });
    ui.end_row();
}

/// The last cell of a grid row: as wide as what is left of the grid
pub fn fill(ui: &mut Ui) {
    ui.set_min_width(ui.available_width());
}
