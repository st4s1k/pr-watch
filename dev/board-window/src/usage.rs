// The Usage card: up to four figures as label and value rows (the 5-hour window, the week, the calendar, when the
// week runs out), "Week" or "Day" over the chart with what each line is beside it, the week as a chart (weekchart.rs)
// or one day of it (dayview.rs; the maintainer, 2026-10-29: "there's no day view, or am I mistaken?"), then what the
// gate lets the builds use: three blocks straight in the section, split by hairlines, none in a box (the maintainer,
// 2026-10-30). As the terminal board's Usage.tsx, WeekChart.tsx and BuildsMay.tsx.
use crate::controls::pick;
use crate::gate::resume_of;
use crate::gatewords::{label, note, now_line};
use crate::run::cmd;
use crate::cards::split;
use crate::parts::{figure, grid};
use crate::read::{next_build, usage as usage_of};
use crate::reader::gaterule::{Mode, MODES};
use crate::reader::usage::Usage;
use crate::theme::{regular, semibold, Tone, BODY, RED, SMALL, TEXT2, TEXT3};
use crate::widths::width;
use crate::week::when;
use crate::weekchart::runs_out;
use crate::Board;
use jiff::tz::TimeZone;
use eframe::egui::{self, vec2, Color32, Label, RichText, Sense, Ui};

pub fn usage(ui: &mut Ui, b: &mut Board) {
    crate::cards::section(
        ui,
        b,
        true,
        crate::cards::Head::new("USAGE", "Usage").facts(plan_fact(&usage_of(&b.read))),
        |_, _| {},
        |ui, b| {
            let u = usage_of(&b.read);
            // three blocks, split by hairlines: the figures, the chart, the gate
            figures(ui, &u, &next_build(&b.read));
            split(ui);
            let day = b.picks.get("chart").is_some_and(|p| p == "Day");
            if let Err(why) = &u.series {
                ui.label(RichText::new(why).color(RED)); // the week hour by hour is not read: no chart, and why
            } else if day {
                crate::dayview::day(ui, b, &u);
            } else {
                ui.horizontal_wrapped(|ui| {
                    chart_pick(ui, b);
                    legend(ui, &crate::weekchart::legend(&u));
                });
                crate::weekchart::week(ui, b, &u);
            }
            split(ui);
            gate(ui, b, &u);
        },
    );
}

/// "Week" or "Day": which chart the card shows
pub fn chart_pick(ui: &mut Ui, b: &mut Board) {
    pick(ui, b, "chart", "Week", &["Week", "Day"], &[], None, |_| vec![]); // the view only
    if b.picks.get("chart").is_some_and(|p| p == "Week") {
        b.day = None;
    }
    ui.add_space(4.0);
}

