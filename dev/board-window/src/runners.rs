use crate::cards::{part, section, Head};
use crate::confirm::{self, Ask};
use crate::controls::{dot, Controls, Kind};
use crate::gatewords::GateWords;
use crate::icons::Icon;
use crate::nosession::NoSession;
use crate::parts::callout;
use crate::pausewhy;
use crate::read::{
    holds, lanes, runner as runner_of, runner_session, sessions, shares as shares_of,
    usage as usage_of,
};
use crate::reader::runner::State;
use crate::reader::shares::Shares;
use crate::rowstate::RowState;
use crate::run::{cmd, Cmd};
use crate::sessionview::Target;
use crate::settings::settings;
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::theme::{regular, Tone, BODY, CONTROL_HIGH, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;
use serde_json::Value;

pub const APP_FEATURES: &str = "App features";
pub const APP_BUGS: &str = "App bugs";

pub const RUNNERS: [(&str, &str); 5] = [
    ("", APP_FEATURES),
    ("bugs", APP_BUGS),
    ("testfix", "Tests"),
    ("tools", "Tools"),
    ("refactor", "Refactor"),
];

pub fn session_name(lane: &str, label: &str) -> String {
    if lane == "handover" {
        return "Dev chat hand-over".to_string();
    }
    if let Some((_, name, _)) = crate::reader::settings::JOBS
        .iter()
        .find(|(key, ..)| *key == label)
    {
        return if lane == crate::reader::sessions::SWEEP_LANE {
            format!("{name} sweep")
        } else {
            name.to_string()
        };
    }
    let lane = crate::control::worker::LaneWorker::of_key(lane).map_or(lane, |b| {
        if b.row.1 == "queue" {
            ""
        } else {
            b.row.1
        }
    });
    let lane = RUNNERS
        .iter()
        .find(|(key, _)| *key == lane)
        .map_or("", |(_, name)| *name);
    format!("{lane} {label}").trim().to_string()
}

pub fn actions(ui: &mut Ui, b: &mut Board) {
    if holds(&b.read).stop.is_none() {
        let ways = [
            ("Stop now", cmd(&["stop-all", "now"])),
            ("After the current items", cmd(&["stop-all", "after"])),
        ];
        match Controls::pick_way(ui, Icon::Stop, "Stop all", Kind::Danger, &ways) {
            Some((way, cmd)) if way == "Stop now" => {
                confirm::ask(ui.ctx(), stop_now(b, cmd));
            }
            Some((way, cmd)) => {
                pausewhy::ask(ui.ctx(), pausewhy::Ask::new("Why stop after?", &way, cmd));
            }
            None => {}
        }
    } else {
        Controls::action(
            ui,
            b,
            Icon::Play,
            "Start all",
            "",
            Kind::Plain,
            cmd(&["start"]),
        );
    }
    if RowState::all_paused(&b.read) {
        Controls::action(
            ui,
            b,
            Icon::Play,
            "Resume all",
            "",
            Kind::Plain,
            resume_calls(&b.read),
        );
    } else if Controls::action(ui, b, Icon::Pause, "Pause all", "", Kind::Plain, vec![]) {
        pausewhy::ask(
            ui.ctx(),
            pausewhy::Ask::new("Why pause all?", "Pause all", cmd(&["pause", "all"])),
        );
    }
}

pub fn body(ui: &mut Ui, b: &mut Board) {
    ui.horizontal_wrapped(|ui| {
        crate::status::show(ui, b);
        crate::donebutton::show(ui, b);
        let cores = crate::loadmeter::cores_width(ui.ctx()) <= ui.available_width();
        crate::loadmeter::show(ui, cores);
        crate::restart::button(ui, b);
        actions(ui, b);
    });
    now(ui, b);
    band(ui, b);
}

pub fn runners(ui: &mut Ui, b: &mut Board) {
    section(
        ui,
        b,
        true,
        &Head::new("RUNNERS", "Runners").facts(RowState::counts(&b.read)),
        actions,
        |ui, b| {
            now(ui, b);
            part(
                ui,
                b,
                false,
                &Head::new("SETTINGS", "Settings"),
                |_, _| {},
                settings,
            );
        },
    );
}

pub fn resume_calls(r: &Value) -> Cmd {
    if RowState::top_paused(r) {
        cmd(&["resume"])
    } else {
        crate::rowstate::LANES
            .iter()
            .map(|lane| vec!["resume".to_string(), lane.to_string()])
            .collect()
    }
}

pub(crate) fn stop_now(b: &Board, cmd: Cmd) -> Ask {
    let (title, lines) = stop_now_words(&b.read);
    Ask::new(&title, lines, "Stop now", Icon::Stop, cmd)
}

pub fn stop_now_words(r: &Value) -> (String, Vec<String>) {
    let ending: Vec<String> = sessions(r)
        .runner
        .iter()
        .map(|x| session_name(&x.lane, &x.label))
        .collect();
    let ends = if ending.is_empty() {
        "No runner session runs now.".to_string()
    } else {
        format!(
            "It ends {}: {}.",
            if ending.len() == 1 {
                "this runner session"
            } else {
                "these runner sessions"
            },
            ending.join(", ")
        )
    };
    let lost = "Each item being built starts again from scratch; the time it took is lost. Work already saved is kept. Start all brings the runners back.";
    ("Stop all runners now?".into(), vec![ends, lost.into()])
}

pub(crate) struct Share {
    pub(crate) words: String,
    pub(crate) bar: f32,
    pub(crate) why: Option<String>,
}

pub(crate) fn most_share(shares: &Shares) -> f32 {
    RUNNERS
        .iter()
        .map(|(k, _)| if k.is_empty() { "runner" } else { *k })
        .chain(crate::reader::settings::JOBS.iter().map(|(k, _, _)| *k))
        .chain(["others"])
        .map(|k| share(shares, k).bar)
        .fold(1.0, f32::max)
}

type NowRow<'a> = (
    &'a str,
    &'a str,
    (String, Tone, Option<String>),
    Share,
    bool,
    Option<String>,
);

