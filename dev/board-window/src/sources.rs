use crate::cards::{section, Head};
use crate::controls::{web_link, Controls};
use crate::orders::OrdersTable;
use crate::parts::{fill, grid};
use crate::reader::settings::{Settings, Source, JOBS, LANES};
use crate::reader::sources::Step;
use crate::reader::when::When;
use crate::run::{cmd, Cmd};
use crate::session::chain::Chain;
use crate::settings::{owner, red_pick};
use crate::Board;
use eframe::egui::{Label, RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_ui::theme::{self, Tone};

type Base = (
    crate::session::Settings,
    Vec<(Step, crate::session::Settings)>,
);

pub struct Sources;

impl Sources {
    pub const ORDER_LABEL: &str = "Auto";

    pub const ALL: [(Source, &str, &str); 4] = [
        (Source::Order, "order", Self::ORDER_LABEL),
        (Source::Subscription, "subscription", "Claude subscription"),
        (Source::Api, "api", "Claude API credit"),
        (Source::Antigravity, "antigravity", "Antigravity"),
    ];

    pub(crate) fn short(step: Step) -> &'static str {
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

    fn step_rest_note(s: &Settings, step: Step) -> Option<String> {
        if step == Step::Api {
            let at = s.used_up.as_ref().ok().copied()??;
            let when = When::back(at + 3600, Timestamp::now(), &TimeZone::system(), "")?;
            return Some(format!("used up, back {when}"));
        }
        let when = Self::step_back(s, step, "")?;
        Some(match s.rest_of(step).why.as_str() {
            "" => format!("refused, back {when}"),
            why => format!("refused, {why}, back {when}"),
        })
    }

    fn step_no_key(s: &Settings, step: Step) -> Option<&'static str> {
        (s.antigravity_on && s.agy.keys.shown_missing(&step)).then_some("no key in the keychain")
    }

    fn master_off(s: &Settings, step: Step) -> bool {
        match step {
            Step::Agy(..) => !s.antigravity_on,
            Step::Api => !s.api_credit,
            Step::Subscription => false,
        }
    }

    fn before_in_use(s: &Settings, step: Step, active: Step) -> bool {
        let order = s.orders.of("build");
        let Some(pos) = order.iter().position(|x| *x == step) else {
            return false;
        };
        order
            .iter()
            .position(|x| *x == active)
            .is_none_or(|active_pos| pos < active_pos)
    }

    pub fn in_use(s: &Settings) -> Step {
        let base = Self::stage_settings(s, "", "build");
        s.first_step_for(
            Source::Order,
            "build",
            &base.0,
            &base.1,
            "build",
            Timestamp::now(),
        )
        .0
    }

    pub fn builds_label(s: &Settings) -> String {
        format!("Builds: {}", Self::in_use(s).short_name())
    }

    pub fn builds_hover(s: &Settings) -> Vec<String> {
        let now = Timestamp::now();
        let mut lines = Vec::with_capacity(LANES.len() + JOBS.len());
        for &(key, id) in &LANES {
            let step = s.first_step(key, "build", "M", now).0;
            lines.push(format!("{id}: {}", step.short_name()));
        }
        for &(key, name, stage) in &JOBS {
            let step = s.first_step(key, stage, "M", now).0;
            lines.push(format!("{name}: {}", step.short_name()));
        }
        lines
    }

    pub fn note_of(s: &Settings, step: Step) -> Option<String> {
        let active = Self::in_use(s);
        if step == active {
            return Some("in use".into());
        }
        if let Some(rest) = Self::step_rest_note(s, step) {
            return Some(rest);
        }
        if let Some(why) = Self::step_no_key(s, step) {
            return Some(why.into());
        }
        if Self::master_off(s, step) && Self::before_in_use(s, step, active) {
            return Some("off".into());
        }
        None
    }

    pub fn rest_notes(s: &Settings) -> Vec<String> {
        Step::AGY
            .iter()
            .filter_map(|step| {
                let note = Self::step_rest_note(s, *step)?;
                Some(format!("{} {note}", Self::short(*step)))
            })
            .collect()
    }

    pub fn no_key_notes(s: &Settings) -> Vec<String> {
        let mut notes: Vec<String> = vec![];
        for step in s.orders.plan.iter().chain(&s.orders.build) {
            if let Some(why) = Self::step_no_key(s, *step) {
                let note = format!("{}, {why}", Self::short(*step));
                if !notes.contains(&note) {
                    notes.push(note);
                }
            }
        }
        notes
    }

    fn stage_settings(s: &Settings, key: &str, stage: &str) -> Base {
        if JOBS.iter().any(|(k, ..)| *k == key) {
            let Some(j) = s.jobs.get(key) else {
                return (crate::session::Settings::default(), vec![]);
            };
            let cells = j.cells();
            let row = cells
                .iter()
                .find_map(|(step, cell)| (*step == Step::Subscription).then(|| cell.clone()))
                .unwrap_or_default();
            return (row, cells);
        }
        let Some(lane) = s.lanes.get(key) else {
            return (crate::session::Settings::default(), vec![]);
        };
        let cells = lane.cells(&s.by_size, stage, "M");
        let row = cells
            .iter()
            .find_map(|(step, cell)| (*step == Step::Subscription).then(|| cell.clone()))
            .unwrap_or_default();
        (row, cells)
    }

    pub fn off_subscription(s: &Settings, settings_key: &str) -> bool {
        if Self::picked(s, settings_key).is_none() {
            return false;
        }
        let now = Timestamp::now();
        if JOBS.iter().any(|(k, ..)| *k == settings_key) {
            return s
                .first_step(settings_key, Chain::stage(settings_key), "M", now)
                .0
                != Step::Subscription;
        }
        s.first_step(settings_key, "plan", "M", now).0 != Step::Subscription
            && s.first_step(settings_key, "build", "M", now).0 != Step::Subscription
    }

    fn picked(s: &Settings, key: &str) -> Option<Source> {
        if JOBS.iter().any(|(k, ..)| *k == key) {
            return s.jobs.get(key)?.source.clone().ok();
        }
        s.lanes.get(key)?.source.clone().ok()
    }

    #[cfg(test)]
    fn source_of(step: Step) -> Source {
        match step {
            Step::Api => Source::Api,
            Step::Agy(..) => Source::Antigravity,
            Step::Subscription => Source::Subscription,
        }
    }

    #[cfg(test)]
    fn runs_on(s: &Settings, stage: &str, pick: Source, base: &Base, label: &str) -> Source {
        Self::source_of(
            s.first_step_for(pick, stage, &base.0, &base.1, label, Timestamp::now())
                .0,
        )
    }

    pub fn hover(s: &Settings, key: &str) -> Option<String> {
        if Self::picked(s, key) != Some(Source::Antigravity) {
            return None;
        }
        if !s.antigravity_on {
            return Some(
                "Your pick is Antigravity. It is off for all, so this runner waits until you turn it on."
                    .to_string(),
            );
        }
        Self::back(s, "")
            .filter(|_| !Self::off_subscription(s, key))
            .map(|when| {
                format!("Your pick is Antigravity. It is out of quota, so this runner waits until {when}.")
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
                .map_or(Ok(Source::Order), |j| j.source.clone())
        } else {
            s.lanes
                .get(key)
                .map_or(Ok(Source::Order), |l| l.source.clone())
        };
        match own {
            Ok(source) => {
                let read = Self::ALL
                    .iter()
                    .find(|(v, ..)| *v == source)
                    .map_or("", |(.., words)| *words);
                Controls::pick(
                    ui,
                    b,
                    &id,
                    read,
                    &words,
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
        let t = theme::tokens(ui.ctx());
        ui.add(Label::new(RichText::new(why).color(t.red)).truncate())
            .on_hover_text(why);
    }

    pub fn card(ui: &mut Ui, b: &mut Board) {
        section(
            ui,
            b,
            false,
            &Head::new("SOURCES", "Sources"),
            |_, _| {},
            Self::body,
        );
    }

    pub fn body(ui: &mut Ui, b: &mut Board) {
        let s = crate::read::settings(&b.read);
        Self::switches(ui, b, &s);
        OrdersTable::draw(ui, b, &s);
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
        let t = theme::tokens(ui.ctx());
        grid(ui, "credit and antigravity", 3, |ui| {
            ui.label(RichText::new("Claude API credit").color(t.muted));
            Controls::flip(ui, b, "Claude API credit", s.api_credit, |on| {
                Self::on_off("api-credit", on)
            });
            ui.horizontal(|ui| {
                fill(ui);
                match &s.used_up {
                    Ok(Some(at)) => {
                        ui.label(RichText::new(Self::used_up_note(*at)).color(t.faint));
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
            ui.label(RichText::new("Antigravity").color(t.muted));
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
                            ui.label(RichText::new(note).color(t.faint));
                        }
                    });
                } else if let (false, Ok(Some(at))) = (s.antigravity_on, &s.antigravity_off_at) {
                    ui.label(RichText::new(Self::off_note(*at)).color(Tone::Amber.colour(t)));
                }
            });
            ui.end_row();
        });
    }
}

#[cfg(test)]
#[path = "tests/sources.rs"]
mod tests;
