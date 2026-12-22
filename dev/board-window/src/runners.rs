use crate::cards::{part, section, Head};
use crate::confirm::{self, Ask};
use crate::controls::{dot, Controls, Kind};
use crate::gatewords::GateWords;
use crate::nosession::NoSession;
use crate::pausewhy;
use crate::reader::runner::State;
use crate::reader::shares::Shares;
use crate::rowstate::RowState;
use crate::run::{cmd, Cmd};
use crate::said::Said;
use crate::sessionview::{Target, View};
use crate::settings::settings;
use crate::snapshot::Snapshot;
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::{Board, Error};
use eframe::egui::{self, Align, Label, Layout, RichText, Ui};
use egui_extras::Column;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use prw_ui::tables::TableParts;
use prw_ui::theme::{self, regular, Tone, BODY, CONTROL_HIGH, SMALL_GAP};

const BTNS_WIDE: f32 = 2.0 * CONTROL_HIGH + 4.0;
const RUNNER_MIN: f32 = 96.0;
const STATE_MIN: f32 = 70.0;
const STATE_LEAST: f32 = 40.0;
const SHARE_MIN: f32 = 105.0;
const SHARE_SHORT: &str = "Share";
const INSET_X: f32 = 6.0;
const BTNS_GAP: f32 = 4.0;

pub const APP_FEATURES: &str = "App features";
pub const APP_BUGS: &str = "App bugs";
pub const AUTO_SCALE: &str = "Auto-scale workers";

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

pub fn auto_scale_switch_w(ui: &Ui, label: &str) -> f32 {
    SplitRow::sum_w(ui, &[SplitRow::label_w(ui, label), SplitRow::switch_w()])
}

pub fn auto_scale_switch(ui: &mut Ui, b: &mut Board, label: &str) {
    let t = theme::tokens(ui.ctx());
    let auto = b.snap.settings.auto_scale_workers;
    ui.label(RichText::new(label).color(t.muted));
    Controls::flip(ui, b, AUTO_SCALE, auto, |on| {
        cmd(&[
            "set-setting",
            "autoScaleWorkers",
            if on { "true" } else { "false" },
        ])
    });
}

pub fn actions_w(ui: &Ui, b: &Board) -> f32 {
    let auto_w = auto_scale_switch_w(ui, AUTO_SCALE);
    let pause_w = Controls::action_w(
        ui,
        if RowState::all_paused(&b.snap) {
            "Resume all"
        } else {
            "Pause all"
        },
    );
    let stop_w = Controls::action_w(
        ui,
        if b.snap.holds.stop.is_none() {
            "Stop all"
        } else {
            "Start all"
        },
    );
    SplitRow::sum_w(ui, &[auto_w, pause_w, stop_w])
}

pub fn actions(ui: &mut Ui, b: &mut Board) {
    auto_scale_switch(ui, b, AUTO_SCALE);
    if RowState::all_paused(&b.snap) {
        Controls::action(
            ui,
            b,
            Icon::Play,
            "Resume all",
            "",
            Kind::Plain,
            resume_calls(&b.snap),
        );
    } else if Controls::action(ui, b, Icon::Pause, "Pause all", "", Kind::Plain, vec![]) {
        pausewhy::ask(
            ui.ctx(),
            pausewhy::Ask::new("Why pause all?", "Pause all", cmd(&["pause", "all"])),
        );
    }
    if b.snap.holds.stop.is_none() {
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
}

pub fn body(ui: &mut Ui, b: &mut Board) {
    ui.horizontal_wrapped(|ui| {
        actions(ui, b);
    });
    now(ui, b);
    View::under(ui, b, "runners");
}

pub fn runners(ui: &mut Ui, b: &mut Board) {
    let right_w = actions_w(ui, b);
    section(
        ui,
        b,
        true,
        &Head::new("RUNNERS", "Runners")
            .facts(RowState::counts(&b.snap))
            .actions_width(right_w),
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
            View::under(ui, b, "runners");
        },
    );
}

pub fn resume_calls(snap: &Snapshot) -> Cmd {
    if RowState::top_paused(snap) {
        cmd(&["resume"])
    } else {
        crate::rowstate::LANES
            .iter()
            .map(|lane| vec!["resume".to_string(), lane.to_string()])
            .collect()
    }
}

pub(crate) fn stop_now(b: &Board, cmd: Cmd) -> Ask {
    let (title, lines) = stop_now_words(&b.snap);
    Ask::new(&title, lines, "Stop now", Icon::Stop, cmd)
}

pub fn stop_now_words(snap: &Snapshot) -> (String, Vec<String>) {
    let ending: Vec<String> = snap
        .sessions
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

struct NowRow<'a> {
    key: &'a str,
    name: &'a str,
    words: String,
    hover: String,
    tone: Tone,
    why: Option<String>,
    share: Share,
    running: bool,
    read: bool,
}