fn idle_hover(r: &Value, lane: &str) -> String {
    let u = usage_of(r);
    let gate = GateWords::now_line(u.gate.mode, &u, &TimeZone::system())
        .into_iter()
        .map(|(w, _)| w)
        .collect::<Vec<_>>()
        .join(" ");
    let why = crate::read::lanes(r)
        .iter()
        .find(|l| l.key == lane)
        .and_then(crate::lanehead::LaneHead::idle_words);
    why.into_iter().chain([gate]).collect::<Vec<_>>().join("\n")
}

fn now(ui: &mut Ui, b: &mut Board) {
    let shares = shares_of(&b.read);
    let rows: Vec<NowRow> = RUNNERS
        .iter()
        .map(|(key, name)| {
            let id = if key.is_empty() { "runner" } else { key };
            let lane = if key.is_empty() { "queue" } else { key };
            let share = share(&shares, id);
            let runner = runner_of(&b.read, lane);
            let (words, tone, building) = RowState::of(&b.read, lane, &runner);
            let waits = runner.as_ref().is_ok_and(|r| r.state == State::Waiting)
                && words.starts_with("Waiting");
            let idle = waits.then(|| idle_hover(&b.read, lane));
            let state = (
                words,
                tone,
                NoSession::row_why(&b.read, lane, &runner, building),
            );
            let running = runner.as_ref().is_ok_and(|r| r.running);
            (*key, *name, state, share, running, idle)
        })
        .collect();
    let others = share(&shares, "others");
    let most = most_share(&shares);
    let label_w = rows
        .iter()
        .map(|x| x.3.words.as_str())
        .chain([others.words.as_str()])
        .map(|w| {
            ui.painter()
                .layout_no_wrap(w.to_string(), regular(BODY), TEXT2)
                .size()
                .x
        })
        .fold(0.0, f32::max);
    let room = ui.available_width();
    egui::ScrollArea::horizontal()
        .id_salt("now scroll")
        .show(ui, |ui| {
            ui.set_max_width(room);
            inset(ui, |ui| {
                TableBuilder::new(ui)
                    .id_salt("now")
                    .vscroll(false)
                    .striped(true)
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::exact(2.0 * CONTROL_HIGH + 4.0))
                    .column(Column::auto().at_least(100.0))
                    .column(Column::auto().at_least(110.0))
                    .column(Column::remainder().at_least(100.0).clip(true))
                    .header(HEAD_HIGH, |mut h| {
                        for name in ["", "Runner", "State", "Share of use"] {
                            h.col(|ui| {
                                head_cell(ui);
                                ui.label(RichText::new(name).color(TEXT3));
                            });
                        }
                    })
                    .body(|mut body| {
                        for (key, name, (words, tone, why), share, running, idle) in rows {
                            body.row(CONTROL_HIGH, |mut row| {
                                row.col(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let owner = if key.is_empty() { "runner" } else { key };
                                    let lane = if key.is_empty() { "queue" } else { key };
                                    row_buttons(ui, b, owner, lane, why.as_deref(), running);
                                });
                                row.col(|ui| {
                                    dot(ui, tone.colour(), true);
                                    ui.label(RichText::new(name).color(TEXT));
                                });
                                row.col(|ui| {
                                    let label =
                                        ui.label(RichText::new(&words).color(tone.colour()));
                                    if let Some(tip) = idle {
                                        label.on_hover_text(tip);
                                    }
                                });
                                row.col(|ui| share_bar(ui, share.bar / most, &share, label_w));
                            });
                        }
                        body.row(CONTROL_HIGH, |mut row| {
                            row.col(|_| {});
                            row.col(|ui| {
                                ui.add_space(14.0);
                                ui.label(RichText::new("Other").color(TEXT2));
                            });
                            row.col(|_| {});
                            row.col(|ui| share_bar(ui, others.bar / most, &others, label_w));
                        });
                    })
            });
        });
}

