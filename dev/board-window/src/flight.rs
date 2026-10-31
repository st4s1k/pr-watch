// A lane's In flight part: the item, its title, its facts in a striped grid, how far it is (a progress bar) and its
// stages side by side, each with its mark (done, running, to come), straight in the part, no box around it; with
// nothing in flight, the last release (a grid row) or "Nothing builds or ships now." As the terminal board's Flight.tsx.
// The gate's hold is said once for all lanes (the callout over the board), and in each lane by its header's pill and
// its Queue's pause row, not again here.
use crate::cards::{part, split, Head};
use crate::controls::{action, web_link, Kind};
use crate::links::commit;
use crate::icons::Icon;
use crate::parts::{cut, grid, pill, quiet, row};
use crate::read::{holds, list, num, runner_session, text, Lane};
use crate::reader::sessions::RunnerSession;
use crate::reader::shipping::StageState;
use crate::run::cmd;
use crate::theme::{regular, semibold, Tone, BODY, GREEN, RED, SMALL, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{self, Label, RichText, Ui};
use jiff::{tz::TimeZone, Timestamp};
use serde_json::Value;

pub fn flight(ui: &mut Ui, b: &mut Board, l: &Lane) {
    let key = format!("{} IN FLIGHT", l.title);
    let owner = l.name.to_lowercase();
    part(
        ui,
        b,
        true,
        Head::new(&key, "In flight"),
        |ui, b| {
            // Session opens the runner's session in a window of its own; with none running it says so
            let session = runner_session(&b.read, l.key).map(|s| cmd(&["session-window", &s.pid, &s.label]));
            let open = |ui: &mut Ui, b: &mut Board, icon, words| {
                let go = session.clone().unwrap_or_default();
                if action(ui, b, icon, words, &owner, Kind::Plain, go) && session.is_none() {
                    b.failed.push(format!("{words} {owner}: no session runs now."));
                }
            };
            if !l.flight.is_null() {
                open(ui, b, Icon::Session, "Session");
            }
            let held = holds(&b.read).lanes.contains_key(l.key);
            let (icon, words, verb) = if held {
                (Icon::Play, "Resume", "resume")
            } else {
                (Icon::Pause, "Pause", "pause")
            };
            action(ui, b, icon, words, &owner, Kind::Plain, cmd(&[verb, l.key]));
        },
        |ui, b| {
            let r = &b.read;
            if l.key == "tools" {
                let by = if text(l.flight, "by") == "hand" {
                    "by hand"
                } else {
                    "by the tools runner"
                };
                quiet(ui, format!("From dev/queue/tools, built {by}"), TEXT3);
            }
            if l.key == "testfix" {
                let t = &r["tests_job"];
                let failed = list(&t["failed"]);
                let queued = failed
                    .iter()
                    .filter(|x| {
                        x["queued"].as_bool() == Some(true) || x["already"].as_bool() == Some(true)
                    })
                    .count();
                grid(ui, &format!("{} tests job", l.key), 2, |ui| {
                    row(ui, "Last run", |ui| {
                        ui.label(RichText::new(text(t, "tag")).font(semibold(BODY)).color(TEXT));
                        ui.add(Icon::Failed.image(16.0, Tone::Warn.colour()));
                        ui.label(
                            RichText::new(format!("{} failing, {queued} queued", failed.len()))
                                .color(Tone::Warn.colour()),
                        );
                    });
                    row(ui, "SonarQube", |ui| {
                        ui.label(RichText::new(text(t, "sonar")).color(TEXT3));
                    });
                });
                split(ui);
            }
            if !l.flight.is_null() {
                item(ui, l.key, l.flight, num(&r["usage"], "week_unit"), text(r, "web"), runner_session(r, l.key));
            } else if let Some(ship) = l.runner.as_ref().ok().and_then(|r| r.ship.as_ref()).filter(|s| s.release == StageState::Done) {
                let v = ship.version.as_str();
                let when = list(&r["releases"])
                    .iter()
                    .find(|x| text(x, "tag") == v)
                    .map(|x| text(x, "when"))
                    .unwrap_or("");
                grid(ui, &format!("{} last release", l.key), 2, |ui| {
                    row(ui, "Last release", |ui| {
                        ui.add(Icon::Release.image(16.0, TEXT3));
                        ui.label(RichText::new(v).font(semibold(BODY)).color(TEXT));
                        if !when.is_empty() {
                            ui.label(RichText::new(format!("at {when}")).color(TEXT3));
                        }
                    });
                });
            } else if let Err(why) = &l.runner {
                quiet(ui, why.as_str(), RED); // not "nothing runs": what runs is not known
            } else {
                quiet(ui, "Nothing builds or ships now.", TEXT3);
            }
        },
    );
}

/// The item in flight, straight in its part: its title, its facts in a grid, the progress bar, then its stages side by side;
/// `session` is the runner's session that builds it, whose row says where it runs and on which model
fn item(ui: &mut Ui, key: &str, f: &Value, unit: f64, web: &str, session: Option<RunnerSession>) {
    ui.add(
        Label::new(
            RichText::new(text(f, "item"))
                .font(semibold(BODY))
                .color(TEXT),
        )
        .wrap(),
    );
    let cost = |k| match num(f, k) / unit.max(1e-6) {
        x if x < 0.1 => "under 0.1 %".to_string(),
        x => format!("about {x:.1} %"),
    };
    grid(ui, &format!("{key} item facts"), 2, |ui| {
        row(ui, "Size", |ui| {
            pill(ui, text(f, "size"), Tone::Plain, false);
            ui.label(RichText::new(text(f, "kind")).color(TEXT2));
        });
        row(ui, "Commit", |ui| {
            ui.add(Icon::Commit.image(16.0, TEXT3));
            match commit(web, text(f, "pushed")) {
                Some(url) => web_link(ui, text(f, "commit"), &url),
                None => {
                    ui.label(RichText::new(text(f, "commit")).monospace().color(TEXT3));
                }
            }
        });
        if let Some(s) = session {
            row(ui, "Runs on", |ui| match &s.runs_on {
                Ok(on) => {
                    ui.label(RichText::new(on.words(Timestamp::now(), &TimeZone::system())).color(TEXT3));
                }
                Err(why) => {
                    ui.label(RichText::new("source unknown").color(RED)).on_hover_text(why);
                }
            });
        }
        row(ui, "This build", |ui| {
            ui.label(
                RichText::new(format!("{}, usually {}", cost("units"), cost("usual")))
                    .color(TEXT3),
            );
        });
    });
    let stages = list(&f["stages"]);
    ui.add(
        egui::ProgressBar::new(progress(stages))
            .desired_height(4.0)
            .fill(GREEN),
    );
    if stages.is_empty() {
        return;
    }
    ui.columns(stages.len(), |c| {
        for (s, ui) in stages.iter().zip(c.iter_mut()) {
            let (mark, colour) = match text(s, "state") {
                "done" => (Some(Icon::Check), GREEN),
                "running" => (None, Tone::Accent.colour()),
                _ => (Some(Icon::Pending), TEXT3),
            };
            ui.horizontal(|ui| {
                match mark {
                    Some(icon) => {
                        ui.add(icon.image(16.0, colour));
                    }
                    None => {
                        crate::spin::spinner(ui, 13.0, colour);
                    }
                }
                ui.label(
                    RichText::new(text(s, "name"))
                        .font(semibold(BODY))
                        .color(if colour == TEXT3 { TEXT2 } else { TEXT }),
                );
            });
            let value = format!("{} {}", text(s, "value"), text(s, "unit"));
            if !value.trim().is_empty() {
                ui.label(RichText::new(value.trim()).color(TEXT2));
            }
            cut(ui, text(s, "detail"), regular(SMALL), TEXT3);
        }
    });
}

/// How far the build is: each stage weighs its share, done whole, the running one up to now
fn progress(stages: &[Value]) -> f32 {
    let weight = |s: &Value| num(s, "weight").max(1.0);
    let total: f64 = stages.iter().map(weight).sum();
    let done: f64 = stages
        .iter()
        .map(|s| match text(s, "state") {
            "done" => weight(s),
            "running" => weight(s) * s["fraction"].as_f64().unwrap_or(0.5),
            _ => 0.0,
        })
        .sum();
    (done / total.max(1.0)) as f32
}
