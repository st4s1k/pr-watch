// A lane's In flight part: the item, its title, its facts in a striped grid, how far it is (a progress bar) and its
// stages side by side, each with its mark (done, running, to come, failed, held), straight in the part, no box around it;
// with nothing in flight, the last release (a grid row) or "Nothing builds or ships now."; a lane that could not be read says
// why in red. Drawn from the typed flight (reader/flight.rs, tools.rs). As the terminal board's Flight.tsx.
// The gate's hold is said once for all lanes (the callout over the board), and in each lane by its header's pill and
// its Queue's pause row, not again here.
use crate::cards::{part, split, Head};
use crate::controls::{action, web_link, Kind};
use crate::links::commit;
use crate::icons::Icon;
use crate::parts::{cut, grid, pill, quiet, row};
use crate::read::{holds, runner_session, tests_job, Lane};
use crate::reader::flight::{By, Flight, InFlight};
use crate::reader::sessions::RunnerSession;
use crate::reader::shipping::StageState;
use crate::reader::stages::Stage;
use crate::reader::testsjob::{JobState, Outcome, TestsJob};
use crate::run::cmd;
use crate::theme::{regular, semibold, Tone, AMBER, BODY, GREEN, RED, SMALL, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{self, Color32, Label, RichText, Ui};
use jiff::{tz::TimeZone, Timestamp};

pub fn flight(ui: &mut Ui, b: &mut Board, l: &Lane, unit: Option<f64>) {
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
            if matches!(l.flight, Ok(InFlight::Item(_))) {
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
                let by = match &l.flight {
                    Ok(InFlight::Item(Flight { by: Some(By::Hand), .. })) => "by hand",
                    _ => "by the tools runner",
                };
                quiet(ui, format!("From dev/queue/tools, built {by}"), TEXT3);
            }
            if l.key == "testfix" {
                tests_rows(ui, &tests_job(r));
                split(ui);
            }
            match (&l.runner, &l.flight) {
                // not "nothing runs": what runs is not known
                (Err(why), _) | (_, Err(why)) => quiet(ui, why.as_str(), RED),
                (_, Ok(InFlight::Item(f))) => item(ui, l.key, f, unit, &b.web, runner_session(r, l.key)),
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

/// The tests job's rows over the Tests lane's In flight: its last run and the SonarQube note; why it cannot be read, in red
fn tests_rows(ui: &mut Ui, job: &Result<TestsJob, String>) {
    grid(ui, "testfix tests job", 2, |ui| match job {
        Err(why) => row(ui, "Last run", |ui| {
            ui.label(RichText::new(why).color(RED));
        }),
        Ok(job) => {
            row(ui, "Last run", |ui| last_run(ui, job));
            if !job.sonar.is_empty() {
                row(ui, "SonarQube", |ui| {
                    ui.label(RichText::new(&job.sonar).color(TEXT3));
                });
            }
        }
    });
}

/// The last run: its release, then how it ended: the tests that failed and how many of them it queued as bug items, or none
fn last_run(ui: &mut Ui, job: &TestsJob) {
    let (icon, tone, words) = match job.result {
        Some(Outcome::Failed) => (Icon::Failed, Tone::Warn, format!("{} failing, {} queued", job.failed.len(), job.queued())),
        Some(Outcome::Passed) => (Icon::Check, Tone::Good, "0 failing".to_string()),
        None => (Icon::Pending, Tone::Plain, match job.state {
            JobState::Running => "running",
            JobState::Off => "not running",
            JobState::Paused => "paused",
            _ => "no run yet",
        }
        .to_string()),
    };
    if !job.tag.is_empty() {
        ui.label(RichText::new(&job.tag).font(semibold(BODY)).color(TEXT));
    }
    ui.add(icon.image(16.0, tone.colour()));
    ui.label(RichText::new(words).color(tone.colour()));
}

/// What a build cost in % of the week's room, as the card says it; "not known yet" when it, or the week's unit, is not known
fn share(units: Option<f64>, unit: Option<f64>) -> String {
    units.zip(unit.filter(|u| *u > 0.0)).map_or("not known yet".to_string(), |(u, unit)| match u / unit {
        x if x < 0.1 => "under 0.1 %".to_string(),
        x => format!("about {x:.1} %"),
    })
}

/// The "This build" row: what it cost so far, and what a build like it usually costs
fn this_build(f: &Flight, unit: Option<f64>) -> String {
    match (f.units, f.usual) {
        (None, None) => share(None, unit),
        (units, usual) => format!("{}, usually {}", share(units, unit), share(usual, unit)),
    }
}

/// The item in flight, straight in its part: its title, its facts in a grid, the progress bar, then its stages side by side;
/// `session` is the runner's session that builds it, whose row says where it runs and on which model
fn item(ui: &mut Ui, key: &str, f: &Flight, unit: Option<f64>, web: &str, session: Option<RunnerSession>) {
    ui.add(Label::new(RichText::new(&f.item).font(semibold(BODY)).color(TEXT)).wrap());
    grid(ui, &format!("{key} item facts"), 2, |ui| {
        row(ui, "Size", |ui| {
            pill(ui, f.size.map_or("–", |s| s.word()), Tone::Plain, false);
            ui.label(RichText::new(f.kind.map_or("", |k| k.word())).color(TEXT2));
        });
        row(ui, "Commit", |ui| {
            ui.add(Icon::Commit.image(16.0, TEXT3));
            match commit(web, f.pushed.as_deref().unwrap_or("")) {
                Some(url) => web_link(ui, &f.commit, &url),
                None => {
                    ui.label(RichText::new(&f.commit).monospace().color(TEXT3));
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
            ui.label(RichText::new(this_build(f, unit)).color(TEXT3));
        });
    });
    ui.add(egui::ProgressBar::new(progress(&f.stages)).desired_height(4.0).fill(GREEN));
    if f.stages.is_empty() {
        return;
    }
    ui.columns(f.stages.len(), |c| {
        for (s, ui) in f.stages.iter().zip(c.iter_mut()) {
            let (mark, colour) = mark(s);
            ui.horizontal(|ui| {
                match mark {
                    Some(icon) => {
                        ui.add(icon.image(16.0, colour));
                    }
                    None => {
                        crate::spin::spinner(ui, 13.0, colour);
                    }
                }
                ui.label(RichText::new(s.name.word()).font(semibold(BODY)).color(if colour == TEXT3 { TEXT2 } else { TEXT }));
            });
            let value = format!("{} {}", s.value, s.unit);
            if !value.trim().is_empty() {
                ui.label(RichText::new(value.trim()).color(if s.stuck { AMBER } else { TEXT2 }));
            }
            let say = match s.state {
                StageState::Failed => RED,
                _ if s.stuck => AMBER,
                _ => TEXT3,
            };
            cut(ui, &s.detail, regular(SMALL), say);
        }
    });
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
