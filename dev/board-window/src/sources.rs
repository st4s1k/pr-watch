// The runners' sources (specs/session-settings.md): the Source dropdown's list, what a pick really runs on, the card's
// foot with the master switches of the API credit and Antigravity, and the hover on the Source of a runner
// whose Antigravity cannot run. Twins of devboard/hooks/settings.ts (inEffect, agyRuns, onAgy).
use crate::cards::split;
use crate::controls::{flip, pick, web_link};
use crate::parts::{fill, grid};
use crate::read::text;
use crate::run::{cmd, Cmd};
use crate::settings::owner;
use crate::theme::{TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::Value;

pub const SOURCES: [(&str, &str); 3] = [
    ("subscription", "Subscription"),
    ("api", "API credit"),
    ("antigravity", "Antigravity"),
];

/// When Antigravity's refusal wait ends, if it is still ahead (the read's `antigravity_until`, seconds since 1970),
/// worded for the foot ("back at 18:41") and the hover ("until 18:41"): a time of today's date follows `at`; a time of
/// another date has its date instead ("back Fri 6 Nov 18:41"), as the wait is the week's and a bare 18:41 reads as today's
pub fn back(r: &Value, at: &str) -> Option<String> {
    when(r["antigravity_until"].as_i64()?, Timestamp::now(), &TimeZone::system(), at)
}

/// `back` for the moment `until`, seen at `now` in `zone`; the date in the form week.rs uses
fn when(until: i64, now: Timestamp, zone: &TimeZone, at: &str) -> Option<String> {
    if until <= now.as_second() {
        return None;
    }
    let end = Timestamp::from_second(until).ok()?.to_zoned(zone.clone());
    let time = end.strftime("%H:%M");
    if end.date() == now.to_zoned(zone.clone()).date() {
        Some(format!("{at}{time}"))
    } else {
        Some(format!("{} {time}", end.strftime("%a %-d %b")))
    }
}

/// Antigravity can run: its master switch is on and no refusal wait is ahead
pub fn agy_runs(r: &Value) -> bool {
    r["antigravity_on"] == true && back(r, "").is_none()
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

/// What a runner's Source says on hover while its pick, Antigravity, does not run: why its face reads Subscription, and
/// until when. It is said on the face and once for all in the foot's Antigravity line, not under every row (the
/// maintainer, 2026-10-31: "maybe it should be in the antigravity line? given that it is the same message")
pub fn source_hover(r: &Value, key: &str) -> Option<String> {
    if text(&r["settings"][key], "source") != "antigravity" {
        return None;
    }
    if r["antigravity_on"] != true {
        return Some(
            "Your pick is Antigravity. It is off for all, so this runner runs on the subscription until you turn it on."
                .to_string(),
        );
    }
    back(r, "").map(|when| {
        format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {when}.")
    })
}

/// A runner's source dropdown
pub fn source_pick(ui: &mut Ui, b: &mut Board, r: &Value, key: &str) {
    let runs = runs_on(r, text(&r["settings"][key], "source"));
    let read = SOURCES
        .iter()
        .find(|(value, _)| *value == runs)
        .map_or("", |(_, words)| *words);
    let id = format!("source {}", owner(key));
    let hover = source_hover(r, key);
    pick(ui, b, &id, read, &SOURCES.map(|(_, words)| words), &[], hover.as_deref(), |label| {
        let value = SOURCES.iter().find(|(_, w)| *w == label).map_or("", |s| s.0);
        cmd(&["set-setting", owner(key), "source", value])
    });
}

/// `api-credit on|off`, `antigravity on|off`
fn on_off(what: &str, on: bool) -> Cmd {
    cmd(&[what, if on { "on" } else { "off" }])
}

/// The card's foot: each switch in a row of its own, in a grid with its name before it and its note or link after.
/// A hairline splits it from the table over it
pub fn foot(ui: &mut Ui, b: &mut Board, r: &Value) {
    split(ui);
    grid(ui, "credit and antigravity", 3, |ui| {
        ui.label(RichText::new("API credit").color(TEXT2));
        flip(ui, b, "API credit", r["api_credit"] == true, |on| on_off("api-credit", on));
        ui.horizontal(|ui| {
            fill(ui);
            let used_up = text(&r["credit"], "used_up");
            ui.label(RichText::new(format!("Used up at {used_up}")).color(TEXT3));
            web_link(ui, "Billing", "https://platform.claude.com/settings/billing");
        });
        ui.end_row();
        ui.label(RichText::new("Antigravity").color(TEXT2));
        flip(ui, b, "antigravity", r["antigravity_on"] == true, |on| on_off("antigravity", on));
        ui.horizontal(|ui| {
            fill(ui);
            if let Some(when) = back(r, "at ") {
                ui.label(RichText::new(format!("Out of quota, back {when}")).color(TEXT3));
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
    fn the_hover_says_why_antigravity_does_not_run() {
        let ahead = Timestamp::now().as_second() + 3600;
        let when = back(&read(true, ahead), "").unwrap();
        assert_eq!(
            source_hover(&read(true, ahead), "tools"),
            Some(format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {when}."))
        );
        assert_eq!(
            source_hover(&read(false, 0), "tools").as_deref(),
            Some("Your pick is Antigravity. It is off for all, so this runner runs on the subscription until you turn it on.")
        );
        assert_eq!(source_hover(&read(true, 0), "tools"), None, "it runs");
        assert_eq!(source_hover(&read(true, ahead - 7200), "tools"), None, "a time gone");
        assert_eq!(source_hover(&read(false, 0), "bugs"), None, "another source has no hover");
    }

    #[test]
    fn the_hover_names_the_day_when_the_wait_ends_on_another() {
        let week = Timestamp::now().as_second() + 6 * 86_400; // a week's wait is never today's
        let date = Timestamp::from_second(week).unwrap().to_zoned(TimeZone::system()).strftime("%a %-d %b %H:%M");
        assert_eq!(
            source_hover(&read(true, week), "tools"),
            Some(format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {date}."))
        );
    }

    #[test]
    fn a_time_of_today_has_no_date_and_one_of_another_day_has_its_date() {
        let zone = TimeZone::get("Europe/Chisinau").unwrap();
        let now: Timestamp = "2026-10-31T00:55:00+02:00".parse().unwrap();
        let until = |at: &str| at.parse::<Timestamp>().unwrap().as_second();
        // today's date: the time alone, after "at" in the foot and after nothing in the hover
        let today = until("2026-10-31T18:41:00+02:00");
        assert_eq!(when(today, now, &zone, "at ").as_deref(), Some("at 18:41"));
        assert_eq!(when(today, now, &zone, "").as_deref(), Some("18:41"));
        // another date: the date and the time, the same in both
        let week = until("2026-11-06T18:41:42+02:00");
        assert_eq!(when(week, now, &zone, "at ").as_deref(), Some("Fri 6 Nov 18:41"));
        assert_eq!(when(week, now, &zone, "").as_deref(), Some("Fri 6 Nov 18:41"));
        // tomorrow is another date, however near
        let near = until("2026-11-01T00:10:00+02:00");
        assert_eq!(when(near, now, &zone, "at ").as_deref(), Some("Sun 1 Nov 00:10"));
        // a time gone says nothing
        assert_eq!(when(until("2026-10-30T18:41:00+02:00"), now, &zone, "at "), None);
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
