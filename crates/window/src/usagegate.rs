use crate::usage::{UsageKey, UsageLimits, UsageState};
use crate::usagepane::UsageGo;
use eframe::egui::{self, RichText, TextEdit, Ui};
use prw_ui::controls::{self, Barred};
use prw_ui::gatecontrols::{GateControls, GateSpec, GateUnit};
use prw_ui::parts::{fill, grid};
use prw_ui::theme;
use prw_ui::widgets;
use std::borrow::Cow;

const MODES: [(&str, &str); 3] = [
    ("whole", "Whole week"),
    ("workdays", "Workdays"),
    ("calendar", "Calendar"),
];

const SPEND_UNTIL_LABELS: [&str; 5] = ["Until reset", "+2 h", "+6 h", "+12 h", "+24 h"];
const SPEND_UNTIL_SECS: [(&str, i64); 5] = [
    ("Until reset", 0),
    ("+2 h", 2 * 3600),
    ("+6 h", 6 * 3600),
    ("+12 h", 12 * 3600),
    ("+24 h", 24 * 3600),
];

pub struct UsageGate;

impl UsageGate {
    fn mode_key<'a>(state: &'a UsageState, limits: &'a UsageLimits) -> &'a str {
        let key = state.shown(UsageKey::Mode).unwrap_or(limits.mode.as_str());
        if MODES.iter().any(|(k, _)| *k == key) {
            key
        } else {
            "whole"
        }
    }

