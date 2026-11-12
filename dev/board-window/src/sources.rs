// The runners' sources (specs/session-settings.md): the Source dropdown's list, what a pick really runs on, the card's
// foot with the master switches of the API credit and Antigravity, and the hover on the Source of a runner
// whose Antigravity cannot run. Twin of devboard/hooks/settings.ts (inEffect); the runners' gate has its own read of the same rule (loops/gate.rs).
use crate::cards::split;
use crate::controls::{flip, pick, web_link};
use crate::parts::{fill, grid};
use crate::read::quota as quota_of;
use crate::reader::settings::{Settings, Source, JOBS};
use crate::reader::when;
use crate::run::{cmd, Cmd};
use crate::settings::{owner, red_pick};
use crate::theme::{RED, TEXT2, TEXT3};
use crate::{quota, Board};
use eframe::egui::{Label, RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;

pub const SOURCES: [(Source, &str, &str); 3] = [
    (Source::Subscription, "subscription", "Subscription"),
    (Source::Api, "api", "API credit"),
    (Source::Antigravity, "antigravity", "Antigravity"),
];

/// When Antigravity's refusal wait ends, if it is still ahead (the read's `antigravity_until`, seconds since 1970),
/// worded for the foot ("back at 18:41") and the hover ("until 18:41"): a time of today's date follows `at`; a time of
/// another date has its date instead ("back Fri 6 Nov 18:41"), as the wait is the week's and a bare 18:41 reads as today's
pub fn back(s: &Settings, at: &str) -> Option<String> {
    when::back(s.antigravity_until.clone().ok()??, Timestamp::now(), &TimeZone::system(), at)
}

/// Antigravity can run: its master switch is on and no refusal wait is ahead
pub fn agy_runs(s: &Settings) -> bool {
    s.antigravity_on && back(s, "").is_none()
}

/// A runner (its key in the settings, "" for the features runner) picked Antigravity and it runs
pub fn on_agy(s: &Settings, settings_key: &str) -> bool {
    picked(s, settings_key) == Some(Source::Antigravity) && agy_runs(s)
}

/// The source a runner or job picked; none when it is unreadable
fn picked(s: &Settings, key: &str) -> Option<Source> {
    if JOBS.iter().any(|(k, ..)| *k == key) {
        return s.jobs.get(key)?.source.clone().ok();
    }
    s.lanes.get(key)?.source.clone().ok()
}

/// What a runner's pick runs on: Antigravity only while it can run, else the subscription
fn runs_on(s: &Settings, pick: Source) -> Source {
    if pick == Source::Antigravity && !agy_runs(s) {
        Source::Subscription
    } else {
        pick
    }
}

/// What a runner's Source says on hover while its pick, Antigravity, does not run: why its face reads Subscription, and
/// until when. It is said on the face and once for all in the foot's Antigravity line, not under every row (the
/// maintainer, 2026-10-31: "maybe it should be in the antigravity line? given that it is the same message")
pub fn source_hover(s: &Settings, key: &str) -> Option<String> {
    if picked(s, key) != Some(Source::Antigravity) {
        return None;
    }
    if !s.antigravity_on {
        return Some(
            "Your pick is Antigravity. It is off for all, so this runner runs on the subscription until you turn it on."
                .to_string(),
        );
    }
    back(s, "").map(|when| {
        format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {when}.")
    })
}

/// A runner's source dropdown; a source it does not know is shown red as it is stored, with the reason on hover
pub fn source_pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str) {
    let id = format!("source {}", owner(key));
    let run = |label: &str| {
        let value = SOURCES.iter().find(|(_, _, w)| *w == label).map_or("", |s| s.1);
        cmd(&["set-setting", owner(key), "source", value])
    };
    let words = SOURCES.map(|(_, _, words)| words);
    let own = if JOBS.iter().any(|(k, ..)| *k == key) {
        s.jobs.get(key).map(|j| j.source.clone()).unwrap_or(Ok(Source::Api))
    } else {
        s.lanes.get(key).map(|l| l.source.clone()).unwrap_or(Ok(Source::Api))
    };
    match own {
        Ok(source) => {
            let read = SOURCES.iter().find(|(v, ..)| *v == runs_on(s, source)).map_or("", |(.., words)| *words);
            pick(ui, b, &id, read, &words, &[], source_hover(s, key).as_deref(), run);
        }
        Err(why) => red_pick(ui, b, &id, &why, &words, run),
    }
}

/// `api-credit on|off`, `antigravity on|off`
fn on_off(what: &str, on: bool) -> Cmd {
    cmd(&[what, if on { "on" } else { "off" }])
}

/// A note in red, one line, its words on hover
fn red_note(ui: &mut Ui, why: &str) {
    ui.add(Label::new(RichText::new(why).color(RED)).truncate()).on_hover_text(why);
}

/// The card's foot: each switch in a row of its own, in a grid with its name before it and its note or link after.
/// A hairline splits it from the table over it
pub fn foot(ui: &mut Ui, b: &mut Board, s: &Settings) {
    split(ui);
    grid(ui, "credit and antigravity", 3, |ui| {
        ui.label(RichText::new("API credit").color(TEXT2));
        flip(ui, b, "API credit", s.api_credit, |on| on_off("api-credit", on));
        ui.horizontal(|ui| {
            fill(ui);
            match &s.used_up {
                Ok(Some(at)) => {
                    ui.label(RichText::new(format!("Used up at {at}")).color(TEXT3));
                }
                Ok(None) => {}
                Err(why) => red_note(ui, why),
            }
            web_link(ui, "Billing", "https://platform.claude.com/settings/billing");
        });
        ui.end_row();
        ui.label(RichText::new("Antigravity").color(TEXT2));
        flip(ui, b, "antigravity", s.antigravity_on, |on| on_off("antigravity", on));
        ui.horizontal(|ui| {
            fill(ui);
            match (&s.antigravity_until, back(s, "at ")) {
                (Err(why), _) => red_note(ui, why),
                (Ok(_), Some(when)) => {
                    ui.label(RichText::new(format!("Out of quota, back {when}")).color(TEXT3));
                }
                (Ok(_), None) => {}
            }
            quota::link(ui, &quota_of(&b.read));
        });
        ui.end_row();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(on: bool, until: i64) -> Settings {
        let mut s = Settings { antigravity_on: on, antigravity_until: Ok(Some(until).filter(|u| *u != 0)), ..Settings::default() };
        s.lanes.get_mut("tools").unwrap().source = Ok(Source::Antigravity);
        s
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
    fn a_lane_is_on_antigravity_only_when_it_runs() {
        let ahead = Timestamp::now().as_second() + 3600;
        assert!(on_agy(&read(true, 0), "tools"));
        assert!(!on_agy(&read(true, ahead), "tools"));
        assert!(!on_agy(&read(false, 0), "tools"));
        assert!(!on_agy(&read(true, 0), "bugs"));
    }
}