pub(crate) fn show_shares(snap: &Snapshot) -> bool {
    let step = crate::sources::Sources::in_use(&snap.settings);
    match step {
        crate::reader::sources::Step::Subscription => true,
        crate::reader::sources::Step::Agy(_, crate::reader::sources::Way::Subscription) => {
            matches!(&*snap.shares, Ok(Some(_)))
        }
        _ => false,
    }
}

fn idle_hover(snap: &Snapshot, lane: &str) -> String {
    let step = crate::sources::Sources::in_use(&snap.settings);
    let why = snap
        .lane(lane)
        .and_then(crate::lanehead::LaneHead::idle_words);
    if step.is_api() {
        return why.unwrap_or_default();
    }
    let u = snap.pace_usage();
    let gate = GateWords::now_line(u.gate.mode, u, &TimeZone::system())
        .into_iter()
        .map(|(w, _)| w)
        .collect::<Vec<_>>()
        .join(" ");
    why.into_iter().chain([gate]).collect::<Vec<_>>().join("\n")
}

impl NowRow<'static> {
    fn all(snap: &Snapshot) -> Vec<NowRow<'static>> {
        let shares = &snap.shares;
        RUNNERS
            .iter()
            .map(|(key, name)| {
                let id = if key.is_empty() { "runner" } else { key };
                let lane = if key.is_empty() { "queue" } else { key };
                let share = share(shares, id);
                let err = Err(Error::Unread("not read".into()));
                let runner = snap.lane(lane).map_or(&err, |l| &l.runner);
                let (Said { words, tip }, tone, building) = RowState::of(snap, lane, runner);
                let waits = runner.as_ref().is_ok_and(|r| r.state == State::Waiting)
                    && words.starts_with("Waiting");
                let hover = if waits {
                    idle_hover(snap, lane)
                } else if tip.is_empty() {
                    words.clone()
                } else {
                    tip
                };
                let why = NoSession::row_why(snap, lane, runner, building);
                let running = runner.as_ref().is_ok_and(|r| r.running);
                let read = runner.is_ok();
                NowRow {
                    key,
                    name,
                    words,
                    hover,
                    tone,
                    why,
                    share,
                    running,
                    read,
                }
            })
            .collect()
    }

    fn draw(
        &self,
        row: &mut egui_extras::TableRow<'_, '_>,
        b: &mut Board,
        has_shares: bool,
        most: Option<f32>,
        label_w: f32,
    ) {
        row.col(|ui| {
            ui.spacing_mut().item_spacing.x = BTNS_GAP;
            let owner = if self.key.is_empty() {
                "runner"
            } else {
                self.key
            };
            let lane = if self.key.is_empty() {
                "queue"
            } else {
                self.key
            };
            row_buttons(
                ui,
                b,
                owner,
                lane,
                self.why.as_deref(),
                self.running,
                self.read,
            );
        });
        row.col(|ui| {
            let t = theme::tokens(ui.ctx());
            dot(ui, self.tone.colour(t), true);
            ui.add(Label::new(RichText::new(self.name).color(t.text)).truncate());
        });
        row.col(|ui| {
            let t = theme::tokens(ui.ctx());
            ui.add(
                Label::new(RichText::new(&self.words).color(self.tone.colour(t)))
                    .truncate()
                    .show_tooltip_when_elided(false),
            )
            .on_hover_text(&self.hover);
        });
        if has_shares {
            row.col(|ui| {
                share_cell(ui, &self.share, most, label_w);
            });
        }
    }
}

pub(crate) fn after_dot(ui: &mut Ui) {
    ui.add_space(theme::DOT_BOX.x + ui.spacing().item_spacing.x);
}

