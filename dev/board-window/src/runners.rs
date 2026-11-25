// The board's top: the Runners card (each runner's state, its share of the week and its actions in one table, then
// Settings: settings.rs), and the callout that says builds wait. The watchdog is a row of the header's Status (status.rs).
// A runner's Pause and Session are icons at its row's start, Session greyed while no session of its lane runs (the maintainer,
// 2026-10-29, quiz "Two columns": the row is short enough for Usage beside it). Words as the terminal board's
// (Runners.tsx, Now.tsx, Banner.tsx). The header bar is header.rs.
use crate::cards::{part, section, Head};
use crate::confirm::{self, Ask};
use crate::controls::{dot, Controls, Kind};
use crate::gatewords::GateWords;
use crate::icons::Icon;
use crate::nosession::NoSession;
use crate::parts::callout;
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
use serde_json::Value;

/// The runners in Now's and Settings' order: their key in the read, their name on the board (the lane's, as Settings names them)
pub const RUNNERS: [(&str, &str); 5] = [
    ("", "Features"),
    ("bugs", "Bugs"),
    ("testfix", "Tests"),
    ("tools", "Tools"),
    ("refactor", "Refactor"),
];

/// A runner session's name on every row and question: a job's own name ("Errors triage"), else its lane's and its label
/// ("Features build"); a builder 2 or more is its lane
pub fn session_name(lane: &str, label: &str) -> String {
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
    let lane = crate::control::builder::LaneBuilder::of_key(lane).map_or(lane, |b| {
        if b.row.1 == "queue" {
            ""
        } else {
            b.row.1
        }
    }); // Features is the empty key
    let lane = RUNNERS
        .iter()
        .find(|(key, _)| *key == lane)
        .map_or("", |(_, name)| *name);
    format!("{lane} {label}").trim().to_string()
}

pub fn runners(ui: &mut Ui, b: &mut Board) {
    section(
        ui,
        b,
        true,
        Head::new("RUNNERS", "Runners").facts(RowState::counts(&b.read)),
        |ui, b| {
            // Stop asks how, and Start takes its place once stopped; Pause is Resume while every runner is paused by you
            // (switches.ts). The words say "all": the buttons act on every runner
            if holds(&b.read).stop.is_none() {
                let ways = vec![
                    ("Stop now", cmd(&["stop-all", "now"])),
                    ("After the current items", cmd(&["stop-all", "after"])),
                ];
                match Controls::pick_way(ui, Icon::Stop, "Stop all", Kind::Danger, ways) {
                    // Stop now cuts the builds off and they start again from scratch: it asks first (confirm.rs)
                    Some((way, cmd)) if way == "Stop now" => {
                        confirm::ask(ui.ctx(), stop_now(b, cmd))
                    }
                    Some((way, cmd)) => b.press(way, cmd),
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
            if !RowState::all_paused(&b.read) {
                Controls::action(
                    ui,
                    b,
                    Icon::Pause,
                    "Pause all",
                    "",
                    Kind::Plain,
                    cmd(&["pause"]),
                );
            } else {
                Controls::action(
                    ui,
                    b,
                    Icon::Play,
                    "Resume all",
                    "",
                    Kind::Plain,
                    resume_calls(&b.read),
                );
            }
        },
        |ui, b| {
            now(ui, b);
            part(
                ui,
                b,
                false,
                Head::new("SETTINGS", "Settings"),
                |_, _| {},
                settings,
            );
        },
    );
}

/// What Resume all calls: under the top Pause one `resume` ends it; else each runner's own pause is ended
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

/// The question before Stop now: the runner sessions it ends, named as the Sessions card names them, and what is lost
pub(crate) fn stop_now(b: &Board, cmd: Cmd) -> Ask {
    let (title, lines) = stop_now_words(&b.read);
    Ask::new(&title, lines, "Stop now", Icon::Stop, cmd)
}

/// The question's title and lines (the window's and the menu bar icon's)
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

/// A runner's share of the week as the Share column says it: its words, the bar's length, and why it is not known when it is
/// not (red, with the reason as its hover)
pub(crate) struct Share {
    pub(crate) words: String,
    pub(crate) bar: f32,
    pub(crate) why: Option<String>,
}

/// The largest share bar across the runners, the jobs and Others, at least 1.0
pub(crate) fn most_share(shares: &Shares) -> f32 {
    RUNNERS
        .iter()
        .map(|(k, _)| if k.is_empty() { "runner" } else { *k })
        .chain(crate::reader::settings::JOBS.iter().map(|(k, _, _)| *k))
        .chain(["others"])
        .map(|k| share(shares, k).bar)
        .fold(1.0, f32::max)
}

/// A runner's row: its key, its name, its state, its share of the week, and whether it runs
type NowRow<'a> = (
    &'a str,
    &'a str,
    (String, Tone, Option<String>),
    Share,
    bool,
    Option<String>,
);

/// Why a runner that waits has nothing to build (its lane's words), then the usage gate's line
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
                && words.starts_with("Waiting"); // not while paused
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
    // the share column takes what is left of the card: a scroll area has no end, so the table is told where the card's is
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
            // inside the scroll area, so the stripes' half-gap past the cells is not cut off by its edge
            inset(ui, |ui| {
                TableBuilder::new(ui)
                    .id_salt("now")
                    .vscroll(false)
                    .striped(true)
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::exact(2.0 * CONTROL_HIGH + 4.0))
                    .column(Column::auto().at_least(100.0))
                    .column(Column::auto().at_least(110.0))
                    .column(Column::remainder().at_least(100.0).clip(true)) // clipped: its bar must not widen it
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
                                ui.add_space(14.0); // a dot and the gap after it
                                ui.label(RichText::new("Other").color(TEXT2));
                            });
                            row.col(|_| {});
                            row.col(|ui| share_bar(ui, others.bar / most, &others, label_w));
                        });
                    })
            });
        });
}