/// The week's tone, from the number only (the maintainer, 2026-10-30: green means building on the devboard): red once
/// ahead of the calendar by more than the gate's points, amber when ahead, grey when not. The gate's hold is not in it
pub fn tone(u: &Usage) -> Tone {
    let Some(ahead) = u.used().zip(u.line().and_then(|l| l.calendar)).map(|(used, calendar)| used - calendar) else {
        return Tone::Plain; // not both known: no claim
    };
    if ahead > u.gate.points {
        Tone::Bad
    } else if ahead > 0.0 {
        Tone::Warn
    } else {
        Tone::Plain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmds::usage::figures::Figures as Line;

    #[test]
    fn the_week_takes_its_tone_from_the_number_only() {
        for held in [false, true] {
            for (used, want) in [
                (58.8, Tone::Bad),
                (55.1, Tone::Bad),
                (55.0, Tone::Warn), // at the points: not above them
                (53.0, Tone::Warn),
                (50.0, Tone::Plain), // level
                (40.0, Tone::Plain), // behind
            ] {
                let line = Line { week_used: Some(used), calendar: Some(50.0), ..Line::default() };
                let mut u = Usage { line: Ok(line), held, ..Usage::default() };
                u.gate.points = 5.0;
                assert_eq!(tone(&u), want, "{used} %, held {held}");
            }
        }
        assert_eq!(tone(&Usage::default()), Tone::Plain, "no line: no claim");
    }

    /// The figures alone in a box `width` wide: where each name and its value stand
    fn drawn(width: f32) -> egui_kittest::Harness<'static> {
        use egui_kittest::kittest::Queryable;
        let line = Line { window: Some(45.0), week: 80.0, week_used: Some(80.0), calendar: Some(76.9), ..Line::default() };
        let u = Usage { line: Ok(line), ..Usage::default() };
        let mut h = egui_kittest::Harness::builder()
            .with_size(vec2(width, 400.0))
            .with_pixels_per_point(2.0)
            .with_context_setup(crate::fonts::install)
            .build_ui(move |ui| figures(ui, &u, ""));
        h.run_ok();
        assert!(h.query_by_label("This week").is_some());
        h
    }

    #[test]
    fn a_name_is_never_broken_and_goes_above_its_value_where_it_cannot_stand_beside_it() {
        use egui_kittest::kittest::Queryable;
        for (width, above) in [(900.0, false), (460.0, false), (150.0, true), (110.0, true)] {
            let mut h = drawn(width);
            let line = h.ctx.fonts_mut(|f| f.row_height(&regular(BODY)));
            for name in ["5-hour window", "This week", "Calendar", "Runs out"] {
                let r = h.get_by_label(name).rect();
                assert!(r.height() < line * 1.5, "{name} at {width} is {} high, a line is {line}", r.height());
            }
            let (name, value) = (h.get_by_label("This week").rect(), h.get_by_label_contains("80.0").rect());
            assert_eq!(name.max.y <= value.min.y + 1.0, above, "at {width}: {name:?} against {value:?}");
            if let Ok(folder) = std::env::var("BOARD_PICTURES") {
                h.render().expect("render").save(format!("{folder}/usage-labels-figures-{width}.png")).expect("save");
            }
        }
    }
}

/// The pills beside the week: how far ahead or behind, then "builds held" in amber while the gate holds the builds,
/// its hover text saying when they go on (the maintainer, 2026-10-30)
fn week_pills(u: &Usage, goes_on: &str) -> Vec<(String, Tone, String)> {
    let mut all = vec![(u.line().map_or(String::new(), |l| l.pace.clone()), tone(u), String::new())];
    if u.held {
        let hover = if goes_on.is_empty() {
            format!("Builds go on when the week is {:.0} points ahead of the calendar or less", resume_of(u))
        } else {
            format!("Builds go on about {goes_on}")
        };
        all.push(("builds held".into(), Tone::Warn, hover));
    }
    all
}

/// The plan's name beside the card's title, when the login said it
fn plan_fact(u: &Usage) -> Vec<crate::parts::Fact> {
    u.line().filter(|l| !l.plan.is_empty()).map(|l| vec![crate::parts::fact(&l.plan, "plan", Tone::Plain)]).unwrap_or_default()
}

