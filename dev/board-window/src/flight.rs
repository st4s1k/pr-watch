// A lane's In flight part: the item, its title, its facts, how far it is (a progress bar) and its stages side by side,
// each with its mark (done, running, to come); with nothing in flight, the last release or "Nothing builds or ships
// now." As the terminal board's Flight.tsx. The gate's hold is said once for all lanes (the callout over the board),
// and in each lane by its header's pill and its Queue's pause row, not again here.
use crate::cards::{part, Head};
use crate::controls::{action, Kind};
use crate::icons::Icon;
use crate::parts::{pill, quiet};
use crate::read::{list, num, runner_session, text, Lane};
use crate::run::cmd;
use crate::theme::{regular, semibold, Tone, BODY, GREEN, SMALL, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{self, Label, RichText, Ui};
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
            // Watch and Session open the runner's session in a window of its own; with none running they say so
            let session = runner_session(&b.read, l.key)
                .map(|(pid, label)| cmd(&["session-window", &pid, &label]));
            let open = |ui: &mut Ui, b: &mut Board, icon, words| {
                let go = session.clone().unwrap_or_default();
                if action(ui, b, icon, words, &owner, Kind::Plain, go) && session.is_none() {
                    b.failed.push(format!("{words} {owner}: no session runs now."));
                }
            };
            open(ui, b, Icon::Watch, "Watch");
            if !l.flight.is_null() {
                open(ui, b, Icon::Session, "Session");
            }
            let held = !text(&b.read["lane_pauses"], l.key).is_empty();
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
                ui.horizontal(|ui| {
                    ui.add(Icon::Failed.image(14.0, Tone::Warn.colour()));
                    ui.label(
                        RichText::new(format!(
                            "Last run {}: {} failing, {queued} queued",
                            text(t, "tag"),
                            failed.len()
                        ))
                        .color(Tone::Warn.colour()),
                    );
                });
                quiet(ui, format!("SonarQube: {}", text(t, "sonar")), TEXT3);
            }
            if !l.flight.is_null() {
                item(ui, l.flight, num(&r["usage"], "week_unit"));
            } else if text(l.ship, "release") == "done" {
                let v = text(l.ship, "version");
                let when = list(&r["releases"])
                    .iter()
                    .find(|x| text(x, "tag") == v)
                    .map(|x| text(x, "when"))
                    .unwrap_or("");
                ui.horizontal(|ui| {
                    ui.add(Icon::Release.image(14.0, TEXT3));
                    ui.label(RichText::new("Last release").color(TEXT3));
                    ui.label(RichText::new(v).font(semibold(BODY)).color(TEXT2));
                    if !when.is_empty() {
                        ui.label(RichText::new(format!("at {when}")).color(TEXT3));
                    }
                });
            } else {
                quiet(ui, "Nothing builds or ships now.", TEXT3);
            }
        },
    );
}

/// The item in flight: its title, its facts, the progress bar, then its stages side by side
fn item(ui: &mut Ui, f: &Value, unit: f64) {
    ui.add(
        Label::new(
            RichText::new(text(f, "item"))
                .font(semibold(BODY + 1.0))
                .color(TEXT),
        )
        .truncate(),
    );
    let cost = |k| match num(f, k) / unit.max(1e-6) {
        x if x < 0.1 => "under 0.1 %".to_string(),
        x => format!("about {x:.1} %"),
    };
    ui.horizontal(|ui| {
        pill(ui, text(f, "size"), Tone::Plain, false);
        ui.label(RichText::new(text(f, "kind")).color(TEXT2));
        ui.add_space(6.0);
        ui.add(Icon::Commit.image(14.0, TEXT3));
        ui.label(RichText::new(text(f, "commit")).monospace().color(TEXT3));
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!(
                "This build {}, usually {}",
                cost("units"),
                cost("usual")
            ))
            .font(regular(SMALL))
            .color(TEXT3),
        );
    });
    let stages = list(&f["stages"]);
    ui.add_space(4.0);
    ui.add(
        egui::ProgressBar::new(progress(stages))
            .desired_height(4.0)
            .fill(GREEN),
    );
    ui.add_space(2.0);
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
                        ui.add(icon.image(14.0, colour));
                    }
                    None => {
                        ui.add(egui::Spinner::new().size(13.0).color(colour));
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
            ui.add(
                Label::new(
                    RichText::new(text(s, "detail"))
                        .font(regular(SMALL))
                        .color(TEXT3),
                )
                .truncate(),
            );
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
