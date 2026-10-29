// The Usage card, the board's one loud part: four big figures (the 5-hour window, the week, the calendar, when the
// week runs out), "Week" or "Day" over the chart with what each line is beside it, the week as a chart (weekchart.rs)
// or one day of it (dayview.rs; the maintainer, 2026-10-29: "there's no day view, or am I mistaken?"), then what the
// gate lets the builds use. As the terminal board's Usage.tsx, WeekChart.tsx and BuildsMay.tsx.
use crate::controls::pick;
use crate::run::cmd;
use crate::parts::figure;
use crate::read::{num, points, text};
use crate::theme::{regular, Tone, SMALL, TEXT2, TEXT3};
use crate::week::when;
use crate::weekchart::runs_out;
use crate::Board;
use eframe::egui::{self, vec2, Color32, RichText, Sense, Ui};
use serde_json::Value;

pub fn usage(ui: &mut Ui, b: &mut Board) {
    crate::cards::section(
        ui,
        b,
        crate::cards::Head::new("USAGE", "Usage"),
        |_, _| {},
        |ui, b| {
            let u = b.read["usage"].clone();
            figures(ui, &u);
            ui.add_space(10.0);
            let day = b.picks.get("chart").is_some_and(|p| p == "Day");
            if day {
                crate::dayview::day(ui, b, &u);
            } else {
                ui.horizontal_wrapped(|ui| {
                    chart_pick(ui, b);
                    legend(ui, &crate::weekchart::legend(&u));
                });
                crate::weekchart::week(ui, b, &u);
            }
            ui.add_space(6.0);
            gate(ui, b, &u);
        },
    );
}

/// "Week" or "Day": which chart the card shows
pub fn chart_pick(ui: &mut Ui, b: &mut Board) {
    pick(ui, b, "chart", "Week", &["Week", "Day"], |_| vec![]); // the view only
    if b.picks.get("chart").is_some_and(|p| p == "Week") {
        b.day = None;
    }
    ui.add_space(6.0);
}

/// The week's tone, as the terminal board's weekTone: green while builds wait for the gate, red once ahead of the
/// calendar by more than the gate's points, amber when ahead, else green
pub fn tone(u: &Value) -> Tone {
    let ahead = num(u, "week_used") - num(u, "calendar");
    if u["gate_held"].as_bool() == Some(true) {
        Tone::Good
    } else if ahead > num(u, "gate_points") {
        Tone::Bad
    } else if ahead > 0.0 {
        Tone::Warn
    } else {
        Tone::Good
    }
}

/// One big figure, drawn when its column comes
type Figure<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

fn figures(ui: &mut Ui, u: &Value) {
    let window = num(u, "window");
    let used = num(u, "week_used");
    let pace = text(u, "pace").to_string();
    let reset = text(u, "week_resets").replace(" 02", "");
    let across = if ui.available_width() < 700.0 { 2 } else { 4 };
    let four: [Figure; 4] = [
        Box::new(|ui: &mut Ui| {
            figure(
                ui,
                "5-hour window",
                &format!("{window:.0} %"),
                Tone::Plain,
                None,
                |ui| {
                    small(ui, &format!("Resets {}", text(u, "window_resets")));
                },
            )
        }),
        Box::new(|ui: &mut Ui| {
            figure(
                ui,
                "This week",
                &format!("{used:.1} %"),
                Tone::Plain,
                Some((&pace, tone(u))),
                |ui| {
                    small(ui, &format!("Resets {reset}"));
                },
            )
        }),
        Box::new(|ui: &mut Ui| {
            figure(
                ui,
                "Calendar",
                &format!("{:.1} %", num(u, "calendar")),
                Tone::Plain,
                None,
                |ui| {
                    small(ui, "of the week gone");
                },
            )
        }),
        Box::new(|ui: &mut Ui| match runs_out(u) {
            Some(x) => figure(ui, "Runs out", &when(x), Tone::Bad, None, |ui| {
                small(ui, "at this week's pace")
            }),
            None => figure(ui, "Runs out", "Not this week", Tone::Good, None, |ui| {
                small(ui, "at this week's pace")
            }),
        }),
    ];
    let mut all = four.into_iter();
    for _ in 0..(4 / across) {
        ui.columns(across, |c| {
            for ui in c.iter_mut() {
                if let Some(f) = all.next() {
                    f(ui);
                }
            }
        });
    }
}

fn small(ui: &mut Ui, words: &str) {
    ui.label(RichText::new(words).font(regular(SMALL)).color(TEXT3));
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

/// Your own sessions' share and PR Watch's: what is left of the week's use after the builds, and PR Watch's line
fn who(u: &Value) -> (f64, f64) {
    let last = |k| points(&u["series"][k]).last().map(|p| p[1]).unwrap_or(0.0);
    let p = last("prwatch");
    (num(u, "week_used") - last("builds") - p, p)
}

/// The gate's choices in the terminal board's order and words (reader/gatemode.ts MODES, BuildsMay.tsx LABELS)
const MODES: [(&str, &str); 8] = [
    ("auto", "auto"),
    ("auto-daily", "auto (daily)"),
    ("whole", "the whole week"),
    ("workdays", "all but my work days"),
    ("share", "all but a fixed share"),
    ("calendar", "up to the calendar"),
    ("budget", "their own budget"),
    ("rate", "their own rate"),
];

/// What the gate lets the builds use, and what it never stops
fn gate(ui: &mut Ui, b: &mut Board, u: &Value) {
    let (s, p) = who(u);
    let mode = MODES
        .iter()
        .find(|(key, _)| *key == text(u, "gate_mode"))
        .map_or("auto", |m| m.1);
    let labels: Vec<&str> = MODES.iter().map(|m| m.1).collect();
    // wrapped: at 640 wide the sentence ran past the card and widened every card under it. A no-break space keeps a
    // number with its % and a day with its time when a line wraps
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Builds may use").color(TEXT2));
        pick(ui, b, "builds may use", mode, &labels, |picked| {
            // the gate keeps every number it holds; the pick changes the mode (gate-set.mjs)
            let key = MODES.iter().find(|m| m.1 == picked).map_or("auto", |m| m.0);
            cmd(&["gate-set", &format!("{{\"mode\":\"{key}\"}}")])
        });
        ui.label(
            RichText::new(format!(
                "Builds go on about {}, when their share reaches {:.0}\u{a0}%.",
                text(u, "gate_back").replace(' ', "\u{a0}"),
                num(u, "gate_builds")
            ))
            .color(TEXT2),
        );
    });
    let room = (100.0 - num(u, "week_used") - num(u, "gate_keep")).max(0.0);
    let reset = text(u, "week_resets")
        .replace(" 02", "")
        .replace(' ', "\u{a0}");
    for line in [
        format!(
            "You use about {:.1}\u{a0}% a work day, and {:.0}\u{a0}% stays yours. Builds get {room:.0}\u{a0}% until \
             {reset}, evenly.",
            num(u, "gate_auto_day"),
            num(u, "gate_keep")
        ),
        format!("Your sessions {s:.0}\u{a0}%, PR Watch {p:.0}\u{a0}%: the gate never stops these."),
    ] {
        ui.label(RichText::new(line).color(TEXT3));
    }
}
