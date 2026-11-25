// A lane's In flight part: the item, its title, its facts in a grid, how far it is (a progress bar) and its
// stages side by side, each with its mark (done, running, to come, failed, held), straight in the part, no box around it;
// with nothing in flight, the last release (a grid row) or "Nothing builds or ships now."; a lane that could not be read says
// why in red. Drawn from the typed flight (reader/flight.rs, tools.rs). As the terminal board's Flight.tsx.
// The gate's hold is said once for all lanes (the band), and in each lane by its header's pill and
// its Queue's pause row, not again here. It holds the runner only; the tests job has its own part (testruns.rs).
// A VIP item (its flight says so, by the item's id) has a VIP pill right of its title and a violet bar, not green.
use crate::cards::{part, Head};
use crate::controls::{web_link, Controls, Kind};
use crate::icons::Icon;
use crate::links::Links;
use crate::parts::{cut, grid, grid_least, pill, quiet, row};
use crate::read::{holds, runner_session, Lane};
use crate::reader::flight::{By, Flight, InFlight};
use crate::reader::queue::QueueRow;
use crate::reader::sessions::RunnerSession;
use crate::reader::shipping::StageState;
use crate::reader::stagelog::Want;
use crate::reader::stages::{Stage, StageName};
use crate::run::cmd;
use crate::theme::{
    regular, semibold, Tone, AMBER, BODY, GREEN, RED, SMALL, TEXT, TEXT2, TEXT3, VIOLET,
};
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, Color32, Label, RichText, Ui};

/// What the Push and Live cells say on hover: they open nothing (cards are calm, one click opens one thing)
const PUSH_HOVER: &str = "Pushes the commit to main when the check passes. Nothing to open.";
const LIVE_HOVER: &str = "Done when the runners restart on the new build. Nothing to open.";
/// What the Build stage says on hover while its session has steps to read, running or over: it opens them (tips.rs has the same words for Session)
const BUILD_HOVER: &str = "Shows the session's steps under this card.";
const PUSH_OPEN_HOVER: &str = "Shows the queue log's lines for this commit under this card.";
const RELEASE_HOVER: &str = "Shows the release's suite and cut logs under this card.";
use jiff::{tz::TimeZone, Timestamp};

/// A lane's In flight part
pub struct FlightPart;

impl FlightPart {
    pub fn show(ui: &mut Ui, b: &mut Board, l: &Lane, unit: Option<f64>) {
        let key = format!("{} IN FLIGHT", l.title);
        let owner = l.name.to_lowercase();
        let builder = crate::control::builder::LaneBuilder::of_key(l.key);
        let lane = builder.map_or(l.key, |b| b.row.1); // a lane's builders share its Pause
        let head = builder.map_or("In flight".to_string(), |b| {
            format!("In flight, builder {}", b.n)
        });
        b.sync_stage(l.key, l.flight.as_ref().ok().and_then(InFlight::item));
        part(
            ui,
            b,
            true,
            Head::new(&key, &head),
            |ui, b| {
                let held = holds(&b.read).lanes.contains_key(lane);
                let (icon, words, verb) = if held {
                    (Icon::Play, "Resume runner", "resume")
                } else {
                    (Icon::Pause, "Pause runner", "pause")
                };
                Controls::action(ui, b, icon, words, &owner, Kind::Plain, cmd(&[verb, lane]));
            },
            |ui, b| {
                if l.key == "tools" {
                    let by = match &l.flight {
                        Ok(InFlight::Item(Flight {
                            by: Some(By::Hand), ..
                        })) => "by hand",
                        _ => "by the tools runner",
                    };
                    quiet(
                        ui,
                        format!("From ~/.pr-watch-dev/queue/tools, built {by}"),
                        TEXT3,
                    );
                }
                let building = l.queue.rows.iter().find(|x| x.building); // under In flight, not in Queue
                                                                         // the queue's building item replaces "Nothing builds or ships now." (honest state)
                if let (Ok(_), Ok(InFlight::Nothing | InFlight::Released { .. }), Some(x)) =
                    (&l.runner, &l.flight, building)
                {
                    return Self::building_row(ui, l.key, x, x.vip);
                }
                match (&l.runner, &l.flight) {
                    // not "nothing runs": what runs is not known
                    (Err(why), _) | (_, Err(why)) => quiet(ui, why.to_string(), RED),
                    (_, Ok(InFlight::Item(f))) => {
                        let session = runner_session(&b.read, l.key);
                        if let Some(name) = Self::item(ui, b, l.key, f, unit, session, f.vip) {
                            b.press_stage(l.key, name, f);
                        }
                        if let Some(x) = building
                            .filter(|x| crate::room::plain(&x.title) != crate::room::plain(&f.item))
                        {
                            Self::building_row(ui, l.key, x, x.vip);
                        }
                    }
                    (_, Ok(InFlight::Released { version, at })) => {
                        grid(ui, &format!("{} last release", l.key), 2, |ui| {
                            row(ui, "Last release", |ui| {
                                ui.add(Icon::Release.image(16.0, TEXT3));
                                ui.label(RichText::new(version).font(semibold(BODY)).color(TEXT));
                                if let Some(when) = at {
                                    ui.label(RichText::new(format!("at {when}")).color(TEXT3));
                                }
                            });
                        });
                    }
                    (_, Ok(InFlight::Nothing)) => quiet(ui, "Nothing builds or ships now.", TEXT3),
                }
            },
        );
    }

