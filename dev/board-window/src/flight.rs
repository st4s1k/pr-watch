use crate::cards::{part, Head};
use crate::controls::{web_link, Controls, Kind};
use crate::flightfacts::{Facts, FlightFacts};
use crate::lanehead::LaneHead;
use crate::links::Links;
use crate::parts::{cut, grid, grid_least, pill, quiet, row};
use crate::pausewhy;
use crate::prioritypill::PriorityPill;
use crate::reader::flight::{By, Flight, InFlight};
use crate::reader::items::Priority;
use crate::reader::partsrow::PartsRow;
use crate::reader::queue::QueueRow;
use crate::reader::runner::State;
use crate::reader::sessions::RunnerSession;
use crate::reader::shipping::StageState;
use crate::reader::stagelog::Want;
use crate::reader::stages::{Stage, StageName};
use crate::reader::stuck;
use crate::run::cmd;
use crate::snapshot::{Lane, Snapshot};
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, Color32, Label, RichText, Ui};
use num_traits::ToPrimitive;
use prw_ui::icons::Icon;
use prw_ui::theme::{self, regular, semibold, Palette, Tone, BODY, SMALL};

const PUSH_HOVER: &str = "Pushes the commit to main when the check passes. Nothing to open.";
const LIVE_HOVER: &str = "Done when the runners restart on the new build. Nothing to open.";
const PLAN_HOVER: &str = "Opens the plan session under In flight";
const BUILD_HOVER: &str = "Shows the session's steps under this card.";
const PUSH_OPEN_HOVER: &str = "Shows the queue log's lines for this commit under this card.";
const RELEASE_HOVER: &str = "Shows the release's suite and cut logs under this card.";
use jiff::{tz::TimeZone, Timestamp};

pub struct FlightPart;

impl FlightPart {
    fn has_more_workers(b: &Board, l: &Lane) -> bool {
        b.snap.workers(l.key).iter().any(|each| {
            each.runner.as_ref().is_ok_and(|r| r.running)
                || matches!(each.flight, Ok(InFlight::Item(_)))
        })
    }

    fn is_building(l: &Lane) -> bool {
        matches!(l.flight, Ok(InFlight::Item(_)))
            || l.queue.rows.iter().any(|x| x.building)
            || l.runner
                .as_ref()
                .is_ok_and(|r| matches!(r.state, State::Building | State::Shipping))
    }