pub(crate) fn share_bar(ui: &mut Ui, of_most: f32, share: &Share, label_w: f32) {
    let label_w = label_w + 4.0;
    let room = (ui.available_width() - label_w - ui.spacing().item_spacing.x).max(6.0);
    ui.scope(|ui| {
        ui.visuals_mut().extreme_bg_color = egui::Color32::TRANSPARENT;
        ui.add(
            egui::ProgressBar::new(of_most.clamp(0.0, 1.0))
                .desired_width(room)
                .desired_height(4.0)
                .fill(crate::theme::ACCENT),
        );
    });
    ui.allocate_ui_with_layout(
        egui::vec2(label_w, ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center),
        |ui| share_words(ui, share),
    );
}

pub(crate) fn share_words(ui: &mut Ui, share: &Share) {
    ui.add_space(4.0);
    let (colour, hover) = match &share.why {
        Some(why) => (Tone::Bad.colour(), why.as_str()),
        None => (TEXT2, ""),
    };
    let words = ui.label(RichText::new(&share.words).color(colour));
    if !hover.is_empty() {
        words.on_hover_text(hover);
    }
}

pub(crate) fn share(shares: &Shares, lane: &str) -> Share {
    let unknown = |why: String| Share {
        words: "unknown".into(),
        bar: 0.0,
        why: Some(why),
    };
    match shares {
        Err(why) => unknown(why.clone()),
        Ok(None) => Share {
            words: "reading".into(),
            bar: 0.0,
            why: None,
        },
        Ok(Some(by)) => {
            let x = by.part(lane);
            let words = if x < 0.5 {
                "< 1 %".to_string()
            } else {
                format!("{x:.0} %")
            };
            Share {
                words,
                bar: x.to_f32().unwrap_or_default(),
                why: None,
            }
        }
    }
}

pub fn band(ui: &mut Ui, b: &mut Board) {
    if let Some(p) = usage_of(&b.read).held {
        let (words, tone) = GateWords::hold(&p);
        callout(ui, tone, Icon::Pause, &words, "");
    }
}

fn row_buttons(
    ui: &mut Ui,
    b: &mut Board,
    owner: &str,
    lane: &str,
    why: Option<&str>,
    running: bool,
) {
    let held = RowState::paused_by_you(&b.read, lane).is_some();
    if !running {
        Controls::quiet(
            ui,
            b,
            Icon::Play,
            "Start",
            owner,
            true,
            cmd(&[&format!("start-{lane}")]),
        );
    } else if held {
        Controls::quiet(
            ui,
            b,
            Icon::Play,
            "Resume",
            owner,
            true,
            cmd(&["resume", lane]),
        );
    } else if Controls::quiet(ui, b, Icon::Pause, "Pause", owner, true, vec![]) {
        pausewhy::ask(
            ui.ctx(),
            pausewhy::Ask::new(
                "Why pause?",
                format!("Pause {owner}").trim(),
                cmd(&["pause", lane]),
            ),
        );
    }
    if Controls::quiet_why(ui, b, Icon::Session, "Session", owner, why, vec![]) {
        if let Some(s) = runner_session(&b.read, lane) {
            if let Some(l) = lanes(&b.read).iter().find(|l| l.key == lane) {
                b.folded.remove(l.title);
            }
            b.open_session(lane, Target::of_runner(&s));
        }
    }
}