    /// The queue's building item, when In flight shows none or another: its title (a VIP pill after it) and how long it has built
    fn building_row(ui: &mut Ui, key: &str, x: &QueueRow, vip: bool) {
        grid(ui, &format!("{key} building"), 2, |ui| {
            row(ui, "Building", |ui| {
                let ran = x.ran.map(|ran| format!("for {ran}\u{a0}min"));
                // the title leaves room for how long, so the line ends inside the card
                let gap = ui.spacing().item_spacing.x;
                let tag = if vip {
                    Widths::text(ui.ctx(), "VIP", semibold(SMALL)) + 12.0 + gap
                } else {
                    0.0
                };
                let room = tag
                    + ran
                        .as_ref()
                        .map_or(0.0, |w| Widths::text(ui.ctx(), w, regular(BODY)) + gap);
                let line = egui::Layout::left_to_right(egui::Align::Center);
                ui.allocate_ui_with_layout(
                    egui::vec2(
                        (ui.available_width() - room).max(0.0),
                        ui.available_height(),
                    ),
                    line,
                    |ui| {
                        ui.label(RichText::new(&x.id).monospace().color(TEXT3)); // its name, as the queue rows show it
                        cut(
                            ui,
                            if x.part.is_empty() { &x.title } else { &x.part },
                            regular(BODY),
                            TEXT,
                        );
                        if vip {
                            pill(ui, "VIP", Tone::Vip, false);
                        }
                    },
                );
                if let Some(ran) = ran {
                    ui.label(RichText::new(ran).color(TEXT3));
                }
            });
        });
    }

    /// What a build cost in % of the week's room, as the card says it; "not known yet" when it, or the week's unit, is not known
    fn share(units: Option<f64>, unit: Option<f64>) -> String {
        units.zip(unit.filter(|u| *u > 0.0)).map_or(
            "not known yet".to_string(),
            |(u, unit)| match u / unit {
                x if x < 0.1 => "under 0.1 %".to_string(),
                x => format!("about {x:.1} %"),
            },
        )
    }

    /// The "This build" row: what it cost so far, and what a build like it usually costs
    fn this_build(f: &Flight, unit: Option<f64>) -> String {
        match (f.units, f.usual) {
            (None, None) => Self::share(None, unit),
            (units, usual) => format!(
                "{}, usually {}",
                Self::share(units, unit),
                Self::share(usual, unit)
            ),
        }
    }

