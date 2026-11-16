// The small parts every card is made of, one look each: a pill; facts ("17 waiting", the number first); a callout; a
// status line; a figure's row; a quiet line; a grid of facts. Title rows, folds and the lines between sections
// are in cards.rs. The record of where each card was drawn is for the tests.
use crate::icons::Icon;
use crate::theme::{
    regular, semibold, Tone, BODY, CONTROL_HIGH, PILL_CORNER, SMALL, TEXT, TEXT2, TEXT3,
};
use crate::widths::Widths;
use eframe::egui::{
    self, text::{LayoutJob, TextWrapping}, accesskit::Role, pos2, vec2, Color32, FontId, Id, Label, Rect, Response, RichText, Sense, Ui,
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
            cut(ui, &f.what, regular(BODY), if f.lit { colour } else { TEXT3 });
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
    let spin = if busy { SPINNER + 5.0 } else { 0.0 };
    let mut job = LayoutJob::simple_singleline(words.to_string(), semibold(SMALL), tone.colour());
    job.wrap = TextWrapping { max_width: (room - spin - 12.0).max(0.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let galley = ui.painter().layout_job(job);
    let size = vec2(galley.size().x + spin + 12.0, galley.size().y + 1.0);
    let (rect, res) = ui.allocate_exact_size(size, Sense::hover());
    res.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    ui.painter()
        .rect_filled(rect, PILL_CORNER, tone.wash(0.14));
    if busy {
        let at = Rect::from_center_size(pos2(rect.left() + 6.0 + SPINNER / 2.0, rect.center().y), vec2(SPINNER, SPINNER));
        crate::spin::Spin::paint(ui, at, tone.colour());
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
            cut(ui, detail, regular(BODY), TEXT2);
        }
    });
}

/// A line in the second or third text colour, cut with … where it does not fit (whole on hover), its time never
pub fn quiet(ui: &mut Ui, words: impl Into<String>, colour: Color32) {
    cut(ui, &words.into(), regular(BODY), colour);
}

/// Where a time or a date at the end of `words` starts (a byte): "14:41", "Mon 07:00", "yesterday 14:41", "26 Sept 14:41",
/// "Thu 4 Oct 07:00", or a date alone ("26 Sept"); a ")" or "." after it is part of it. None when the words end in neither
fn time_tail(words: &str) -> Option<usize> {
    const DAYS: [&str; 10] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun", "today", "yesterday", "tomorrow"];
    const MONTHS: [&str; 13] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Sept", "Oct", "Nov", "Dec"];
    let mut words_at: Vec<(usize, &str)> = vec![];
    let mut from = 0;
    for w in words.split(' ') {
        if !w.is_empty() {
            words_at.push((from, w));
        }
        from += w.len() + 1;
    }
    let bare = |i: usize| words_at.get(i).map_or("", |(_, w)| w.trim_end_matches([')', '.']));
    let is = |i: usize, list: &[&str]| list.contains(&bare(i));
    let is_date = |i: usize| // "26 Sept": a day number then a month
        i > 0 && is(i, &MONTHS) && bare(i - 1).len() <= 2 && bare(i - 1).bytes().all(|c| c.is_ascii_digit());
    let last = words_at.len().checked_sub(1)?;
    let clock = bare(last);
    let b = clock.as_bytes();
    let is_clock = b.len() == 5 && b[2] == b':' && [0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit());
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

const AIR: f32 = 3.0; // between the cut head's … and the end that stays

/// `words` on one line, cut with … where it does not fit (whole on hover) but never in its time or date: that end
/// gives way last, the words before it first (the maintainer, 2026-10-31: a cut "Resets Mon 07:…" tells nothing).
/// Says whether it was cut
pub fn cut(ui: &mut Ui, words: &str, font: FontId, colour: Color32) -> (Response, bool) {
    let label = |w: &str| Label::new(RichText::new(w).font(font.clone()).color(colour));
    let room = ui.available_width();
    let fits = Widths::text(ui.ctx(), words, font.clone()) <= room;
    let Some(at) = time_tail(words).filter(|_| !fits) else {
        return (ui.add(label(words).truncate()), !fits);
    };
    let (head, tail) = words.split_at(at);
    let left = room - Widths::text(ui.ctx(), tail, font.clone()) - AIR;
    if left < 0.0 {
        return (ui.add(label(words).truncate()), true); // not even the end fits: cut as any text
    }
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let high = ui.fonts_mut(|f| f.row_height(&font)); // one line high, so the cell centres it as it does any text
    let res = ui
        .allocate_ui_with_layout(vec2(room, high), layout, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if left >= Widths::text(ui.ctx(), "…", font.clone()) {
                ui.allocate_ui_with_layout(vec2(left, high), layout, |ui| {
                    ui.add(label(head).truncate().show_tooltip_when_elided(false))
                });
                ui.add_space(AIR);
            }
            ui.add(label(tail).extend())
        })
        .response
        .on_hover_text(words);
    (res, true)
}

