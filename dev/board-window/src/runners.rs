// The board's top: the header bar (what the board is, and that it is live), the Runners card (each runner's state,
// its share of the week and its actions in one table, the watchdog, then Settings: settings.rs), the callout that
// says builds wait, and the Stuck line. A runner's Pause and Session are icons at its row's start, Session greyed
// while nothing builds (the maintainer, 2026-10-29, quiz "Two columns": the row is short enough for Usage beside it). Words as the terminal board's (Header.tsx, Runners.tsx, Now.tsx, Banner.tsx,
// Stuck.tsx).
use crate::cards::{part, section, split, Head};
use crate::controls::{action, dot, menu_action, quiet, quiet_why, Kind};
use crate::icons::Icon;
use crate::parts::{callout, fact, facts, grid, row, status};
use crate::read::{count, list, num, runner_session, text};
use crate::run::cmd;
use crate::settings::settings;
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::theme::{
    regular, semibold, Tone, BODY, CONTROL_HIGH, GREEN, RED, SMALL, TEXT, TEXT2, TEXT3, TITLE,
};
use crate::Board;
use eframe::egui::{self, Align, Label, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use serde_json::Value;

/// The runners in Now's and Settings' order: their key in the read, their name on the board
pub const RUNNERS: [(&str, &str); 5] = [
    ("", "Runner"),
    ("bugs", "Bug runner"),
    ("testfix", "Tests runner"),
    ("tools", "Tools runner"),
    ("rust", "Rust runner"),
];

/// The header bar: the board's name and what it shows, and at the right that it is live
pub fn header(ui: &mut Ui, b: &mut Board) {
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new("pr-watch dev")
                .font(semibold(TITLE))
                .color(TEXT),
        );
        ui.add(Label::new(RichText::new("What the development flow runs").color(TEXT3)).truncate());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("follows changes").font(regular(SMALL)).color(TEXT3));
            ui.label(
                RichText::new(text(&b.read, "now"))
                    .font(semibold(BODY))
                    .color(TEXT2),
            );
            // a failed read keeps the last board and says so, with the time of the read it shows (honest state)
            let (words, colour) = if b.read_failed {
                ("Read failed", RED)
            } else if b.read.is_null() {
                ("Reading", TEXT3)
            } else {
                ("Live", GREEN)
            };
            ui.label(RichText::new(words).color(colour));
            dot(ui, colour, true);
        });
    });
}

fn runner<'a>(r: &'a Value, key: &str) -> &'a Value {
    if key.is_empty() {
        &r["runner"]
    } else {
        &r[key]["runner"]
    }
}

/// A runner's state, its tone, and whether a session of its own runs. The gate's hold reads "Waits for room" on every
/// runner, as the terminal board's lanes say it (lanes-waiter.ts); the main runner's read has no state word then
fn state(v: &Value) -> (String, Tone, bool) {
    let held = !text(&v["paused"], "until").is_empty();
    match text(v, "state") {
        _ if v["running"].as_bool() != Some(true) => ("Not running".into(), Tone::Warn, false),
        "paused" | "" if held => ("Waits for room".into(), Tone::Warn, false),
        "" => ("Waiting for an item".into(), Tone::Plain, false),
        s => {
            let mut words = s.to_string();
            words[..1].make_ascii_uppercase();
            (words, Tone::Good, s == "building")
        }
    }
}

pub fn runners(ui: &mut Ui, b: &mut Board) {
    section(
        ui,
        b,
        true,
        Head::new("RUNNERS", "Runners"),
        |ui, b| {
            // Stop asks how, and Start takes its place once stopped; Pause is Resume while every runner is paused by you
            // (switches.ts)
            if b.read["stop"].is_null() {
                let ways = vec![
                    ("Stop now", cmd(&["stop-all", "now"])),
                    ("After the current items", cmd(&["stop-all", "after"])),
                ];
                menu_action(ui, b, Icon::Stop, "Stop", Kind::Danger, ways);
            } else {
                action(ui, b, Icon::Play, "Start", "", Kind::Plain, cmd(&["start"]));
            }
            let held = text(&b.read["pause"], "by") == "you";
            let (icon, words) = if held {
                (Icon::Play, "Resume")
            } else {
                (Icon::Pause, "Pause")
            };
            let verb = words.to_lowercase();
            action(ui, b, icon, words, "", Kind::Plain, cmd(&[&verb]));
        },
        |ui, b| {
            now(ui, b);
            split(ui);
            watchdog(ui, b);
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

/// A runner's row: its key, its name, its state, and its share of the week in words and as a number
type NowRow<'a> = (&'a str, &'a str, (String, Tone, bool), String, f32);

fn now(ui: &mut Ui, b: &mut Board) {
    let r = b.read.clone();
    let rows: Vec<NowRow> = RUNNERS
        .iter()
        .map(|(key, name)| {
            let id = if key.is_empty() { "runner" } else { key };
            let (words, share) = share(&r, id);
            (*key, *name, state(runner(&r, key)), words, share)
        })
        .collect();
    let (others, others_share) = share(&r, "others");
    let most = rows
        .iter()
        .map(|x| x.4)
        .fold(others_share, f32::max)
        .max(1.0);
    // the share column takes what is left of the card: a scroll area has no end, so the table is told where the card's is
    let label_w = rows
        .iter()
        .map(|x| x.3.as_str())
        .chain([others.as_str()])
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
            inset(ui, |ui| TableBuilder::new(ui)
                .id_salt("now")
                .vscroll(false)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(2.0 * CONTROL_HIGH + 4.0))
                .column(Column::auto().at_least(100.0))
                .column(Column::auto().at_least(110.0))
                .column(Column::remainder().at_least(100.0).clip(true)) // clipped: its bar must not widen it
                .header(HEAD_HIGH, |mut h| {
                    for name in ["", "Runner", "State", "Share of the week"] {
                        h.col(|ui| {
                            head_cell(ui);
                            ui.label(RichText::new(name).color(TEXT3));
                        });
                    }
                })
                .body(|mut body| {
                    for (key, name, (words, tone, session), share_words, share) in rows {
                        let running = runner(&r, key)["running"].as_bool() == Some(true);
                        body.row(CONTROL_HIGH, |mut row| {
                            row.col(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let owner = if key.is_empty() { "runner" } else { key };
                                let lane = if key.is_empty() { "queue" } else { key };
                                row_buttons(ui, b, owner, lane, session, running);
                            });
                            row.col(|ui| {
                                dot(ui, tone.colour(), true);
                                ui.label(RichText::new(name).color(TEXT));
                            });
                            row.col(|ui| {
                                ui.label(RichText::new(&words).color(tone.colour()));
                            });
                            row.col(|ui| share_bar(ui, share / most, &share_words, label_w));
                        });
                    }
                    body.row(CONTROL_HIGH, |mut row| {
                        row.col(|_| {});
                        row.col(|ui| {
                            ui.add_space(14.0); // a dot and the gap after it
                            ui.label(RichText::new("Others").color(TEXT2));
                        });
                        row.col(|_| {});
                        row.col(|ui| share_bar(ui, others_share / most, &others, label_w));
                    });
                }));
        });
}