    /// The Size row: the item's size as a pill, then its kind
    fn size_row(ui: &mut Ui, f: &Flight) {
        row(ui, "Size", |ui| {
            pill(ui, f.size.map_or("–", |s| s.word()), Tone::Plain, false);
            ui.label(RichText::new(f.kind.as_ref().map_or("", |k| k.word())).color(TEXT2));
        });
    }

    /// The rows under Parts: the commit, where the build runs, what it cost
    fn rest_rows(
        ui: &mut Ui,
        f: &Flight,
        unit: Option<f64>,
        web: &str,
        session: Option<RunnerSession>,
    ) {
        row(ui, "Commit", |ui| {
            ui.add(Icon::Commit.image(16.0, TEXT3));
            match Links::commit(web, f.pushed.as_deref().unwrap_or("")) {
                Some(url) => web_link(ui, &f.commit, &url),
                None => {
                    ui.label(RichText::new(&f.commit).monospace().color(TEXT3));
                }
            }
        });
        if let Some(s) = session {
            row(ui, "Runs on", |ui| match &s.runs_on {
                Ok(on) => {
                    let words = on.words(Timestamp::now(), &TimeZone::system()); // cut at the card's edge: the hover says the whole row
                    let hover = match &on.review {
                        Some((model, effort)) => format!(
                            "{words}\nThe review after this build runs on {model} at {effort}."
                        ),
                        None => words.clone(),
                    };
                    ui.add(egui::Label::new(RichText::new(words).color(TEXT3)).truncate())
                        .on_hover_text(hover);
                }
                Err(why) => {
                    ui.label(RichText::new("source unknown").color(RED))
                        .on_hover_text(why);
                }
            });
        }
        row(ui, "This build", |ui| {
            ui.label(RichText::new(Self::this_build(f, unit)).color(TEXT3));
        });
    }

