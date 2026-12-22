use crate::cards::{section, Head};
use crate::controls::{web_link, Controls};
use crate::orders::{OrdersTable, STEP_WIDE, TABLE_GAP};
use crate::reader::settings::{Settings, Source, JOBS, LANES};
use crate::reader::sources::{Pool, Step, Way};
use crate::reader::when::When;
use crate::run::cmd;
use crate::session::chain::Chain;
use crate::settings::{head_name, owner, red_pick};
use crate::tables::{inset, Table, HEAD_HIGH};
use crate::Board;
use eframe::egui::{self, Label, RichText, Stroke, Ui};
use egui_extras::Column;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, regular, Tone, BODY, CONTROL_HIGH};

const NOTE_MIN: f32 = 90.0;

type Base = (
    crate::session::Settings,
    Vec<(Step, crate::session::Settings)>,
);

pub struct Sources;

impl Sources {
    pub const ORDER_LABEL: &str = "Auto";
    pub const AUTO_OPTION: &str = "Auto (priority order)";
    pub const PIN_PICK: &str = "use source";

    pub const ALL: [(Source, &str, &str); 4] = [
        (Source::Order, "order", Self::ORDER_LABEL),
        (Source::Subscription, "subscription", "Claude subscription"),
        (Source::Api, "api", "Claude API credit"),
        (Source::Antigravity, "antigravity", "Antigravity"),
    ];

    pub fn pin_options() -> [&'static str; 7] {
        [
            Self::AUTO_OPTION,
            Step::ALL[0].label(),
            Step::ALL[1].label(),
            Step::ALL[2].label(),
            Step::ALL[3].label(),
            Step::ALL[4].label(),
            Step::ALL[5].label(),
        ]
    }

    pub fn effective_pinned(b: &Board, s: &Settings) -> Option<Step> {
        match b.picks.get(Self::PIN_PICK) {
            Some(picked) if picked == Self::AUTO_OPTION => None,
            Some(picked) => Step::ALL.into_iter().find(|step| step.label() == picked),
            None => s.orders.pinned,
        }
    }

    pub fn set_pin(b: &mut Board, step: Option<Step>) {
        let (label, word) = match step {
            Some(step) => (step.label(), step.word()),
            None => (Self::AUTO_OPTION, "auto"),
        };
        b.press(
            format!("use source: {label}"),
            cmd(&["set-order", "pin", word]),
        );
        b.picks
            .insert(Self::PIN_PICK.to_string(), label.to_string());
    }

    pub fn pin_picker(ui: &mut Ui, b: &mut Board, s: &Settings, name: &str, face: &str) {
        let t = theme::tokens(ui.ctx());
        let shown = Self::effective_pinned(b, s).map_or(Self::AUTO_OPTION, |step| step.label());
        let options = Self::pin_options();
        let picked = egui::Frame::new()
            .fill(t.panel)
            .stroke(Stroke::new(theme::KIT_STROKE, t.edge))
            .corner_radius(theme::corner())
            .show(ui, |ui| {
                Controls::dropdown_face(ui, name, shown, face, &options, &[])
            })
            .inner;
        if let Some(choice) = picked {
            let step = Step::ALL.into_iter().find(|step| step.label() == choice);
            Self::set_pin(b, step);
        }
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
        (s.on.is_on(step) && s.agy.keys.shown_missing(&step)).then_some("no key in the keychain")
    }

    pub fn in_use(s: &Settings) -> Step {
        let base = Self::stage_settings(s, "", "build");
        s.first_step_for(Source::Order, "build", &base.0, &base.1, Timestamp::now())
            .0
    }

    const NO_SOURCE_ON: &str = "no source on";