fn now(ui: &mut Ui, b: &mut Board) {
    let t = theme::tokens(ui.ctx());
    let has_shares = show_shares(&b.snap);
    let shares = &b.snap.shares;
    let rows = NowRow::all(&b.snap);
    let others = share(shares, "others");
    let label_w = rows
        .iter()
        .map(|x| x.share.words.as_str())
        .chain([others.words.as_str()])
        .map(|w| {
            ui.painter()
                .layout_no_wrap(w.to_string(), regular(BODY), t.muted)
                .size()
                .x
        })
        .fold(0.0, f32::max);
    let runner_w = rows
        .iter()
        .map(|x| {
            crate::widths::Widths::text(ui.ctx(), x.name, regular(BODY)) + theme::SECTION_GAP * 2.0
        })
        .fold(RUNNER_MIN, f32::max);
    let room = ui.available_width();
    let col_gap = ui.spacing().item_spacing.x;
    let share_least = label_w.max(crate::widths::Widths::text(
        ui.ctx(),
        SHARE_SHORT,
        regular(BODY),
    )) + SMALL_GAP;
    let left = room - INSET_X - BTNS_WIDE - runner_w - col_gap * 3.0;
    let bars = has_shares && left >= STATE_MIN + SHARE_MIN;
    let state_w = if has_shares {
        let state_want = rows
            .iter()
            .map(|x| crate::widths::Widths::text(ui.ctx(), &x.words, regular(BODY)))
            .chain(
                ["State"]
                    .into_iter()
                    .map(|w| crate::widths::Widths::text(ui.ctx(), w, regular(BODY))),
            )
            .fold(STATE_MIN, f32::max)
            + SMALL_GAP;
        if bars {
            state_want.min(left - SHARE_MIN)
        } else {
            (left - share_least).max(STATE_LEAST)
        }
    } else {
        STATE_MIN
    };
    let most = bars.then(|| most_share(shares));
    egui::ScrollArea::horizontal()
        .id_salt("now scroll")
        .show(ui, |ui| {
            ui.set_max_width(room);
            inset(ui, |ui| {
                let mut table = TableParts::striped(ui, ("now", has_shares))
                    .column(Column::exact(BTNS_WIDE))
                    .column(Column::exact(runner_w).clip(true));
                if has_shares {
                    table = table
                        .column(Column::exact(state_w).clip(true))
                        .column(Column::remainder().at_least(share_least).clip(true));
                } else {
                    table = table.column(Column::remainder().clip(true));
                }
                let heads: &[&str] = match (has_shares, bars) {
                    (true, true) => &["", "Runner", "State", "Share of use"],
                    (true, false) => &["", "Runner", "State", SHARE_SHORT],
                    (false, _) => &["", "Runner", "State"],
                };
                table
                    .header(HEAD_HIGH, |mut h| {
                        for name in heads {
                            h.col(|ui| {
                                head_cell(ui);
                                if *name == "Runner" {
                                    after_dot(ui);
                                }
                                ui.add(Label::new(RichText::new(*name).color(t.faint)).truncate());
                            });
                        }
                    })
                    .body(|mut body| {
                        for row_data in &rows {
                            body.row(TableParts::ROW_HIGH, |mut row| {
                                row_data.draw(&mut row, b, has_shares, most, label_w);
                            });
                        }
                        if has_shares {
                            body.row(TableParts::ROW_HIGH, |mut row| {
                                row.col(|_| {});
                                row.col(|ui| {
                                    after_dot(ui);
                                    ui.label(RichText::new("Other").color(t.muted));
                                });
                                row.col(|_| {});
                                row.col(|ui| share_cell(ui, &others, most, label_w));
                            });
                        }
                    })
            });
        });
}

fn share_cell(ui: &mut Ui, share: &Share, most: Option<f32>, label_w: f32) {
    match most {
        Some(most) => share_bar(ui, share.bar / most, share, label_w),
        None => {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                share_words(ui, share);
            });
        }
    }
}

fn share_bar(ui: &mut Ui, of_most: f32, share: &Share, label_w: f32) {
    let t = theme::tokens(ui.ctx());
    let label_w = label_w + 4.0;
    let room = (ui.available_width() - label_w - ui.spacing().item_spacing.x).max(6.0);
    ui.scope(|ui| {
        ui.visuals_mut().extreme_bg_color = egui::Color32::TRANSPARENT;
        ui.add(
            egui::ProgressBar::new(of_most.clamp(0.0, 1.0))
                .desired_width(room)
                .desired_height(theme::STEP_BAR_HIGH)
                .fill(t.blue),
        );
    });
    ui.allocate_ui_with_layout(
        egui::vec2(label_w, ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center),
        |ui| share_words(ui, share),
    );
}

pub(crate) fn share_words(ui: &mut Ui, share: &Share) {
    let t = theme::tokens(ui.ctx());
    ui.add_space(theme::ROW_GAP);
    let (colour, hover) = match &share.why {
        Some(why) => (Tone::Red.colour(t), why.as_str()),
        None => (t.muted, ""),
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

fn row_buttons(
    ui: &mut Ui,
    b: &mut Board,
    owner: &str,
    lane: &str,
    why: Option<&str>,
    running: bool,
    read: bool,
) {
    let held = RowState::paused_by_you(&b.snap, lane).is_some();
    let unread = (!read).then_some("State not read yet");
    if !running {
        Controls::quiet_why(
            ui,
            b,
            Icon::Play,
            "Start",
            owner,
            unread,
            if read {
                cmd(&[&format!("start-{lane}")])
            } else {
                vec![]
            },
        );
    } else if held {
        Controls::quiet_why(
            ui,
            b,
            Icon::Play,
            "Resume",
            owner,
            unread,
            if read { cmd(&["resume", lane]) } else { vec![] },
        );
    } else if Controls::quiet_why(ui, b, Icon::Pause, "Pause", owner, unread, vec![]) {
        pausewhy::ask(
            ui.ctx(),
            pausewhy::Ask::new(
                "Why pause?",
                format!("Pause {owner}").trim(),
                cmd(&["pause", lane]),
            ),
        );
    }
    if Controls::session(ui, b, owner, why, false) {
        if let Some(s) = b.snap.runner_session(lane).cloned() {
            b.open_session("runners", Target::of_runner(&s));
        }
    }
}
