// What the pointer on the week chart shows: on a day the chart offers, that day's use against what the week allowed
// it and who used how much (the terminal board's day box; the maintainer, 2026-10-29: "there's no hover on day to view
// usage split by who used what"), and that a click opens it; then the hour under the pointer, each line's value.
use crate::read::{num, point, points};
use crate::reader::usage::Usage;
use crate::theme::{
    regular, semibold, AMBER, BUILDS, GREEN, PRWATCH, SESSIONS, SMALL, TEXT, TEXT2, TEXT3,
};
use crate::usage::{swatch, tone, Swatch};
use crate::week::when;
use crate::weekchart::day_name;
use eframe::egui::{self, Label, RichText, Ui};
use serde_json::Value;

fn series(u: &Usage, key: &str) -> Vec<[f64; 2]> {
    u.series().map_or(vec![], |s| match key {
        "points" => s.points.clone(),
        "builds" => s.builds.clone(),
        _ => s.prwatch.clone(),
    })
}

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
            for (name, value, colour) in [
                ("Week used", p[1], tone(u).colour()),
                ("Builds", y("builds"), BUILDS),
                ("PR Watch", y("prwatch"), PRWATCH),
            ] {
                ui.label(RichText::new(name).font(regular(SMALL)).color(colour));
                ui.label(
                    RichText::new(format!("{value:.1} %"))
                        .font(semibold(SMALL))
                        .color(TEXT),
                );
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

/// A day's use, "11.3 % used, 2.4 % under the 13.7 % allowed", and who used how much: the terminal board's day box
pub fn day_split(ui: &mut Ui, u: &Usage, d: &Value) {
    let used = points(&d["used"]).last().map(|p| p[1]).unwrap_or(0.0);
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