/// One figure: its name, value, tone, pills beside the value, and its note
type Figure = (&'static str, String, Tone, Vec<(String, Tone, String)>, String);

/// "Out" in red at 100 %; else when the week runs out, red; or "Not before <reset>" in green when it lasts to the reset
pub fn runs_words(u: &Usage, reset: &str) -> (String, Tone) {
    if u.used().is_some_and(|used| used >= 100.0) {
        return ("Out".into(), Tone::Bad);
    }
    match runs_out(u) {
        Some(x) => (when(x), Tone::Bad),
        None => (format!("Not before {reset}"), Tone::Good),
    }
}

/// The four figures (the 5-hour window, the week, the calendar, when the week runs out) as label and value rows, as in
/// a properties panel: a window of 700 pt or more has two rows in each of two columns, a narrower one four in one. With no
/// usage line the reason is said in red and no figure is drawn: a number it cannot read is never 0
pub fn figures(ui: &mut Ui, u: &Usage, goes_on: &str) {
    let Some(line) = u.line() else {
        if let Err(why) = &u.line {
            ui.label(RichText::new(why).color(RED));
        }
        return;
    };
    let reset = line.reset();
    let (runs, tone) = runs_words(u, &reset);
    // a plan with no 5-hour limit has no such figure
    let window = line.window.map(|w| ("5-hour window", format!("{w:.0} %"), Tone::Plain, vec![], format!("Resets {}", line.window_resets)));
    let all: Vec<Figure> = window.into_iter().chain([
        (
            "This week",
            format!("{:.1} %", line.week_used.unwrap_or(line.week)),
            Tone::Plain,
            week_pills(u, goes_on),
            format!("Resets {reset}"),
        ),
        (
            "Calendar",
            line.calendar.map_or("unknown".to_string(), |c| format!("{c:.1} %")),
            Tone::Plain,
            vec![],
            "of the week gone".into(),
        ),
        (
            "Runs out",
            runs,
            tone,
            vec![],
            "at this week's pace".into(),
        ),
    ]).collect();
    let mut all = all;
    if all.len() == 3 {
        all.swap(1, 2); // no 5-hour limit: the week and the calendar side by side, Runs out under the week
    }
    let half = all.len().div_ceil(2);
    let (gap, total) = (ui.spacing().item_spacing.x, ui.available_width());
    // under 700 pt two columns fit only with each note on its own line under its value (the maintainer, 2026-11-04: "1,
    // note under the value": the card is about 604 pt at the widest content); too narrow even so, one column
    let under = total < 700.0;
    let rows = |ui: &mut Ui, id: &str, rows: &[Figure]| {
        if under {
            // a name is never broken: where its column and the value's do not both fit, each name goes above its value
            let above = ui.available_width() < beside(ui, rows);
            grid(ui, id, if above { 1 } else { 2 }, |ui| rows.iter().for_each(|f| stacked(ui, f, above)));
        } else {
            grid(ui, id, 3, |ui| {
                for (name, value, tone, beside, note) in rows {
                    figure(ui, name, value, *tone, beside, note);
                }
            });
        }
    };
    let two_fit = !under || need_under(ui, &all[..half]) + gap + need_under(ui, &all[half..]) <= total;
    if !two_fit {
        rows(ui, "figures", &all);
    } else {
        // the left column is as wide as its rows need when that is over half, so a time in a note is never cut
        let wanted = if under { 0.0 } else { need(ui, &all[..half]) };
        let left = wanted.max((total - gap) / 2.0).min(total - gap - 160.0);
        let side = |ui: &mut Ui, width: f32, id: &str, part: &[Figure]| {
            let layout = egui::Layout::top_down(egui::Align::Min);
            ui.allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| rows(ui, id, part));
        };
        ui.horizontal_top(|ui| {
            side(ui, left, "figures left", &all[..half]);
            side(ui, total - gap - left, "figures right", &all[half..]);
        });
    }
}

/// One figure with its note under the value: name, then the value with its pills and the note beneath; with `above`
/// the name is over the value in one cell, else beside it in its own. The name is one line, never broken
fn stacked(ui: &mut Ui, (name, value, tone, beside, note): &Figure, above: bool) {
    let name = |ui: &mut Ui| ui.add(Label::new(RichText::new(*name).color(TEXT2)).extend());
    let body = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let colour = if *tone == Tone::Plain { crate::theme::TEXT } else { tone.colour() };
        ui.label(RichText::new(value).font(semibold(BODY)).color(colour));
        if !beside.is_empty() {
            ui.horizontal_wrapped(|ui| {   // the pills go under the value, and under each other when the column is narrow
                for (words, tone, hover) in beside {
                    let res = crate::parts::pill(ui, words, *tone, false);
                    if !hover.is_empty() {
                        res.on_hover_text(hover);
                    }
                }
            });
        }
        ui.label(RichText::new(note).color(TEXT3));
    };
    if above {
        ui.vertical(|ui| {
            name(ui);
            body(ui);
        });
    } else {
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| name(ui));
        ui.vertical(body);
    }
    ui.end_row();
}