/// A runner's share of the week as a thin bar, the largest share filling it, and its words at the bar's right end,
/// the numbers lined up there. The bar is as long as the column leaves, so a wide card has a long bar (the same
/// length for every row: the words' slot is as wide as the widest). No track behind the bar: a track reads as a
/// scale to 100 %, and these only compare the runners
pub(crate) fn share_bar(ui: &mut Ui, of_most: f32, share: &Share, label_w: f32) {
    let label_w = label_w + 4.0; // a point or two of air at the right edge, which would cut the % sign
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

/// A share's words, red with the reason on hover when it is not known; the cell's right edge keeps a little air, which
/// would cut the % sign. In a right-to-left layout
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

/// A runner's part of the use the week counted (its units over all counted units, so every row and Others add to 100 %); "reading" until every
/// session of the week was read once, and "unknown" in red, with the reason, when the shares cannot be said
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
                bar: x as f32,
                why: None,
            }
        }
    }
}

/// While the file says the gate holds the builds: the one word, "Waits for room · 17:35"
pub fn band(ui: &mut Ui, b: &mut Board) {
    if let Some(p) = usage_of(&b.read).held {
        let (words, tone) = GateWords::hold(&p);
        callout(ui, tone, Icon::Pause, &words, "");
    }
}

/// A runner's icons at its row's start: Start while it does not run, else Pause (Resume once paused by you), and Session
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
    } else {
        Controls::quiet(
            ui,
            b,
            Icon::Pause,
            "Pause",
            owner,
            true,
            cmd(&["pause", lane]),
        );
    }
    if Controls::quiet_why(ui, b, Icon::Session, "Session", owner, why, vec![]) {
        if let Some(s) = runner_session(&b.read, lane) {
            // under the lane's card, which opens if it was folded
            if let Some(l) = lanes(&b.read).iter().find(|l| l.key == lane) {
                b.folded.remove(l.title);
            }
            b.open_session(lane, Target::of_runner(&s));
        }
    }
}