    fn named(s: &Settings, step: Step) -> &'static str {
        if s.on.none() {
            Self::NO_SOURCE_ON
        } else {
            step.short_name()
        }
    }

    pub fn builds_label(s: &Settings) -> String {
        format!("Builds: {}", Self::named(s, Self::in_use(s)))
    }

    pub fn builds_hover(s: &Settings) -> Vec<String> {
        let now = Timestamp::now();
        let mut lines = Vec::with_capacity(LANES.len() + JOBS.len());
        for &(key, id) in &LANES {
            let step = s.first_step(key, "build", "M", now).0;
            lines.push(format!("{id}: {}", Self::named(s, step)));
        }
        for &(key, name, stage) in &JOBS {
            let step = s.first_step(key, stage, "M", now).0;
            lines.push(format!("{name}: {}", Self::named(s, step)));
        }
        lines
    }

    fn gate_pause_note(goes_on: Option<i64>) -> String {
        let (now, zone) = (Timestamp::now(), TimeZone::system());
        match goes_on.and_then(|at| When::back(at, now, &zone, "")) {
            Some(when) => format!("gate paused, back {when}"),
            None => "gate paused".into(),
        }
    }

    pub fn note_of(s: &Settings, step: Step) -> Option<String> {
        if !s.on.is_on(step) {
            return Some("off".into());
        }
        if let Some(goes_on) = s.held.paused(step) {
            return Some(Self::gate_pause_note(goes_on));
        }
        if s.orders.pinned == Some(step) {
            return Self::step_rest_note(s, step)
                .or_else(|| Self::step_no_key(s, step).map(Into::into))
                .or_else(|| Some("pinned · in use".into()));
        }
        if step == Self::in_use(s) {
            return Some("in use".into());
        }
        Self::step_rest_note(s, step).or_else(|| Self::step_no_key(s, step).map(Into::into))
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
                .first_step_open(settings_key, Chain::stage(settings_key), "M", now)
                .0
                != Step::Subscription;
        }
        s.first_step_open(settings_key, "plan", "M", now).0 != Step::Subscription
            && s.first_step_open(settings_key, "build", "M", now).0 != Step::Subscription
    }

    pub fn lanes_off_subscription(s: &Settings) -> Vec<String> {
        s.lanes
            .keys()
            .filter(|k| Self::off_subscription(s, k))
            .map(|k| if k.is_empty() { "queue" } else { k }.to_string())
            .collect()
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
    fn runs_on(s: &Settings, stage: &str, pick: Source, base: &Base) -> Source {
        Self::source_of(
            s.first_step_for(pick, stage, &base.0, &base.1, Timestamp::now())
                .0,
        )
    }

    fn off_for_all(s: &Settings, pick: Source) -> bool {
        match pick {
            Source::Subscription => !s.on.is_on(Step::Subscription),
            Source::Api => !s.on.is_on(Step::Api),
            Source::Antigravity => !s.on.any_agy(),
            Source::Order => false,
        }
    }

    pub fn hover(s: &Settings, key: &str) -> Option<String> {
        let pick = Self::picked(s, key)?;
        if Self::off_for_all(s, pick) {
            let label = Self::ALL
                .iter()
                .find(|(v, ..)| *v == pick)
                .map(|(.., l)| *l)?;
            return Some(format!(
                "Your pick is {label}. It is off for all, so this runner waits until you turn it on."
            ));
        }
        if pick != Source::Antigravity {
            return None;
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

    pub(crate) fn red_note(ui: &mut Ui, why: &str) {
        let t = theme::tokens(ui.ctx());
        ui.add(
            Label::new(RichText::new(why).color(t.red))
                .truncate()
                .show_tooltip_when_elided(false),
        )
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

    fn use_row(ui: &mut Ui, b: &mut Board, s: &Settings) {
        let t = theme::tokens(ui.ctx());
        let pinned = Self::effective_pinned(b, s);
        let face = pinned.map_or(Self::AUTO_OPTION, |step| step.label());
        inset(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Use").color(t.muted));
                Self::pin_picker(ui, b, s, "Sources use", face);
                if pinned.is_some() {
                    ui.label(
                        RichText::new("Strict override \u{b7} priority order saved below")
                            .color(t.muted),
                    );
                }
            });
        });
        ui.add_space(TABLE_GAP);
    }

    pub fn body(ui: &mut Ui, b: &mut Board) {
        let s = b.snap.settings.as_ref().clone();
        Self::use_row(ui, b, &s);
        Self::switches(ui, b, &s);
        OrdersTable::draw(ui, b, &s);
    }

    fn used_up_note(at: i64) -> String {
        let (now, zone) = (Timestamp::now(), TimeZone::system());
        let said = When::ends(Timestamp::from_second(at).unwrap_or(now), now, &zone, "at ");
        match When::back(at + 3600, now, &zone, "at ") {
            Some(again) => format!(
                "Used up {said}, tries again {again}. Sessions run on the subscription meanwhile."
            ),
            None => format!("Used up {said}"),
        }
    }

    fn off_note(at: i64) -> String {
        let (now, zone) = (Timestamp::now(), TimeZone::system());
        let said = When::ends(Timestamp::from_second(at).unwrap_or(now), now, &zone, "at ");
        format!(
            "Switched off {said}. An Antigravity Gemini API session ran on the Google sign-in. Check the key, then turn it on."
        )
    }

    fn capital(text: &str) -> String {
        let mut chars = text.chars();
        chars
            .next()
            .map(|first| first.to_uppercase().chain(chars).collect())
            .unwrap_or_default()
    }

    fn row_note(s: &Settings, step: Step) -> Option<(String, Tone)> {
        if let Err(why) = &s.rest_of(step).until {
            return Some((why.clone(), Tone::Red));
        }
        if step == Step::Api {
            match &s.used_up {
                Err(why) => return Some((why.clone(), Tone::Red)),
                Ok(Some(at)) => return Some((Self::used_up_note(*at), Tone::Muted)),
                Ok(None) => {}
            }
        }
        let on = s.on.is_on(step);
        if let (false, Step::Agy(Pool::Gemini, Way::Api), Ok(Some(at))) =
            (on, step, &s.antigravity_off_at)
        {
            return Some((Self::off_note(*at), Tone::Amber));
        }
        if !on {
            return None;
        }
        Self::note_of(s, step).map(|note| (Self::capital(&note), Tone::Muted))
    }

    fn note_cell(ui: &mut Ui, s: &Settings, step: Step) {
        let t = theme::tokens(ui.ctx());
        let draw_note = |ui: &mut Ui| {
            let Some((text, tone)) = Self::row_note(s, step) else {
                return;
            };
            let colour = if matches!(tone, Tone::Muted) {
                t.faint
            } else {
                tone.colour(t)
            };
            ui.add(
                Label::new(RichText::new(&text).color(colour))
                    .truncate()
                    .show_tooltip_when_elided(false),
            )
            .on_hover_text(&text);
        };
        if step == Step::Api {
            let billing_w = SplitRow::link_w(ui, "Billing", true).ceil();
            SplitRow::single(billing_w)
                .min_height(CONTROL_HIGH)
                .show(ui, draw_note, |ui| {
                    web_link(
                        ui,
                        "Billing",
                        "https://platform.claude.com/settings/billing",
                    );
                });
        } else {
            draw_note(ui);
        }
    }

    pub(crate) fn source_label_width(ui: &Ui) -> f32 {
        let pad = ui.spacing().button_padding.x * 2.0;
        Step::ALL
            .iter()
            .map(|step| crate::widths::Widths::text(ui.ctx(), step.label(), regular(BODY)) + pad)
            .fold(
                crate::widths::Widths::text(ui.ctx(), "Source", regular(BODY)) + pad,
                f32::max,
            )
    }

    fn switches(ui: &mut Ui, b: &mut Board, s: &Settings) {
        if let Some(why) = &s.on_unread {
            Self::red_note(ui, why);
        }
        let room = ui.available_width();
        let inner = (room - 6.0).max(0.0);
        let max_source = (inner - STEP_WIDE - NOTE_MIN - 2.0 * theme::GAP.x).max(120.0);
        let source_w = Self::source_label_width(ui).min(max_source);
        ui.scope(|ui| {
            egui::ScrollArea::horizontal()
                .id_salt("source switches scroll")
                .max_width(room)
                .show(ui, |ui| {
                    ui.set_max_width(room);
                    inset(ui, |ui| {
                        ui.spacing_mut().item_spacing = theme::GAP;
                        Table::striped(ui, "source switches")
                            .column(Column::exact(STEP_WIDE))
                            .column(Column::exact(source_w).clip(true))
                            .column(Column::remainder().at_least(NOTE_MIN).clip(true))
                            .header(HEAD_HIGH, |mut h| {
                                for (i, name) in ["", "Source", "Note"].into_iter().enumerate() {
                                    h.col(|ui| head_name(ui, name, i == 1));
                                }
                            })
                            .body(|mut body| {
                                for step in Step::ALL {
                                    body.row(CONTROL_HIGH, |mut row| {
                                        row.col(|ui| {
                                            Controls::flip(
                                                ui,
                                                b,
                                                step.label(),
                                                s.on.is_on(step),
                                                |on| {
                                                    cmd(&[
                                                        "source-switch",
                                                        step.word(),
                                                        if on { "on" } else { "off" },
                                                    ])
                                                },
                                            );
                                        });
                                        row.col(|ui| {
                                            ui.add_space(ui.spacing().button_padding.x);
                                            ui.add(Label::new(step.label()).truncate());
                                        });
                                        row.col(|ui| Self::note_cell(ui, s, step));
                                    });
                                }
                            });
                    });
                });
        });
        ui.add_space(TABLE_GAP);
    }
}

#[cfg(test)]
#[path = "tests/sources.rs"]
mod tests;
