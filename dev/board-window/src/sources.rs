use crate::cards::{section, Head};
use crate::controls::{web_link, Controls};
use crate::orders::OrdersTable;
use crate::parts::{fill, grid};
use crate::reader::settings::{Settings, Source, JOBS};
use crate::reader::sources::Step;
use crate::reader::when::When;
use crate::run::{cmd, Cmd};
use crate::session::chain::{Chain, ChainSources};
use crate::session::masters::Masters;
use crate::settings::{owner, red_pick};
use crate::theme::{Tone, RED, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{Label, RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;

pub struct Sources;

impl Sources {
    pub const ALL: [(Source, &str, &str); 4] = [
        (Source::Order, "order", "Order"),
        (Source::Subscription, "subscription", "Subscription"),
        (Source::Api, "api", "API credit"),
        (Source::Antigravity, "antigravity", "Antigravity"),
    ];

    fn short(step: Step) -> &'static str {
        step.label().trim_start_matches("Antigravity ")
    }

    fn step_back(s: &Settings, step: Step, at: &str) -> Option<String> {
        When::back(
            s.rest_of(step).until.ok()??,
            Timestamp::now(),
            &TimeZone::system(),
            at,
        )
    }

    pub fn back(s: &Settings, at: &str) -> Option<String> {
        let now = Timestamp::now().as_second();
        let first = Step::AGY
            .iter()
            .filter_map(|step| s.rest_of(*step).ahead(now))
            .min()?;
        When::back(first, Timestamp::now(), &TimeZone::system(), at)
    }

    pub fn rest_notes(s: &Settings) -> Vec<String> {
        Step::AGY
            .iter()
            .filter_map(|step| {
                let when = Self::step_back(s, *step, "")?;
                let name = Self::short(*step);
                Some(match s.rest_of(*step).why.as_str() {
                    "" => format!("{name} refused, back {when}"),
                    why => format!("{name} refused, {why}, back {when}"),
                })
            })
            .collect()
    }

    pub fn no_key_notes(s: &Settings) -> Vec<String> {
        if !s.antigravity_on {
            return vec![];
        }
        let mut notes: Vec<String> = vec![];
        for step in s.orders.plan.iter().chain(&s.orders.build) {
            let note = format!("{}, no key in the keychain", Self::short(*step));
            if s.agy.keys.shown_missing(step) && !notes.contains(&note) {
                notes.push(note);
            }
        }
        notes
    }

    fn stage_settings(s: &Settings, key: &str, stage: &str) -> crate::session::Settings {
        if JOBS.iter().any(|(k, ..)| *k == key) {
            return match s.jobs.get(key) {
                Some(j) => crate::session::Settings {
                    model: j.model.as_deref().unwrap_or("").to_string(),
                    effort: j.effort.as_deref().unwrap_or("").to_string(),
                    flows: String::new(),
                },
                None => crate::session::Settings::default(),
            };
        }
        let Some(lane) = s.lanes.get(key) else {
            return crate::session::Settings::default();
        };
        let cell = if stage == "plan" {
            &lane.plan
        } else {
            &lane.build
        };
        crate::session::Settings {
            model: cell.model.as_deref().unwrap_or("").to_string(),
            effort: cell.effort.as_deref().unwrap_or("").to_string(),
            flows: String::new(),
        }
    }

    pub fn off_subscription(s: &Settings, settings_key: &str) -> bool {
        let on = |orders: &[Step], pick: Source, row: &crate::session::Settings, label: &str| {
            Self::runs_on(s, orders, pick, row, label) != Source::Subscription
        };
        let Some(pick) = Self::picked(s, settings_key) else {
            return false;
        };
        if JOBS.iter().any(|(k, ..)| *k == settings_key) {
            let stage = Chain::stage(settings_key);
            return on(
                s.orders.of(stage),
                pick,
                &Self::stage_settings(s, settings_key, stage),
                settings_key,
            );
        }
        on(
            &s.orders.plan,
            pick,
            &Self::stage_settings(s, settings_key, "plan"),
            "plan",
        ) && on(
            &s.orders.build,
            pick,
            &Self::stage_settings(s, settings_key, "build"),
            "build",
        )
    }

    fn api_runs(s: &Settings) -> bool {
        s.api_credit
            && !matches!(s.used_up, Ok(Some(at)) if Timestamp::now().as_second() < at + 3600)
    }

    fn picked(s: &Settings, key: &str) -> Option<Source> {
        if JOBS.iter().any(|(k, ..)| *k == key) {
            return s.jobs.get(key)?.source.clone().ok();
        }
        s.lanes.get(key)?.source.clone().ok()
    }

    fn runs_on(
        s: &Settings,
        orders: &[Step],
        pick: Source,
        row: &crate::session::Settings,
        label: &str,
    ) -> Source {
        let masters = Masters {
            api: s.api_credit,
            agy: s.antigravity_on,
        };
        let src = ChainSources {
            order: orders,
            cat: &s.agy,
            excluded: &s.orders.excluded,
            equal: &s.orders.equal,
            company: false,
            keys: s.agy.keys,
        };
        let steps = Chain::of(&src, pick, masters, row, label);
        match Chain::first_ready(&steps, |step| match step {
            Step::Api => Self::api_runs(s),
            Step::Agy(..) => s.antigravity_on && Self::step_back(s, *step, "").is_none(),
            Step::Subscription => true,
        }) {
            Some(Step::Api) => Source::Api,
            Some(Step::Agy(..)) => Source::Antigravity,
            _ => Source::Subscription,
        }
    }

    pub fn hover(s: &Settings, key: &str) -> Option<String> {
        if Self::picked(s, key) != Some(Source::Antigravity) {
            return None;
        }
        if !s.antigravity_on {
            return Some(
                "Your pick is Antigravity. It is off for all, so this runner runs on the subscription until you turn it on."
                    .to_string(),
            );
        }
        Self::back(s, "").filter(|_| !Self::off_subscription(s, key)).map(|when| {
            format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {when}.")
        })
    }

    pub fn pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str) {
        let id = format!("source {}", owner(key));
        let run = |label: &str| {
            let value = Self::ALL
                .iter()
                .find(|(_, _, w)| *w == label)
                .map_or("", |s| s.1);
            cmd(&["set-setting", owner(key), "source", value])
        };
        let words = Self::ALL.map(|(_, _, words)| words);
        let own = if JOBS.iter().any(|(k, ..)| *k == key) {
            s.jobs
                .get(key)
                .map(|j| j.source.clone())
                .unwrap_or(Ok(Source::Order))
        } else {
            s.lanes
                .get(key)
                .map(|l| l.source.clone())
                .unwrap_or(Ok(Source::Order))
        };
        match own {
            Ok(source) => {
                let is_job = JOBS.iter().any(|(k, ..)| *k == key);
                let stage = if is_job { Chain::stage(key) } else { "build" };
                let label = if is_job { key } else { "build" };
                let shown = if source == Source::Order {
                    source
                } else {
                    Self::runs_on(
                        s,
                        s.orders.of(stage),
                        source,
                        &Self::stage_settings(s, key, stage),
                        label,
                    )
                };
                let read = Self::ALL
                    .iter()
                    .find(|(v, ..)| *v == shown)
                    .map_or("", |(.., words)| *words);
                Controls::pick(
                    ui,
                    b,
                    &id,
                    read,
                    &words,
                    &[],
                    Self::hover(s, key).as_deref(),
                    run,
                );
            }
            Err(why) => red_pick(ui, b, &id, &why, &words, run),
        }
    }

    fn on_off(what: &str, on: bool) -> Cmd {
        cmd(&[what, if on { "on" } else { "off" }])
    }

    pub(crate) fn red_note(ui: &mut Ui, why: &str) {
        ui.add(Label::new(RichText::new(why).color(RED)).truncate())
            .on_hover_text(why);
    }

    pub fn card(ui: &mut Ui, b: &mut Board) {
        section(
            ui,
            b,
            false,
            Head::new("SOURCES", "Sources"),
            |_, _| {},
            |ui, b| {
                let s = crate::read::settings(&b.read);
                Self::switches(ui, b, &s);
                OrdersTable::draw(ui, b, &s);
            },
        );
    }

    fn used_up_note(at: i64) -> String {
        let (now, zone) = (Timestamp::now(), TimeZone::system());
        let said = When::ends(Timestamp::from_second(at).unwrap_or(now), now, &zone, "at ");
        match When::back(at + 3600, now, &zone, "at ") {
            Some(again) => format!(
                "Used up {said}, tries again {again}\nSessions run on the subscription meanwhile."
            ),
            None => format!("Used up {said}"),
        }
    }

    fn off_note(at: i64) -> String {
        let (now, zone) = (Timestamp::now(), TimeZone::system());
        let said = When::ends(Timestamp::from_second(at).unwrap_or(now), now, &zone, "at ");
        format!(
            "Switched off {said}\nAn Antigravity Gemini API session ran on the Google sign-in. Check the key, then turn it on."
        )
    }

    fn switches(ui: &mut Ui, b: &mut Board, s: &Settings) {
        grid(ui, "credit and antigravity", 3, |ui| {
            ui.label(RichText::new("API credit").color(TEXT2));
            Controls::flip(ui, b, "API credit", s.api_credit, |on| {
                Self::on_off("api-credit", on)
            });
            ui.horizontal(|ui| {
                fill(ui);
                match &s.used_up {
                    Ok(Some(at)) => {
                        ui.label(RichText::new(Self::used_up_note(*at)).color(TEXT3));
                    }
                    Ok(None) => {}
                    Err(why) => Self::red_note(ui, why),
                }
                web_link(
                    ui,
                    "Billing",
                    "https://platform.claude.com/settings/billing",
                );
            });
            ui.end_row();
            ui.label(RichText::new("Antigravity").color(TEXT2));
            Controls::flip(ui, b, "antigravity", s.antigravity_on, |on| {
                Self::on_off("antigravity", on)
            });
            ui.horizontal(|ui| {
                fill(ui);
                let unread: Vec<String> = Step::AGY
                    .iter()
                    .filter_map(|step| s.rest_of(*step).until.err())
                    .collect();
                if !unread.is_empty() {
                    ui.vertical(|ui| {
                        for why in &unread {
                            Self::red_note(ui, why);
                        }
                    });
                    return;
                }
                let notes = Self::no_key_notes(s)
                    .into_iter()
                    .chain(Self::rest_notes(s))
                    .collect::<Vec<_>>();
                if !notes.is_empty() {
                    ui.vertical(|ui| {
                        for note in notes {
                            ui.label(RichText::new(note).color(TEXT3));
                        }
                    });
                } else if let (false, Ok(Some(at))) = (s.antigravity_on, &s.antigravity_off_at) {
                    ui.label(RichText::new(Self::off_note(*at)).color(Tone::Warn.colour()));
                }
            });
            ui.end_row();
        });
    }
}

#[cfg(test)]
#[path = "tests/sources.rs"]
mod tests;
