// What the pointer on the week chart shows: on a day the chart offers, that day's use against what the week allowed
// it and who used how much (the terminal board's day box; the maintainer, 2026-10-29: "there's no hover on day to view
// usage split by who used what"), and that a click opens it; then the hour under the pointer, each line's value, and a
// reset of the week near it.
use crate::read::{num, point, points};
use crate::reader::usage::Usage;
use crate::theme::{
    regular, semibold, AMBER, BUILDS, GREEN, PRWATCH, SESSIONS, SMALL, TEXT, TEXT2, TEXT3,
};
use crate::usage::{swatch, tone, Swatch};
use crate::week::when;
use crate::weekchart::{day_name, series};
use crate::gatebox::tenth;
use crate::paths::height_at;
use eframe::egui::{self, Label, RichText, Ui};
use serde_json::Value;

/// The pointer's day, when the chart offers it: its use against what the week allowed it and who used how much; then
/// the hour under the pointer: when, and each line's value in its colour
pub fn hover(ui: &mut Ui, u: &Usage, x: f64, day: Option<&Value>) {
    if let Some(d) = day {
        day_split(ui, u, d);
        ui.separator();
    }
    let at = |k| {
        series(u, k)
            .into_iter()
            .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
    };
    let Some(p) = at("points").filter(|p| (p[0] - x).abs() < 1.0) else {
        ui.add(Label::new(RichText::new(when(x)).font(semibold(SMALL)).color(TEXT)).extend()); // one line
        return;
    };
    let y = |k| at(k).map(|q| q[1]).unwrap_or(0.0);
    ui.add(Label::new(RichText::new(when(p[0])).font(semibold(SMALL)).color(TEXT)).extend());
    egui::Grid::new("chart point")
        .num_columns(2)
        .spacing([12.0, 2.0])
        .show(ui, |ui| {
            let yours = (p[1] - y("builds") - y("prwatch")).max(0.0); // the week's use that is neither
            let mut rows = vec![
                ("Week used", format!("{:.1} %", p[1]), tone(u).colour()),
                ("Builds", format!("{:.1} %", y("builds")), BUILDS),
                ("Your sessions", format!("{yours:.1} %"), SESSIONS),
                ("PR Watch", format!("{:.1} %", y("prwatch")), PRWATCH),
            ];
            rows.extend(reset_row(u, x).map(|levels| ("Reset", levels, TEXT2)));
            rows.extend(limit_rows(u, x));
            for (name, value, colour) in rows {
                ui.label(RichText::new(name).font(regular(SMALL)).color(colour));
                ui.label(RichText::new(value).font(semibold(SMALL)).color(TEXT));
                ui.end_row();
            }
        });
    if day.is_some() {
        ui.label(
            RichText::new("Click to open this day")
                .font(regular(SMALL))
                .color(TEXT3),
        );
    }
}

/// The reset within 1 % of the week of `x`: the week's level before and after it, "80 % to 32 %"; "≈ " first when the
/// levels are worked out from the logs, not read
fn reset_row(u: &Usage, x: f64) -> Option<String> {
    let fall = u.series()?.falls.iter().find(|f| (f.x - x).abs() < 1.0)?;
    Some(format!("{}{:.0} % to {:.0} %", if fall.estimate { "≈ " } else { "" }, fall.before, fall.after))
}

/// The mode's limits at `x`, one row each: the line's height with the setting it comes from, and the moments the quiet
/// hours, the free time and the ring give
fn limit_rows(u: &Usage, x: f64) -> Vec<(&'static str, String, egui::Color32)> {
    let (l, g) = (&u.chart["limits"], &u.gate);
    let at = |key: &str| Some(points(&l[key])).filter(|p| p.first().zip(p.last()).is_some_and(|(a, b)| a[0] <= x && x <= b[0]));
    let mut rows = vec![];
    if let Some(path) = at("pause") {
        rows.push(("Pause", format!("{} % · Ahead at most {} %", tenth(height_at(&path, x)), tenth(g.points)), AMBER));
    }
    if let Some(path) = at("go_on") {
        rows.push(("Go on", format!("{} % · Lower to go on {} %", tenth(height_at(&path, x)), tenth(g.gap)), GREEN));
    }
    if let Some(from) = l["quiet"].as_f64() {
        rows.push(("No pause", format!("from {}", when(from)), TEXT2));
    }
    if let Some(from) = l["free"].as_f64() {
        rows.push(("No limit", format!("from {}", when(from)), TEXT2));
    }
    if let Some(ring) = point(&l["ring"]) {
        rows.push(("Builds go on", when(ring[0]), GREEN));
    }
    rows
}

/// A day's use, "11.3 % used, 2.4 % under the 13.7 % allowed", and who used how much: the terminal board's day box
pub fn day_split(ui: &mut Ui, u: &Usage, d: &Value) {
    // the day's use by its climbs (the table's "All"); the level's end less its start only when the day has no who
    let used = d["who"]["total"]["all"]
        .as_f64()
        .or_else(|| points(&d["used"]).last().map(|p| p[1]))
        .unwrap_or(0.0);
    let allowed = point(&d["allowed"][1]).map(|p| p[1]).unwrap_or(0.0);
    let (diff, over) = ((used - allowed).abs(), used > allowed);
    ui.label(
        RichText::new(day_name(u, d))
            .font(semibold(SMALL))
            .color(TEXT),
    );
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(
            RichText::new(format!("{used:.1} % used,"))
                .font(regular(SMALL))
                .color(TEXT2),
        );
        let (words, colour) = if over {
            ("over", AMBER)
        } else {
            ("under", GREEN)
        };
        ui.label(
            RichText::new(format!("{diff:.1} % {words}"))
                .font(semibold(SMALL))
                .color(colour),
        );
        ui.label(
            RichText::new(format!("the {allowed:.1} % allowed"))
                .font(regular(SMALL))
                .color(TEXT2),
        );
    });
    let total = &d["who"]["total"];
    egui::Grid::new(("day split", num(d, "start") as i64))
        .num_columns(2)
        .spacing([12.0, 2.0])
        .show(ui, |ui| {
            for (name, key, colour) in [
                ("Builds", "builds", BUILDS),
                ("Your sessions", "sessions", SESSIONS),
                ("PR Watch", "prwatch", PRWATCH),
            ] {
                ui.horizontal(|ui| {
                    swatch(ui, &Swatch::band(name, colour));
                    ui.label(RichText::new(name).font(regular(SMALL)).color(TEXT2));
                });
                ui.label(
                    RichText::new(format!("{:.1} %", num(total, key)))
                        .font(semibold(SMALL))
                        .color(TEXT),
                );
                ui.end_row();
            }
        });
}
