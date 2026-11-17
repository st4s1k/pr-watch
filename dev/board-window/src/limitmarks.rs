// What the picked mode's limits look like on the charts (limits.rs holds their numbers): the pause line amber and the
// go-on line green, both dashed (the terminal board's gateLine); on the Week chart also the quiet last 12 h as a faint
// band, the free moment as a thin line, the go-on ring, the week past 100 % in violet, and one tag on the percent axis
// for each limit line at now (8.5 %, a plain coloured number), kept apart. The line a gate row points at is drawn thicker.
use crate::dayscale::DayScale;
use crate::gatebox::tenth;
use crate::paths::Paths;
use crate::read::{list, num, point, points};
use crate::reader::usage::Usage;
use crate::theme::{semibold, SMALL, AMBER, BUILDS, GREEN, RED, TEXT3, VIOLET};
use crate::limits::Limits;
use crate::week::WeekAxis;
use crate::weekchart::WeekChart;
use eframe::egui::{self, pos2, Color32, Ui};
use serde_json::Value;
use egui_plot::{Line, LineStyle, MarkerShape, PlotPoints, PlotPoint, PlotTransform, PlotUi, Points, Span, Text, VLine};

const LIT: f32 = 2.5; // a lit line's width
const TAG_HIGH: f32 = 18.0; // an axis tag's height: two tags are this far apart at least

fn width(lit: Option<&str>, line: &str) -> f32 {
    if lit == Some(line) { LIT } else { 1.0 }
}

fn dashed(p: &mut PlotUi<'_>, path: Vec<[f64; 2]>, colour: Color32, width: f32) {
    p.line(Line::new("", PlotPoints::from(path)).allow_hover(false).color(colour).width(width).style(LineStyle::Dashed { length: 4.0 }));
}

/// The limits of the mode on the Week chart; `lit`: the line a gate row points at
pub fn week(p: &mut PlotUi<'_>, u: &Usage, lit: Option<&str>) {
    let l = &u.chart["limits"];
    if let Some(from) = l["quiet"].as_f64() {
        p.span(Span::new("", from..=100.0).fill(Color32::from_white_alpha(10)));
    }
    if let Some(x) = l["free"].as_f64() {
        p.vline(VLine::new("", x).color(TEXT3).width(width(lit, "free")));
    }
    for (key, colour) in [("pause", AMBER), ("go_on", GREEN)] {
        let path = points(&l[key]);
        if !path.is_empty() {
            dashed(p, path, colour, width(lit, key));
        }
    }
    if let Some(ring) = point(&l["ring"]) {
        p.points(Points::new("", vec![ring]).shape(MarkerShape::Circle).radius(5.0).filled(false).color(GREEN));
    }
    let extra = WeekChart::series(u, "extra");
    if !extra.is_empty() {
        p.line(Line::new("", PlotPoints::from(extra)).allow_hover(false).color(VIOLET).width(2.0));
        let top = Limits::top(u);
        p.text(Text::new("", PlotPoint::new(99.4, top), egui::RichText::new(WeekAxis::when(100.0)).color(TEXT3)).anchor(egui::Align2::RIGHT_TOP));
    }
}

/// The limits of the mode on a day of the Day view, cut to the day's height `high`
pub fn day(p: &mut PlotUi<'_>, d: &Value, high: f64, lit: Option<&str>) {
    for (key, colour) in [("pause", AMBER), ("go_on", GREEN)] {
        for run in DayScale::runs(&points(&d[key]), num(d, "floor"), high) {
            dashed(p, run, colour, width(lit, key));
        }
    }
}

/// An axis tag: its words, colour and the y it stands for
pub struct Tag {
    pub words: String,
    pub colour: Color32,
    pub y: f64,
}

/// One tag for each limit line the mode has, at now's x
pub fn tags(u: &Usage) -> Vec<Tag> {
    let Some(now) = WeekChart::series(u, "points").last().map(|p| p[0]) else { return vec![] };
    let l = &u.chart["limits"];
    let mut all = vec![];
    for (key, colour) in [("pause", AMBER), ("go_on", GREEN)] {
        let path = points(&l[key]);
        if path.first().zip(path.last()).is_some_and(|(a, b)| a[0] <= now && now <= b[0]) {
            let y = Paths(&path).height_at(now);
            all.push(Tag { words: format!("{} %", tenth(y)), colour, y });
        }
    }
    let step = list(&u.chart["steps"]).iter().find(|s| num(s, "from") <= now && now < num(s, "to"));
    if let Some(s) = step {
        all.push(Tag { words: format!("{} %", tenth(num(s, "y"))), colour: RED, y: num(s, "y") });
    }
    let piece = list(&u.chart["plan"]["line"]).iter().map(points).find(|q| q.first().zip(q.last()).is_some_and(|(a, b)| a[0] <= now && now <= b[0]));
    if let Some(q) = piece {
        let y = Paths(&q).height_at(now);
        all.push(Tag { words: format!("{} %", tenth(y)), colour: BUILDS, y });
    }
    all
}

/// The tags on the Y axis, left of the plot, plain coloured numbers; sorted by height and pushed apart so none covers another
pub fn axis(ui: &Ui, shown: &PlotTransform, mut all: Vec<Tag>) {
    all.sort_by(|a, b| b.y.total_cmp(&a.y));
    let frame = *shown.frame();
    let mut floor = f32::NEG_INFINITY;
    for t in &all {
        let y = shown.position_from_point_y(t.y).max(floor);
        floor = y + TAG_HIGH;
        if (frame.top()..=frame.bottom()).contains(&y) {
            let galley = ui.painter().layout_no_wrap(t.words.clone(), semibold(SMALL), t.colour);
            let at = pos2(frame.left() - galley.size().x - 4.0, y - galley.size().y / 2.0);
            ui.painter().galley(at, galley, t.colour); // no box
        }
    }
}
