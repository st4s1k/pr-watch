// The Usage card: up to four figures (the 5-hour window, the week, the calendar, when the week runs out) in a row
// when each fits in its cell with its name above it, else a column, "Week" or "Day" over the chart with what each line is beside it, the week as a chart (weekchart.rs)
// or one day of it (dayview.rs; the maintainer, 2026-10-29: "there's no day view, or am I mistaken?"), then what the
// gate lets the builds use: three blocks straight in the section, split by hairlines, none in a box (the maintainer,
// 2026-10-30). As the terminal board's Usage.tsx, WeekChart.tsx and BuildsMay.tsx.
use crate::controls::pick;
use crate::cmds::usage::gate::GateRun;
use crate::gate::resume_of;
use crate::gatewords::GateWords;
use crate::run::cmd;
use crate::cards::split;
use crate::parts::grid;
use crate::read::{next_build, usage as usage_of};
use crate::reader::gaterule::{Mode, MODES};
use crate::reader::usage::Usage;
use crate::theme::{regular, semibold, Tone, BODY, RED, SMALL, TEXT2, TEXT3};
use crate::widths::Widths;
use crate::week::WeekAxis;
use crate::weekchart::WeekChart;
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
                crate::dayview::DayView::day(ui, b, &u);
            } else {
                ui.horizontal_wrapped(|ui| {
                    chart_pick(ui, b);
                    legend(ui, &WeekChart::legend(&u));
                });
                WeekChart::week(ui, b, &u);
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

/// The pills beside the week: how far ahead or behind, then "builds held" in amber while the gate holds the builds,
/// its hover text saying when they go on (the maintainer, 2026-10-30)
fn week_pills(u: &Usage, goes_on: &str) -> Vec<(String, Tone, String)> {
    let mut all = vec![(u.line().map_or(String::new(), |l| l.pace.clone()), tone(u), String::new())];
    if u.held.is_some() {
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
    match WeekChart::runs_out(u) {
        Some(x) => (WeekAxis::when(x), Tone::Bad),
        None => (format!("Not before {reset}"), Tone::Good),
    }
}

/// The four figures (the 5-hour window, the week, the calendar, when the week runs out), each with its note under its
/// value: in one row of cells packed to the left when each figure fits its cell with the name above, else in one column (the
/// maintainer, 2026-11-09: three figures at 550 pt stood in a column with room for a row). With no usage line the reason is said in red and no
/// figure is drawn: a number it cannot read is never 0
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
    // too narrow for a row (a card, the top bar's popup): one column of rows, each name beside its value where both
    // fit, else above it; else one row of cells, each cell's note and pills under its value
    if ui.available_width() < row(ui, &all) {
        let above = ui.available_width() < beside(ui, &all);
        grid(ui, "figures", if above { 1 } else { 2 }, |ui| all.iter().for_each(|f| stacked(ui, f, above)));
    } else {
        // names above their values, each cell as wide as the widest figure, packed to the left (the maintainer,
        // 2026-11-13: "no need to spread out stuff")
        let cell = cell(ui, &all);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CELL_GAP;
            for (i, f) in all.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(cell);
                    grid(ui, &format!("figure {i}"), 1, |ui| stacked(ui, f, true));
                });
            }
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
/// value or note (its pills wrap), the gap between and the grid's margin
fn beside(ui: &Ui, rows: &[Figure]) -> f32 {
    let (ctx, gap) = (ui.ctx(), ui.spacing().item_spacing.x);
    let widest = |one: &dyn Fn(&Figure) -> f32| rows.iter().map(one).fold(0.0, f32::max);
    let value = widest(&|f| Widths::text(ctx, &f.1, semibold(BODY)).max(Widths::text(ctx, &f.4, regular(BODY))));
    widest(&|f| Widths::text(ctx, f.0, regular(BODY))) + value + gap + 4.0
}

/// The gap between two figures' cells in a row
const CELL_GAP: f32 = 48.0;

/// How wide one cell of a row must be for its figure to fit with its name above it: the widest of any name, value,
/// note or single pill (the pills wrap under each other)
fn cell(ui: &Ui, all: &[Figure]) -> f32 {
    let ctx = ui.ctx();
    all.iter().map(|(name, value, _, pills, note)| {
        let pill = pills.iter().map(|p| Widths::text(ctx, &p.0, semibold(SMALL)) + 12.0).fold(0.0, f32::max);
        Widths::text(ctx, name, regular(BODY)).max(Widths::text(ctx, value, semibold(BODY))).max(Widths::text(ctx, note, regular(BODY))).max(pill)
    }).fold(0.0, f32::max) + 4.0
}

/// How wide a row of figures must be: the cells and the gaps between them
fn row(ui: &Ui, all: &[Figure]) -> f32 {
    let n = all.len() as f32;
    n * cell(ui, all) + (n - 1.0) * CELL_GAP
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

/// The card's words on who used the week: a share that rounds to 0 says "0", never "-0"
fn who_line(u: &Usage) -> Option<String> {
    let (s, p) = who(u)?;
    let (s, p) = (GateRun::whole(s), GateRun::whole(p));
    Some(format!("Your sessions {s}\u{a0}%, PR Watch {p}\u{a0}%: the gate never stops these."))
}

/// What the gate lets the builds use, and what it never stops
fn gate(ui: &mut Ui, b: &mut Board, u: &Usage) {
    let tz = TimeZone::system();
    let mode = u.gate.mode;
    let shown = GateWords::label(mode);
    let labels: Vec<&str> = MODES.iter().map(|m| GateWords::label(*m)).collect();
    let notes: Vec<String> = MODES.iter().map(|m| GateWords::note(*m, u, &tz)).collect();
    // wrapped: at 640 wide the sentence ran past the card and widened every card under it. A no-break space keeps a
    // number with its % and a day with its time when a line wraps
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Builds may use").color(TEXT2));
        pick(ui, b, "builds may use", shown, &labels, &notes, None, |picked| {
            // the gate keeps every number it holds; the pick changes the mode (cmds/gateset.rs)
            let key = MODES.iter().find(|m| GateWords::label(**m) == picked).map_or(Mode::Auto, |m| *m).key();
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
        for (words, tone) in GateWords::now_line(mode, u, &tz) {
            let colour = if tone == Tone::Plain { TEXT3 } else { tone.colour() };
            ui.label(RichText::new(words).color(colour));
        }
    });
    if let Some(line) = who_line(u) {
        ui.label(RichText::new(line).color(TEXT3));
    }
}

#[cfg(test)]
#[path = "tests/usage.rs"]
mod tests;