/// Facts as the egui demo's widget gallery has them: a grid, a name at the left of each row, its value after it, the
/// rows as high as a control, the last column running to the section's edge. No stripes (the maintainer, 2026-11-14 02:53:
/// "Off in all small grids"). A row is the cells the caller adds, then `ui.end_row()`; in the last cell, `fill` makes it
/// as wide as what is left
pub fn grid<R>(ui: &mut Ui, id: &str, columns: usize, rows: impl FnOnce(&mut Ui) -> R) -> R {
    let least = ui.spacing().interact_size.x;
    grid_least(ui, id, columns, least, rows)
}

/// A grid whose columns are at least `least` wide: two grids with a block between them keep their names in line
pub fn grid_least<R>(ui: &mut Ui, id: &str, columns: usize, least: f32, rows: impl FnOnce(&mut Ui) -> R) -> R {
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
    ui.label(RichText::new(name).color(TEXT2));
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

#[cfg(test)]
mod tests {
    use super::{cut, grid, time_tail};
    use crate::theme::{regular, BODY};
    use eframe::egui::{vec2, Color32};
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    /// What `cut` makes of `words` in a room 90 pt wide: whether it was cut, and the harness to look at
    fn in_a_small_room(words: &'static str) -> (bool, Harness<'static>) {
        let cut_it = std::rc::Rc::new(std::cell::Cell::new(false));
        let seen = cut_it.clone();
        let mut h = Harness::builder().with_size(vec2(90.0, 30.0)).build_ui(move |ui| {
            seen.set(cut(ui, words, regular(BODY), Color32::WHITE).1);
        });
        h.run();
        (cut_it.get(), h)
    }

    #[test]
    fn a_time_at_the_end_stays_whole_in_a_small_room_and_a_note_without_one_is_cut() {
        let (was_cut, h) = in_a_small_room("Queued, last 14:41");
        assert!(was_cut);
        assert!(h.query_by_label("14:41").is_some(), "the time is a label of its own, whole");
        let (was_cut, h) = in_a_small_room("at this week's pace and a good deal more");
        assert!(was_cut);
        assert!(h.query_by_label("at this week's pace and a good deal more").is_some());
    }

    #[test]
    fn a_small_grid_paints_no_stripe_on_its_second_row() {
        // the maintainer, 2026-11-14 02:53: "Off in all small grids" (the Usage popup's shaded Calendar row)
        let mut h = Harness::builder().with_size(vec2(160.0, 120.0)).build_ui(|ui| {
            grid(ui, "three rows", 2, |ui| {
                for _ in 0..3 {
                    ui.allocate_space(vec2(60.0, 0.0)); // cells with no words, so only a stripe could colour a row
                    ui.allocate_space(vec2(60.0, 0.0));
                    ui.end_row();
                }
            });
        });
        h.run();
        let img = h.render().expect("render");
        // rows are CONTROL_HIGH high from the top of the content; the first and third rows never carry a stripe
        let band = |n: f32| (crate::theme::CONTROL_HIGH * (n + 0.5)) as u32 + 8; // 8: the root ui's margin
        let ground = *img.get_pixel(20, band(0.0));
        assert_eq!(*img.get_pixel(20, band(2.0)), ground);
        let mid = band(1.0);
        for x in 10..100 {
            assert_eq!(*img.get_pixel(x, mid), ground, "row 2 at x={x} is not the ground colour: a stripe");
        }
    }

    #[test]
    fn time_tail_finds_the_time_and_its_day() {
        fn tail(w: &str) -> Option<&str> {
            time_tail(w).map(|at| &w[at..])
        }
        assert_eq!(tail("Queued, last 14:41"), Some("14:41"));
        assert_eq!(tail("Resets Mon 07:00"), Some("Mon 07:00"));
        assert_eq!(tail("yesterday 14:41"), Some("yesterday 14:41"));
        assert_eq!(tail("26 Sept 14:41"), Some("26 Sept 14:41"));
        assert_eq!(tail("Thu 4 Oct 07:00"), Some("Thu 4 Oct 07:00"));
        assert_eq!(tail("(out till 07:26)"), Some("07:26)"));
        assert_eq!(tail("Resets 26 Sept"), Some("26 Sept"));
        assert_eq!(tail("Resets Thu 4 Oct"), Some("Thu 4 Oct"));
        assert_eq!(tail("(back 26 Sept)"), Some("26 Sept)"));
        assert_eq!(tail("at this week's pace"), None);
        assert_eq!(tail("12 waiting"), None);
        assert_eq!(tail(""), None);
    }
}