/// How wide a column of stacked figures must be for each name to stand beside its value: the widest name, the widest
/// value (its pills and note wrap), the gap between and the grid's margin
fn beside(ui: &Ui, rows: &[Figure]) -> f32 {
    let (ctx, gap) = (ui.ctx(), ui.spacing().item_spacing.x);
    let widest = |one: &dyn Fn(&Figure) -> f32| rows.iter().map(one).fold(0.0, f32::max);
    widest(&|f| width(ctx, f.0, regular(BODY))) + widest(&|f| width(ctx, &f.1, semibold(BODY))) + gap + 4.0
}

/// How wide a column of stacked figures needs to be: the widest name, then the widest value or note (pills wrap)
fn need_under(ui: &Ui, rows: &[Figure]) -> f32 {
    let (ctx, gap) = (ui.ctx(), ui.spacing().item_spacing.x);
    let widest = |one: &dyn Fn(&Figure) -> f32| rows.iter().map(one).fold(0.0, f32::max);
    let name = widest(&|f| width(ctx, f.0, regular(BODY)));
    let value = widest(&|f| width(ctx, &f.1, semibold(BODY)).max(width(ctx, &f.4, regular(BODY))));
    name + value + gap + 4.0
}

/// How wide a column of figure rows is drawn: the widest name, value with its pills and note, the grid's two gaps
/// of 12 pt and its 4 pt margin, a pill's 12 pt pad and the gap before it
fn need(ui: &Ui, rows: &[Figure]) -> f32 {
    let (ctx, gap) = (ui.ctx(), ui.spacing().item_spacing.x);
    let widest = |one: &dyn Fn(&Figure) -> f32| rows.iter().map(one).fold(0.0, f32::max);
    let name = widest(&|f| width(ctx, f.0, regular(BODY)));
    let value = widest(&|f| {
        let pills = f.3.iter().map(|p| gap + 12.0 + width(ctx, &p.0, semibold(SMALL)));
        width(ctx, &f.1, semibold(BODY)) + pills.sum::<f32>()
    });
    let note = widest(&|f| width(ctx, &f.4, regular(BODY)));
    name + value + note + 2.0 * 12.0 + 4.0
}

/// A legend's mark: a line, a dashed line, or a band's square, in its colour, and its name
pub struct Swatch {
    pub name: String,
    pub colour: Color32,
    pub kind: Mark,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Line,
    Dashed,
    Dotted,
    Band,
}

impl Swatch {
    pub fn line(name: impl Into<String>, colour: Color32) -> Self {
        Swatch {
            name: name.into(),
            colour,
            kind: Mark::Line,
        }
    }

    pub fn dashed(name: impl Into<String>, colour: Color32) -> Self {
        Swatch {
            name: name.into(),
            colour,
            kind: Mark::Dashed,
        }
    }

    pub fn dotted(name: impl Into<String>, colour: Color32) -> Self {
        Swatch {
            name: name.into(),
            colour,
            kind: Mark::Dotted,
        }
    }

    pub fn band(name: impl Into<String>, colour: Color32) -> Self {
        Swatch {
            name: name.into(),
            colour,
            kind: Mark::Band,
        }
    }
}

/// The mark alone, painted: no component draws a legend's line
pub fn swatch(ui: &mut Ui, s: &Swatch) {
    let (r, _) = ui.allocate_exact_size(vec2(MARK.x, MARK.y), Sense::hover());
    paint(ui, s, r);
}

const MARK: egui::Vec2 = vec2(14.0, 10.0);

fn paint(ui: &Ui, s: &Swatch, r: egui::Rect) {
    let (y, p) = (r.center().y, ui.painter());
    match s.kind {
        Mark::Line => {
            p.line_segment(
                [egui::pos2(r.left(), y), egui::pos2(r.right(), y)],
                (2.0, s.colour),
            );
        }
        Mark::Dashed => {
            for i in 0..3 {
                let x = r.left() + i as f32 * 5.0;
                p.line_segment([egui::pos2(x, y), egui::pos2(x + 3.0, y)], (2.0, s.colour));
            }
        }
        Mark::Dotted => {
            for i in 0..5 {
                p.circle_filled(egui::pos2(r.left() + 1.0 + i as f32 * 3.0, y), 0.5, s.colour);
            }
        }
        Mark::Band => {
            p.rect_filled(
                egui::Rect::from_center_size(r.center(), vec2(10.0, 10.0)),
                2.0,
                s.colour,
            );
        }
    }
}