    /// The item in flight, straight in its part: its title, its facts in a grid, the progress bar, then its stages side by side;
    /// `session` is the runner's session that builds it, whose row says where it runs and on which model; a `vip` item has a VIP
    /// pill right of its title and a violet bar; gives the stage whose name was pressed (one with a view to open)
    fn item(
        ui: &mut Ui,
        b: &mut Board,
        key: &str,
        f: &Flight,
        unit: Option<f64>,
        session: Option<RunnerSession>,
        vip: bool,
    ) -> Option<StageName> {
        let web = b.web.clone();
        let web = web.as_str();
        let steps = session.is_some();
        ui.horizontal_wrapped(|ui| {
            ui.add(Label::new(RichText::new(&f.item).font(semibold(BODY)).color(TEXT)).wrap());
            if vip {
                pill(ui, "VIP", Tone::Vip, false);
            }
        });
        let labels = Widths::text(ui.ctx(), "This build", regular(BODY)); // both grids keep their names this wide, so they line up
        let id = format!("{key} item facts");
        match &f.parts {
            None => grid_least(ui, &id, 2, labels, |ui| {
                Self::size_row(ui, f);
                Self::rest_rows(ui, f, unit, web, session);
            }),
            Some(p) => {
                // the Parts block is a fold with a table: it stands between two grids, not in a cell
                grid_least(ui, &id, 2, labels, |ui| Self::size_row(ui, f));
                ui.horizontal_top(|ui| {
                    // the name stands in the grids' name column, the fold in their value column
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let name = egui::vec2(labels + 12.0, crate::cards::TITLE_HIGH);
                    ui.allocate_ui_with_layout(
                        name,
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_size(name);
                            ui.label(RichText::new("Parts").color(TEXT2));
                        },
                    );
                    ui.vertical(|ui| crate::partslist::parts(ui, b, p, web));
                });
                grid_least(ui, &format!("{id} more"), 2, labels, |ui| {
                    Self::rest_rows(ui, f, unit, web, session)
                });
            }
        }
        ui.add(
            egui::ProgressBar::new(Self::progress(&f.stages))
                .desired_height(4.0)
                .fill(if vip { VIOLET } else { GREEN }),
        );
        let mut pressed = None;
        if f.stages.is_empty() {
            return pressed;
        }
        ui.columns(f.stages.len(), |c| {
            for (s, ui) in f.stages.iter().zip(c.iter_mut()) {
                let (mark, colour) = Self::mark(s);
                let opens = Want::of(f, s.name).is_some();
                let hover = match s.name {
                    StageName::Push if !opens => Some(PUSH_HOVER),
                    StageName::Live => Some(LIVE_HOVER),
                    _ => None,
                };
                let build = s.name == StageName::Build && (steps || !s.session.is_empty());
                let linked = opens || build;
                let cell = ui.scope(|ui| {
                    ui.horizontal(|ui| {
                        match mark {
                            Some(icon) => {
                                ui.add(icon.image(16.0, colour));
                            }
                            None => {
                                crate::spin::Spin::spinner(ui, 13.0, colour);
                            }
                        }
                        let name = RichText::new(s.name.word())
                            .font(semibold(BODY))
                            .color(if colour == TEXT3 { TEXT2 } else { TEXT });
                        if !linked {
                            ui.label(name);
                        } else {
                            let open = b.stage_open(key, s.name);
                            let button = ui.add(
                                egui::Button::new(name)
                                    .selected(open)
                                    .frame_when_inactive(false)
                                    .corner_radius(3.0)
                                    .min_size(egui::vec2(0.0, 22.0)),
                            );
                            match s.name {
                                StageName::Build => button.clone().on_hover_text(BUILD_HOVER),
                                StageName::Push => button.clone().on_hover_text(PUSH_OPEN_HOVER),
                                StageName::Release => button.clone().on_hover_text(RELEASE_HOVER),
                                _ => button.clone(),
                            };
                            if button.clicked() {
                                pressed = Some(s.name);
                            }
                        }
                    });
                    let value = format!("{} {}", s.value, s.unit);
                    if !value.trim().is_empty() {
                        ui.label(RichText::new(value.trim()).color(if s.stuck {
                            AMBER
                        } else {
                            TEXT2
                        }));
                    }
                    // a running Build says its session's last step, amber once it is quiet
                    let (detail, silent) = match &f.step {
                        Some(step)
                            if s.name == StageName::Build
                                && s.state == StageState::Running
                                && !s.stuck =>
                        {
                            step.line()
                        }
                        _ => (s.detail.clone(), false),
                    };
                    let say = match s.state {
                        StageState::Failed => RED,
                        _ if s.stuck || silent => AMBER,
                        _ => TEXT3,
                    };
                    cut(ui, &detail, regular(SMALL), say);
                });
                if let Some(words) = hover {
                    cell.response.on_hover_text(words);
                }
            }
        });
        pressed
    }

    /// A stage's mark and its colour: done a green check, running a spinner (amber when stuck), waiting a grey dashed circle, failed
    /// a red cross, held a grey pause
    fn mark(s: &Stage) -> (Option<Icon>, Color32) {
        match s.state {
            StageState::Done => (Some(Icon::Check), GREEN),
            StageState::Running if s.stuck => (None, AMBER),
            StageState::Running => (None, Tone::Accent.colour()),
            StageState::Failed => (Some(Icon::Close), RED),
            StageState::Held => (Some(Icon::Pause), TEXT3),
            StageState::Waits => (Some(Icon::Pending), TEXT3),
        }
    }

    /// How far the build is: each stage weighs its share, done whole, the running one up to now
    fn progress(stages: &[Stage]) -> f32 {
        let weight = |s: &Stage| s.weight.max(1.0);
        let total: f64 = stages.iter().map(weight).sum();
        let done: f64 = stages
            .iter()
            .map(|s| match s.state {
                StageState::Done => weight(s),
                StageState::Running => weight(s) * s.fraction.unwrap_or(0.5),
                _ => 0.0,
            })
            .sum();
        (done / total.max(1.0)) as f32
    }
}