    fn mode_label(key: &str) -> &'static str {
        MODES
            .iter()
            .find(|(k, _)| *k == key)
            .map_or("Whole week", |(_, label)| *label)
    }

    fn flag(state: &UsageState, key: UsageKey, saved: bool) -> bool {
        state.shown(key).map_or(saved, |shown| shown == "true")
    }

    fn number(state: &UsageState, key: UsageKey, saved: f64) -> f64 {
        state
            .shown(key)
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(saved)
    }

    fn spend_target(state: &UsageState, limits: &UsageLimits) -> Option<i64> {
        match state.shown(UsageKey::SpendAt) {
            Some("") => None,
            Some(s) => s.parse::<i64>().ok(),
            None => limits.spend_end.or(limits.spend_at),
        }
    }

    fn key_of(name: &str) -> Option<UsageKey> {
        match name {
            "points" => Some(UsageKey::Points),
            "keep_day" => Some(UsageKey::KeepDay),
            "pause_start" => Some(UsageKey::PauseStart),
            "corner" => Some(UsageKey::Corner),
            "spend" => Some(UsageKey::Spend),
            _ => None,
        }
    }

    fn refusal_text(state: &UsageState, key: UsageKey) -> Option<String> {
        state.refusals.get(&key).cloned()
    }

    fn draw_refusal(ui: &mut Ui, state: &UsageState, key: UsageKey) {
        let t = theme::tokens(ui.ctx());
        if let Some(rule) = state.refusals.get(&key) {
            ui.label(RichText::new(rule).color(t.red));
        }
    }

    pub fn mode_pick(
        ui: &mut Ui,
        state: &UsageState,
        limits: &UsageLimits,
        enabled: bool,
        go: &mut Option<UsageGo>,
    ) {
        let t = theme::tokens(ui.ctx());
        let mode = Self::mode_key(state, limits);
        let labels: [&str; 3] = [MODES[0].1, MODES[1].1, MODES[2].1];
        ui.add_enabled_ui(enabled, |ui| {
            ui.label(RichText::new("PR Watch may use").color(t.muted));
            if let Some(picked) = controls::dropdown_with(
                ui,
                "PR Watch may use",
                Self::mode_label(mode),
                &labels,
                &[],
                None,
                &Barred::default(),
            ) {
                if let Some((key, _)) = MODES.iter().find(|(_, label)| *label == picked) {
                    *go = Some(UsageGo::Save(UsageKey::Mode, (*key).to_string()));
                }
            }
            if mode == "calendar" {
                let mut follow = Self::flag(state, UsageKey::FollowLine, limits.follow_line);
                let label = ui.label(RichText::new("Follow the week's line").color(t.muted));
                if widgets::switch(ui, &mut follow, "Follow the week's line")
                    .labelled_by(label.id)
                    .changed()
                {
                    *go = Some(UsageGo::Save(UsageKey::FollowLine, follow.to_string()));
                }
            }
        });
    }

    pub fn show(
        ui: &mut Ui,
        state: &UsageState,
        limits: &UsageLimits,
        enabled: bool,
        go: &mut Option<UsageGo>,
    ) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        ui.add_enabled_ui(enabled, |ui| {
            let mode = Self::mode_key(state, limits);
            let follow = Self::flag(state, UsageKey::FollowLine, limits.follow_line);
            Self::draw_refusal(ui, state, UsageKey::Mode);
            Self::draw_refusal(ui, state, UsageKey::FollowLine);
            match mode {
                "workdays" => {
                    let specs = [GateSpec {
                        key: "keep_day",
                        line_key: Some("steps"),
                        value: Self::number(state, UsageKey::KeepDay, limits.keep_day),
                        lo: 0.0,
                        hi: 100.0,
                        step: 0.5,
                        unit: GateUnit::Pct,
                        label: "Keep per workday",
                        hover: "Weekly % reserved for each workday that has not started yet.",
                        note: "% left per remaining workday".into(),
                        then: None,
                        bad: Self::refusal_text(state, UsageKey::KeepDay),
                        read_only: false,
                        amber: false,
                    }];
                    let ev = GateControls::grid(ui, "usage pace workdays", &specs);
                    Self::handle_grid_event(state, ev.changed, ev.hovered_line, go);
                }
                "calendar" => {
                    if !follow {
                        let specs = [
                            GateSpec {
                                key: "points",
                                line_key: Some("pause"),
                                value: Self::number(state, UsageKey::Points, limits.points),
                                lo: -100.0,
                                hi: 50.0,
                                step: 1.0,
                                unit: GateUnit::Pct,
                                label: "Ahead at most",
                                hover: "How far ahead of the calendar PR Watch may go.",
                                note: "% ahead of calendar".into(),
                                then: None,
                                bad: Self::refusal_text(state, UsageKey::Points),
                                read_only: false,
                                amber: false,
                            },
                            GateSpec {
                                key: "pause_start",
                                line_key: Some("pause"),
                                value: Self::number(
                                    state,
                                    UsageKey::PauseStart,
                                    limits.pause_start,
                                ),
                                lo: 0.0,
                                hi: 10.0,
                                step: 0.5,
                                unit: GateUnit::None,
                                label: "Pause from",
                                hover:
                                    "How many times the calendar's pace PR Watch may go at first.",
                                note: "times the calendar's pace".into(),
                                then: None,
                                bad: Self::refusal_text(state, UsageKey::PauseStart),
                                read_only: false,
                                amber: false,
                            },
                            GateSpec {
                                key: "corner",
                                line_key: Some("pause"),
                                value: Self::number(state, UsageKey::Corner, limits.corner),
                                lo: 0.0,
                                hi: 10.0,
                                step: 0.1,
                                unit: GateUnit::None,
                                label: "Corner",
                                hover: "How the curve turns where it meets the calendar.",
                                note: "".into(),
                                then: None,
                                bad: Self::refusal_text(state, UsageKey::Corner),
                                read_only: false,
                                amber: false,
                            },
                        ];
                        let ev = GateControls::grid(ui, "usage pace calendar", &specs);
                        Self::handle_grid_event(state, ev.changed, ev.hovered_line, go);
                    } else if go.is_none() && state.lit_line.is_some() {
                        *go = Some(UsageGo::HoverLine(None));
                    }
                    Self::extras_grid(ui, state, limits, follow, go);
                }
                _ => {
                    ui.label(
                        RichText::new("No pace limit; only the safety stops below apply.")
                            .color(t.muted),
                    );
                }
            }
            ui.add_space(theme::KIT_SECTION_GAP);
            Self::stops(ui, state, limits, go);
        });
    }

    fn handle_grid_event(
        state: &UsageState,
        changed: Option<prw_ui::gatecontrols::GateChange>,
        hovered_line: Option<&'static str>,
        go: &mut Option<UsageGo>,
    ) {
        if let Some(change) = changed {
            if let Some(key) = Self::key_of(change.key) {
                *go = Some(UsageGo::Save(key, GateControls::tenth(change.value)));
                return;
            }
        }
        let next = hovered_line.map(str::to_string);
        if go.is_none() && next.as_deref() != state.lit_line.as_deref() {
            *go = Some(UsageGo::HoverLine(next));
        }
    }

    fn extras_grid(
        ui: &mut Ui,
        state: &UsageState,
        limits: &UsageLimits,
        follow: bool,
        go: &mut Option<UsageGo>,
    ) {
        let t = theme::tokens(ui.ctx());
        let spend_val = Self::number(state, UsageKey::Spend, limits.spend);
        let spend_spec = GateSpec {
            key: "spend",
            line_key: Some("spend"),
            value: spend_val,
            lo: 0.0,
            hi: 50.0,
            step: 1.0,
            unit: GateUnit::Pct,
            label: "Spend now",
            hover: "Temporary extra % allowed right now.",
            note: "".into(),
            then: None,
            bad: None,
            read_only: false,
            amber: spend_val > 0.0,
        };
        let target = Self::spend_target(state, limits);
        let until_shown: Cow<'static, str> = match target {
            Some(ts) => Cow::Owned(prw_types::clock::local_time(ts)),
            None => Cow::Borrowed("Until reset"),
        };
        let mut resume_on = Self::flag(state, UsageKey::Resume, limits.resume);
        grid(ui, "usage pace extras", 2, |ui| {
            if !follow {
                ui.label(RichText::new("Spend now").color(t.muted));
                ui.horizontal_wrapped(|ui| {
                    fill(ui);
                    if let Some(next) = GateControls::numeric(ui, &spend_spec) {
                        *go = Some(UsageGo::Save(UsageKey::Spend, GateControls::tenth(next)));
                    }
                    ui.label(RichText::new("until").color(t.faint));
                    if let Some(picked) = controls::dropdown_with(
                        ui,
                        "Spend until",
                        &until_shown,
                        &SPEND_UNTIL_LABELS,
                        &[],
                        None,
                        &Barred::default(),
                    ) {
                        if let Some((_, secs)) =
                            SPEND_UNTIL_SECS.iter().find(|(label, _)| *label == picked)
                        {
                            let value = if *secs == 0 {
                                String::new()
                            } else {
                                (prw_types::clock::now() + secs).to_string()
                            };
                            *go = Some(UsageGo::Save(UsageKey::SpendAt, value));
                        }
                    }
                    if let Some(why) = state.refusals.get(&UsageKey::Spend) {
                        ui.label(RichText::new(why).color(t.red));
                    }
                });
                ui.end_row();
            }
            let resume_label = ui.label(RichText::new("Resume").color(t.muted));
            ui.horizontal_wrapped(|ui| {
                fill(ui);
                if widgets::switch(ui, &mut resume_on, "Resume")
                    .labelled_by(resume_label.id)
                    .changed()
                {
                    *go = Some(UsageGo::Save(UsageKey::Resume, resume_on.to_string()));
                }
                ui.add_enabled_ui(resume_on, |ui| {
                    let gap_label = ui.label(RichText::new("Gap").color(t.muted));
                    Self::gap_field(ui, state, limits, gap_label.id, go);
                    ui.label(RichText::new("% of your week").color(t.muted));
                });
                if let Some(why) = state.refusals.get(&UsageKey::Gap) {
                    ui.label(RichText::new(why).color(t.red));
                }
            });
            ui.end_row();
        });
    }

    fn gap_field(
        ui: &mut Ui,
        state: &UsageState,
        limits: &UsageLimits,
        label: egui::Id,
        go: &mut Option<UsageGo>,
    ) {
        let mut text = state.gap_draft.clone().unwrap_or_else(|| {
            state
                .shown(UsageKey::Gap)
                .map(str::to_string)
                .or_else(|| limits.gap.map(|gap| gap.to_string()))
                .unwrap_or_default()
        });
        let field = ui
            .add(TextEdit::singleline(&mut text).desired_width(theme::KIT_FIELD_WIDTH / 3.0))
            .labelled_by(label);
        if field.changed() {
            *go = Some(UsageGo::Gap(Some(text.clone())));
        }
        if field.lost_focus() {
            let kept = state
                .shown(UsageKey::Gap)
                .map(str::to_string)
                .or_else(|| limits.gap.map(|gap| gap.to_string()))
                .unwrap_or_default();
            *go = Some(if text.trim() == kept {
                UsageGo::Gap(None)
            } else {
                UsageGo::Save(UsageKey::Gap, text.trim().to_string())
            });
        }
    }

    pub fn stops(ui: &mut Ui, state: &UsageState, limits: &UsageLimits, go: &mut Option<UsageGo>) {
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new("Stop PR Watch when I'm at")
                .font(theme::semibold(theme::BODY))
                .color(t.text),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("5-hour window").color(t.muted));
            Self::stop_list(
                ui,
                state,
                "Stop PR Watch at, 5-hour window",
                UsageKey::StopWindow,
                limits.stop_window,
                limits,
                go,
            );
            ui.label(RichText::new("Week").color(t.muted));
            Self::stop_list(
                ui,
                state,
                "Stop PR Watch at, week",
                UsageKey::StopWeek,
                limits.stop_week,
                limits,
                go,
            );
        });
        Self::draw_refusal(ui, state, UsageKey::StopWindow);
        Self::draw_refusal(ui, state, UsageKey::StopWeek);
        ui.label(
            RichText::new(
                "Counts everything: your sessions, the web, the phone. A pass starts only if it fits under each.",
            )
            .color(t.muted),
        );
    }

    fn stop_list(
        ui: &mut Ui,
        state: &UsageState,
        name: &str,
        key: UsageKey,
        saved: Option<f64>,
        limits: &UsageLimits,
        go: &mut Option<UsageGo>,
    ) {
        let none = limits.stop_words.first().map_or("Off", String::as_str);
        let word_of = |saved_val: f64| -> Option<&str> {
            let at = limits
                .stops
                .iter()
                .position(|&n| (f64::from(n) - saved_val).abs() < f64::EPSILON)?;
            limits.stop_words.get(at + 1).map(String::as_str)
        };
        let shown: Cow<'_, str> = match (state.shown(key), saved) {
            (Some(""), _) | (None, None) => Cow::Borrowed(none),
            (Some(value), _) => Cow::Owned(format!("{value} %")),
            (None, Some(v)) => {
                word_of(v).map_or_else(|| Cow::Owned(format!("{v} %")), Cow::Borrowed)
            }
        };
        if let Some(picked) = controls::dropdown_with(
            ui,
            name,
            &shown,
            &limits.stop_words,
            &[],
            None,
            &Barred::default(),
        ) {
            let number = picked.strip_suffix(" %").unwrap_or_default();
            *go = Some(UsageGo::Save(key, number.to_string()));
        }
    }
}