    pub fn show(ui: &mut Ui, b: &mut Board, l: &Lane, unit: Option<f64>) {
        let key = format!("{} IN FLIGHT", l.title);
        let owner = l.name.to_lowercase();
        let worker = crate::control::worker::LaneWorker::of_key(l.key);
        let lane = worker.map_or(l.key, |b| b.row.1);
        let head = match worker {
            Some(w) => format!("In flight, worker {}", w.n),
            None if Self::has_more_workers(b, l) => "In flight, worker 1".to_string(),
            None => "In flight".to_string(),
        };
        let mut part_head = Head::new(&key, &head).boxed();
        if worker.is_none() {
            let held = b.snap.holds.lanes.contains_key(lane);
            let action = if held {
                "Resume runner"
            } else {
                "Pause runner"
            };
            part_head = part_head.actions_width(Controls::action_w(ui, action));
        }
        if !Self::is_building(l) {
            if let Some((words, tone, busy)) = l
                .wait
                .as_deref()
                .and_then(|raw| LaneHead::wait_chip(raw, Snapshot::gate_wait(l)))
            {
                part_head = part_head.pill(words, tone, busy);
            }
        }
        b.sync_stage(l.key, l.flight.as_ref().ok().and_then(InFlight::item));
        part(
            ui,
            b,
            worker.is_none(),
            &part_head,
            |ui, b| {
                if worker.is_some() {
                    return;
                }
                let held = b.snap.holds.lanes.contains_key(lane);
                if held {
                    Controls::action(
                        ui,
                        b,
                        Icon::Play,
                        "Resume runner",
                        &owner,
                        Kind::Plain,
                        cmd(&["resume", lane]),
                    );
                } else if Controls::action(
                    ui,
                    b,
                    Icon::Pause,
                    "Pause runner",
                    &owner,
                    Kind::Plain,
                    vec![],
                ) {
                    pausewhy::ask(
                        ui.ctx(),
                        pausewhy::Ask::new(
                            "Why pause runner?",
                            format!("Pause runner {owner}").trim(),
                            cmd(&["pause", lane]),
                        ),
                    );
                }
            },
            |ui, b| {
                let tok = theme::tokens(ui.ctx());
                if let Some(words) = Snapshot::gate_wait(l) {
                    quiet(ui, words, tok.muted);
                }
                if l.key == "tools" {
                    let by = match &l.flight {
                        Ok(InFlight::Item(f)) if matches!(f.by, Some(By::Hand)) => "by hand",
                        _ => "by the tools runner",
                    };
                    quiet(
                        ui,
                        format!("From ~/.pr-watch-dev/queue/tools, built {by}"),
                        tok.faint,
                    );
                }
                let building = l.queue.rows.iter().find(|x| x.building);
                if let (
                    Ok(_),
                    Ok(InFlight::Nothing | InFlight::Released { .. } | InFlight::Shipped { .. }),
                    Some(x),
                ) = (&l.runner, &l.flight, building)
                {
                    return Self::building_row(ui, l.key, x);
                }
                match (&l.runner, &l.flight) {
                    (Err(why), _) | (_, Err(why)) => quiet(ui, why.to_string(), tok.red),
                    (_, Ok(InFlight::Item(f))) => {
                        let session = b.snap.runner_session(l.key).cloned();
                        if let Some(name) = Self::item(ui, b, l, f, unit, session, f.priority) {
                            b.press_stage(l.key, name, f);
                        }
                        if let Some(x) = building.filter(|x| Self::shows_building_row(x, &f.item)) {
                            Self::building_row(ui, l.key, x);
                        }
                    }
                    (_, Ok(InFlight::Released { version, at })) => {
                        grid(ui, &format!("{} last release", l.key), 2, |ui| {
                            row(ui, "Last release", |ui| {
                                Self::lead_icon(ui, Icon::Release);
                                ui.label(
                                    RichText::new(version).font(semibold(BODY)).color(tok.text),
                                );
                                if let Some(when) = at {
                                    ui.label(RichText::new(format!("at {when}")).color(tok.faint));
                                }
                            });
                        });
                    }
                    (
                        _,
                        Ok(InFlight::Shipped {
                            item,
                            commit,
                            at,
                            release,
                            parts,
                        }),
                    ) => {
                        let web = b.web.clone();
                        grid(ui, &format!("{} last shipped", l.key), 2, |ui| {
                            row(ui, "Last shipped", |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    Self::lead_icon(ui, Icon::Release);
                                    let title =
                                        RichText::new(item).font(semibold(BODY)).color(tok.text);
                                    ui.add(Label::new(title).wrap());
                                    Self::commit_link(ui, &web, commit, commit);
                                    ui.label(RichText::new(format!("at {at}")).color(tok.faint));
                                });
                            });
                        });
                        quiet(ui, release, tok.faint);
                        if let Some(p) = parts {
                            let labels = Widths::text(ui.ctx(), "This build", regular(BODY));
                            Self::parts_list(ui, b, p, &web, labels);
                        }
                        let left = parts.as_ref().is_some_and(|p| {
                            p.list
                                .iter()
                                .any(|l| l.mark != crate::reader::parts::PartMark::Done)
                        });
                        if let Some(x) = FlightFacts::queue_row(l, item).filter(|_| left) {
                            grid(ui, &format!("{} last shipped facts", l.key), 2, |ui| {
                                Self::facts_row(ui, FlightFacts::of(x));
                            });
                            FlightFacts::takes(ui, x);
                            FlightFacts::text(ui, b, l.title, x);
                        }
                    }
                    (_, Ok(InFlight::Nothing)) => {
                        quiet(ui, "Nothing builds or ships now.", tok.faint);
                    }
                }
            },
        );
    }

    fn building_row(ui: &mut Ui, key: &str, x: &QueueRow) {
        let tok = theme::tokens(ui.ctx());
        grid(ui, &format!("{key} building"), 2, |ui| {
            row(ui, "Building", |ui| {
                let ran = x.ran.map(|ran| format!("for {ran}\u{a0}min"));
                let gap = ui.spacing().item_spacing.x;
                let room = ran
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
                        ui.label(RichText::new(&x.id).monospace().color(tok.faint));
                        cut(
                            ui,
                            if x.part.is_empty() { &x.title } else { &x.part },
                            regular(BODY),
                            tok.text,
                        );
                    },
                );
                if let Some(ran) = ran {
                    ui.label(RichText::new(ran).color(tok.faint));
                }
            });
            Self::facts_row(ui, FlightFacts::of(x));
        });
    }

    fn share(units: Option<f64>, unit: Option<f64>) -> String {
        units
            .zip(unit.filter(|u| *u > 0.0))
            .map_or("not known yet".to_string(), |(u, unit)| {
                crate::reader::estimate::Estimate::week_share(u / unit)
            })
    }

    fn this_build(f: &Flight, row: Option<&QueueRow>, unit: Option<f64>) -> String {
        if let Some(est) = f
            .estimate
            .as_ref()
            .or_else(|| row.and_then(|r| r.estimate.as_ref()))
            .filter(|e| e.source != crate::reader::sources::Step::Subscription)
        {
            return est.short();
        }
        if let Some(src) = f
            .source
            .filter(|s| *s != crate::reader::sources::Step::Subscription)
        {
            return format!("no estimate on {} yet", src.short_name());
        }
        Self::this_build_line(f.units, f.usual, unit)
    }

    pub(crate) fn this_build_line(
        units: Option<f64>,
        usual: Option<f64>,
        unit: Option<f64>,
    ) -> String {
        match (units, usual) {
            (None, None) => Self::share(None, unit),
            (units, usual) => format!(
                "{}, usually {}",
                Self::share(units, unit),
                Self::share(usual, unit)
            ),
        }
    }

    fn facts_row(ui: &mut Ui, facts: Facts) {
        let tok = theme::tokens(ui.ctx());
        row(ui, "Size", |ui| {
            PriorityPill(facts.priority).show(ui);
            pill(ui, &facts.size, Tone::Muted, false);
            ui.label(RichText::new(facts.kind).color(tok.muted));
        });
    }

    fn size_row(ui: &mut Ui, f: &Flight, x: Option<&QueueRow>) {
        if let Some(x) = x {
            return Self::facts_row(ui, FlightFacts::of(x));
        }
        let tok = theme::tokens(ui.ctx());
        row(ui, "Size", |ui| {
            PriorityPill(f.priority).show(ui);
            pill(ui, f.size.map_or("–", |s| s.word()), Tone::Muted, false);
            ui.label(RichText::new(f.kind.as_ref().map_or("", |k| k.word())).color(tok.muted));
        });
    }

    fn lead_icon(ui: &mut Ui, icon: Icon) {
        let tok = theme::tokens(ui.ctx());
        ui.add(icon.image(16.0).tint(tok.faint));
    }

    fn commit_link(ui: &mut Ui, web: &str, commit: &str, sha: &str) {
        let tok = theme::tokens(ui.ctx());
        match Links::commit(web, sha) {
            Some(url) => web_link(ui, commit, &url),
            None => {
                ui.label(RichText::new(commit).monospace().color(tok.faint));
            }
        }
    }

    fn parts_list(ui: &mut Ui, b: &mut Board, p: &PartsRow, web: &str, labels: f32) {
        let tok = theme::tokens(ui.ctx());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let name = egui::vec2(labels + 12.0, crate::cards::TITLE_HIGH);
            ui.allocate_ui_with_layout(
                name,
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_size(name);
                    ui.label(RichText::new("Parts").color(tok.muted));
                },
            );
            ui.vertical(|ui| crate::partslist::parts(ui, b, p, web));
        });
    }

    fn rest_rows(
        ui: &mut Ui,
        f: &Flight,
        shipped: Option<&QueueRow>,
        unit: Option<f64>,
        web: &str,
        session: Option<RunnerSession>,
    ) {
        let tok = theme::tokens(ui.ctx());
        row(ui, "Commit", |ui| {
            Self::lead_icon(ui, Icon::Commit);
            Self::commit_link(ui, web, &f.commit, f.pushed.as_deref().unwrap_or(""));
        });
        if let Some(s) = session {
            row(ui, "Runs on", |ui| match &s.runs_on {
                Ok(on) => {
                    let words = on.words(Timestamp::now(), &TimeZone::system());
                    let mut hover = match &on.review {
                        Some((model, effort)) => format!(
                            "{words}\nThe review after this build runs on {model} at {effort}."
                        ),
                        None => words.clone(),
                    };
                    if let Some(why) = &on.skip_why {
                        hover = format!("{hover}\n{why}");
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(RichText::new(words).color(tok.faint))
                                    .truncate()
                                    .show_tooltip_when_elided(false),
                            )
                            .on_hover_text(&hover);
                            if let Some(link) = &on.link {
                                crate::controls::web_link(ui, "Cloud session", link);
                            }
                        });
                        if let Some(why) = &on.skip_why {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(why).font(regular(SMALL)).color(tok.faint),
                                )
                                .truncate()
                                .show_tooltip_when_elided(false),
                            )
                            .on_hover_text(&hover);
                        }
                    });
                }
                Err(why) => {
                    ui.label(RichText::new("source unknown").color(tok.red))
                        .on_hover_text(why);
                }
            });
        }
        row(ui, "This build", |ui| {
            let label =
                ui.label(RichText::new(Self::this_build(f, shipped, unit)).color(tok.faint));
            if let Some(hover) = shipped
                .and_then(|r| r.estimate.as_ref())
                .and_then(crate::reader::estimate::Estimate::hover)
            {
                label.on_hover_text(hover);
            }
        });
    }

    fn item(
        ui: &mut Ui,
        b: &mut Board,
        l: &Lane,
        f: &Flight,
        unit: Option<f64>,
        session: Option<RunnerSession>,
        priority: Priority,
    ) -> Option<StageName> {
        let tok = theme::tokens(ui.ctx());
        let key = l.key;
        let stages = stuck::on_stages(&f.stages, l.stuck.as_ref());
        let web = b.web.clone();
        let web = web.as_str();
        let steps = session.is_some();
        let shipped = FlightFacts::queue_row(l, &f.item);
        ui.horizontal_wrapped(|ui| {
            ui.add(Label::new(RichText::new(&f.item).font(semibold(BODY)).color(tok.text)).wrap());
        });
        let labels = Widths::text(ui.ctx(), "This build", regular(BODY));
        let id = format!("{key} item facts");
        match &f.parts {
            None => grid_least(ui, &id, 2, labels, |ui| {
                Self::size_row(ui, f, shipped);
                Self::rest_rows(ui, f, shipped, unit, web, session);
            }),
            Some(p) => {
                grid_least(ui, &id, 2, labels, |ui| Self::size_row(ui, f, shipped));
                Self::parts_list(ui, b, p, web, labels);
                grid_least(ui, &format!("{id} more"), 2, labels, |ui| {
                    Self::rest_rows(ui, f, shipped, unit, web, session);
                });
            }
        }
        if let Some(shipped) = shipped {
            FlightFacts::takes(ui, shipped);
            FlightFacts::text(ui, b, l.title, shipped);
        }
        ui.add(
            egui::ProgressBar::new(Self::progress(&stages))
                .desired_height(4.0)
                .fill(if priority.goes_first() {
                    tok.violet
                } else {
                    tok.green
                }),
        );
        if !f.earlier.is_empty() {
            quiet(ui, &f.earlier, tok.faint);
        }
        let mut pressed = None;
        if stages.is_empty() {
            return pressed;
        }
        ui.columns(stages.len(), |c| {
            for (s, ui) in stages.iter().zip(c.iter_mut()) {
                let (mark, colour) = Self::mark(s, tok);
                let opens = Want::of(f, s.name).is_some();
                let hover = match s.name {
                    StageName::Push if !opens => Some(PUSH_HOVER),
                    StageName::Live => Some(LIVE_HOVER),
                    _ => None,
                };
                let sessioned = matches!(s.name, StageName::Plan | StageName::Build)
                    && (!s.session.is_empty()
                        || (s.agy && !s.live.as_os_str().is_empty())
                        || (steps && s.state == StageState::Running));
                let linked = opens || sessioned;
                let cell = ui.scope(|ui| {
                    ui.horizontal(|ui| {
                        match mark {
                            Some(icon) => {
                                ui.add(icon.image(16.0).tint(colour));
                            }
                            None => {
                                crate::spin::Spin::spinner(ui, 13.0, colour);
                            }
                        }
                        let name = RichText::new(s.name.word()).font(semibold(BODY)).color(
                            if colour == tok.faint {
                                tok.muted
                            } else {
                                tok.text
                            },
                        );
                        if linked {
                            let open = b.stage_open(key, s.name);
                            let button = ui.add(
                                prw_ui::controls::button(name)
                                    .selected(open)
                                    .frame_when_inactive(false)
                                    .corner_radius(3.0)
                                    .min_size(egui::vec2(0.0, 22.0)),
                            );
                            match s.name {
                                StageName::Plan => button.clone().on_hover_text(PLAN_HOVER),
                                StageName::Build => button.clone().on_hover_text(BUILD_HOVER),
                                StageName::Push => button.clone().on_hover_text(PUSH_OPEN_HOVER),
                                StageName::Release => button.clone().on_hover_text(RELEASE_HOVER),
                                _ => button.clone(),
                            };
                            if button.clicked() {
                                pressed = Some(s.name);
                            }
                        } else {
                            ui.label(name);
                        }
                    });
                    let value = format!("{} {}", s.value, s.unit);
                    if !value.trim().is_empty() {
                        ui.label(RichText::new(value.trim()).color(if s.stuck {
                            tok.amber
                        } else {
                            tok.muted
                        }));
                    }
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
                        StageState::Failed => tok.red,
                        _ if s.stuck || silent => tok.amber,
                        _ => tok.faint,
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

    fn mark(s: &Stage, t: &Palette) -> (Option<Icon>, Color32) {
        match s.state {
            StageState::Done => (Some(Icon::Check), t.green),
            StageState::Running if s.stuck => (None, t.amber),
            StageState::Running => (None, Tone::Blue.colour(t)),
            StageState::Failed => (Some(Icon::Cross), t.red),
            StageState::Held => (Some(Icon::Pause), t.faint),
            StageState::Waits => (Some(Icon::Pending), t.faint),
        }
    }

    fn shows_building_row(building: &QueueRow, flight_item: &str) -> bool {
        !crate::reader::queue::matches_in_flight(&building.title, flight_item)
            && crate::room::plain(&building.title) != crate::room::plain(flight_item)
    }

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
        (done / total.max(1.0)).to_f32().unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "tests/flight.rs"]
mod tests;