/// What each line is: its mark and its name as one piece, so a row that wraps never parts them (a row of nested
/// rows does not wrap at all: it ran past the card and widened it)
pub fn legend(ui: &mut Ui, all: &[Swatch]) {
    for s in all {
        let words =
            egui::WidgetText::from(RichText::new(&s.name).font(regular(SMALL)).color(TEXT2));
        let galley = words.into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Small,
        );
        let size = vec2(MARK.x + 6.0 + galley.size().x, galley.size().y.max(MARK.y));
        let (r, res) = ui.allocate_exact_size(size, Sense::hover());
        res.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &s.name));
        let mark =
            egui::Rect::from_min_size(egui::pos2(r.left(), r.center().y - MARK.y / 2.0), MARK);
        paint(ui, s, mark);
        let at = egui::pos2(mark.right() + 6.0, r.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, TEXT2);
        ui.add_space(8.0);
    }
}

/// Your own sessions' share and PR Watch's: what is left of the week's use after the builds, and PR Watch's line; none while
/// the week used or a course (the builds', PR Watch's: an older usage has none) is not read: a course not read is not 0
fn who(u: &Usage) -> Option<(f64, f64)> {
    let s = u.series().filter(|s| !s.builds.is_empty() && !s.prwatch.is_empty())?;
    let last = |path: &[[f64; 2]]| path.last().map_or(0.0, |p| p[1]);
    let p = last(&s.prwatch);
    Some((u.used()? - last(&s.builds) - p, p))
}

/// What the gate lets the builds use, and what it never stops
fn gate(ui: &mut Ui, b: &mut Board, u: &Usage) {
    let tz = TimeZone::system();
    let mode = u.gate.mode;
    let shown = label(mode);
    let labels: Vec<&str> = MODES.iter().map(|m| label(*m)).collect();
    let notes: Vec<String> = MODES.iter().map(|m| note(*m, u, &tz)).collect();
    // wrapped: at 640 wide the sentence ran past the card and widened every card under it. A no-break space keeps a
    // number with its % and a day with its time when a line wraps
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Builds may use").color(TEXT2));
        pick(ui, b, "builds may use", shown, &labels, &notes, None, |picked| {
            // the gate keeps every number it holds; the pick changes the mode (cmds/gateset.rs)
            let key = MODES.iter().find(|m| label(**m) == picked).map_or(Mode::Auto, |m| *m).key();
            cmd(&["gate-set", &format!("{{\"mode\":\"{key}\"}}")])
        });
        // while a lane waits for the gate: when the next build is (the maintainer, 2026-10-30)
        let next = next_build(&b.read);
        if !next.is_empty() {
            ui.label(RichText::new(format!("Next build about {next}.")).color(TEXT2));
        }
    });
    // gate.json itself or its mode could not be read: why, in red, under the dropdown
    for why in ["gate.json", "mode"].iter().filter_map(|key| u.gate.bad.get(*key)) {
        ui.label(RichText::new(why).color(RED));
    }
    crate::gatebox::grid(ui, b, u, &tz);
    ui.horizontal_wrapped(|ui| {
        for (words, tone) in now_line(mode, u, &tz) {
            let colour = if tone == Tone::Plain { TEXT3 } else { tone.colour() };
            ui.label(RichText::new(words).color(colour));
        }
    });
    if let Some((s, p)) = who(u) {
        let line = format!("Your sessions {s:.0}\u{a0}%, PR Watch {p:.0}\u{a0}%: the gate never stops these.");
        ui.label(RichText::new(line).color(TEXT3));
    }
}
