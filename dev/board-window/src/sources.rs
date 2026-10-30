// The runners' sources (specs/session-settings.md): the Source dropdown's list, what a pick really runs on, the card's
// foot with the master switches of the API credit, the cloud and Antigravity, and the line under a runner whose
// Antigravity cannot run. Twins of devboard/hooks/settings.ts (inEffect, agyRuns, onAgy).
use crate::cards::split;
use crate::controls::{flip, pick, web_link};
use crate::parts::{fill, grid};
use crate::read::text;
use crate::run::{cmd, Cmd};
use crate::settings::owner;
use crate::theme::{regular, BODY, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{Align, Align2, Layout, Pos2, RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::Value;

pub const SOURCES: [(&str, &str); 4] = [
    ("subscription", "Subscription"),
    ("api", "API credit"),
    ("cloud", "Cloud"),
    ("antigravity", "Antigravity"),
];

/// The line under a source that is picked but does not run, in dim text
pub const LINE_HIGH: f32 = 16.0;

/// "HH:MM" of the time Antigravity's refusal wait ends at, when it is ahead (the read's `antigravity_until`, seconds
/// since 1970)
pub fn back(r: &Value) -> Option<String> {
    let until = r["antigravity_until"].as_i64()?;
    if until <= Timestamp::now().as_second() {
        return None;
    }
    let at = Timestamp::from_second(until).ok()?;
    Some(at.to_zoned(TimeZone::system()).strftime("%H:%M").to_string())
}

/// Antigravity can run: its master switch is on and no refusal wait is ahead
pub fn agy_runs(r: &Value) -> bool {
    r["antigravity_on"] == true && back(r).is_none()
}

/// A runner (its key in the settings, "" for the features runner) picked Antigravity and it runs
pub fn on_agy(r: &Value, settings_key: &str) -> bool {
    text(&r["settings"][settings_key], "source") == "antigravity" && agy_runs(r)
}

/// What a runner's pick runs on: Antigravity only while it can run, else the subscription
fn runs_on<'a>(r: &Value, pick: &'a str) -> &'a str {
    if pick == "antigravity" && !agy_runs(r) {
        "subscription"
    } else {
        pick
    }
}

/// The line under the source while Antigravity is picked but off for all, in the words of "API credit is off for all:
/// back to it when on"; while a refusal wait runs, the time it ends at
pub fn source_line(r: &Value, key: &str) -> Option<String> {
    if text(&r["settings"][key], "source") != "antigravity" {
        return None;
    }
    if r["antigravity_on"] != true {
        return Some("Antigravity is off for all: back to it when on".to_string());
    }
    back(r).map(|hm| format!("Antigravity is out of quota: back to it at {hm}"))
}

/// The line, painted and not laid out: it is wider than its column and must not widen it
pub fn paint_line(ui: &Ui, line: &str, at: Pos2, align: Align2) {
    let paint = ui.ctx().layer_painter(ui.layer_id());
    paint.text(at, align, line, regular(BODY), TEXT3);
}

/// A row taller than its controls keeps them at the top, centred in `high`, where a row of that height has them
pub fn top(ui: &mut Ui, tall: bool, high: f32, add: impl FnOnce(&mut Ui)) {
    if tall {
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(high);
                add(ui)
            })
        });
    } else {
        add(ui)
    }
}

/// A runner's source dropdown
pub fn source_pick(ui: &mut Ui, b: &mut Board, r: &Value, key: &str) {
    let runs = runs_on(r, text(&r["settings"][key], "source"));
    let read = SOURCES
        .iter()
        .find(|(value, _)| *value == runs)
        .map_or("", |(_, words)| *words);
    let id = format!("source {}", owner(key));
    pick(ui, b, &id, read, &SOURCES.map(|(_, words)| words), &[], |label| {
        let value = SOURCES.iter().find(|(_, w)| *w == label).map_or("", |s| s.0);
        cmd(&["set-setting", owner(key), "source", value])
    });
}

/// `api-credit on|off`, `cloud on|off`, `antigravity on|off`
fn on_off(what: &str, on: bool) -> Cmd {
    cmd(&[what, if on { "on" } else { "off" }])
}

/// The card's foot: each switch in a row of its own, in a grid with its name before it and its note or link after: a
/// wrapped row parted Cloud from its Usage link. A hairline splits it from the table over it
pub fn foot(ui: &mut Ui, b: &mut Board, r: &Value) {
    split(ui);
    grid(ui, "credit and cloud", 3, |ui| {
        ui.label(RichText::new("API credit").color(TEXT2));
        flip(ui, b, "API credit", r["api_credit"] == true, |on| on_off("api-credit", on));
        ui.horizontal(|ui| {
            fill(ui);
            let used_up = text(&r["credit"], "used_up");
            ui.label(RichText::new(format!("Used up at {used_up}")).color(TEXT3));
            web_link(ui, "Billing", "https://platform.claude.com/settings/billing");
        });
        ui.end_row();
        ui.label(RichText::new("Cloud").color(TEXT2));
        flip(ui, b, "cloud", r["cloud_on"] == true, |on| on_off("cloud", on));
        ui.horizontal(|ui| {
            fill(ui);
            web_link(ui, "Usage", "https://claude.ai/settings/usage");
        });
        ui.end_row();
        ui.label(RichText::new("Antigravity").color(TEXT2));
        flip(ui, b, "antigravity", r["antigravity_on"] == true, |on| on_off("antigravity", on));
        ui.horizontal(|ui| {
            fill(ui);
            if let Some(hm) = back(r) {
                ui.label(RichText::new(format!("Out of quota, back at {hm}")).color(TEXT3));
            }
        });
        ui.end_row();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(on: bool, until: i64) -> Value {
        json!({"settings": {"tools": {"source": "antigravity"}, "bugs": {"source": "api"}},
               "antigravity_on": on, "antigravity_until": until})
    }

    #[test]
    fn the_line_says_why_antigravity_does_not_run() {
        let ahead = Timestamp::now().as_second() + 3600;
        let hm = back(&read(true, ahead)).unwrap();
        assert_eq!(source_line(&read(true, ahead), "tools"), Some(format!("Antigravity is out of quota: back to it at {hm}")));
        assert_eq!(source_line(&read(false, 0), "tools").as_deref(), Some("Antigravity is off for all: back to it when on"));
        assert_eq!(source_line(&read(true, 0), "tools"), None, "it runs");
        assert_eq!(source_line(&read(true, ahead - 7200), "tools"), None, "a time gone");
        assert_eq!(source_line(&read(false, 0), "bugs"), None, "another source has no line");
    }

    #[test]
    fn a_lane_is_on_antigravity_only_when_it_runs() {
        let ahead = Timestamp::now().as_second() + 3600;
        assert!(on_agy(&read(true, 0), "tools"));
        assert!(!on_agy(&read(true, ahead), "tools"));
        assert!(!on_agy(&read(false, 0), "tools"));
        assert!(!on_agy(&read(true, 0), "bugs"));
    }
}