/// A runner's share of the week as a thin bar, the largest share filling it, and its words at the bar's right end,
/// the numbers lined up there. The bar is as long as the column leaves, so a wide card has a long bar (the same
/// length for every row: the words' slot is as wide as the widest). No track behind the bar: a track reads as a
/// scale to 100 %, and these only compare the runners
fn share_bar(ui: &mut Ui, of_most: f32, words: &str, label_w: f32) {
    let label_w = label_w + 4.0; // a point or two of air at the right edge, which would cut the % sign
    let room = (ui.available_width() - label_w - ui.spacing().item_spacing.x).max(24.0);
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
        |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(words).color(TEXT2));
        },
    );
}

/// What a runner's own sessions used of the week: its units over the week's unit (the Usage card's way)
fn share(r: &Value, key: &str) -> (String, f32) {
    let unit = num(&r["usage"], "week_unit");
    let x = num(&r["shares"], key) / if unit > 0.0 { unit } else { 1.0 };
    let words = if x < 0.5 {
        "< 1 %".to_string()
    } else {
        format!("{x:.0} %")
    };
    (words, x as f32)
}

fn watchdog(ui: &mut Ui, b: &mut Board) {
    let w = &b.read["watchdog"];
    let on = w["running"].as_bool() == Some(true);
    let doctors = fact(
        format!("{} of {}", count(w, "doctors"), count(w, "doctors_max")),
        "doctors in 12 h",
        Tone::Plain,
    );
    let (icon, tone, words) = if on {
        (Icon::Fine, Tone::Good, "On")
    } else {
        (Icon::Alert, Tone::Bad, "Off")
    };
    grid(ui, "watchdog", 2, |ui| {
        row(ui, "Watchdog", |ui| {
            ui.add(icon.image(16.0, tone.colour()));
            ui.label(RichText::new(words).color(tone.colour()));
            facts(ui, &[doctors]);
        });
    });
}

/// While the gate holds the builds: "Builds wait for room", when, and when it looks again
pub fn band(ui: &mut Ui, b: &mut Board) {
    let p = &b.read["runner"]["paused"];
    if text(p, "until").is_empty() {
        return;
    }
    let detail = format!(
        "Room about {}, looks again {}",
        text(p, "until"),
        text(p, "next_look")
    );
    callout(ui, Tone::Warn, Icon::Pause, "Builds wait for room", &detail);
}

pub fn stuck(ui: &mut Ui, b: &mut Board) {
    let all = list(&b.read["stuck"]).to_vec();
    if all.is_empty() {
        status(ui, Icon::Fine, Tone::Good, "Nothing stuck", &[]);
    }
    for x in all {
        let words = x.as_str().unwrap_or(text(&x, "title")).to_string();
        status(ui, Icon::Alert, Tone::Bad, &words, &[]);
    }
}

/// A runner's icons at its row's start: Start while it does not run, else Pause (Resume once paused by you), and Session
fn row_buttons(ui: &mut Ui, b: &mut Board, owner: &str, lane: &str, session: bool, running: bool) {
    let held = !text(&b.read["lane_pauses"], lane).is_empty();
    if !running {
        quiet(ui, b, Icon::Play, "Start", owner, true, cmd(&[&format!("start-{lane}")]));
    } else if held {
        quiet(ui, b, Icon::Play, "Resume", owner, true, cmd(&["resume", lane]));
    } else {
        quiet(ui, b, Icon::Pause, "Pause", owner, true, cmd(&["pause", lane]));
    }
    let why = (!session).then_some("Nothing builds, so no session runs to open.");
    let found = runner_session(&b.read, lane).map(|(pid, label)| cmd(&["session-window", &pid, &label]));
    quiet_why(ui, b, Icon::Session, "Session", owner, why, found.unwrap_or_default());
}
