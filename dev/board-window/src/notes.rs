// Notifications (each with its Dismiss, all with Mark all seen, the name a lane's Done has for the same act) and Errors
// (folded at first to its header and its facts; open, a table: each error, what its triage decided and where that is),
// as the terminal board's Notifications.tsx and Errors.tsx.
use crate::cards::{section, Head};
use crate::controls::{action, dot, quiet, Kind};
use crate::icons::Icon;
use crate::run::cmd;
use crate::parts::fact;
use crate::read::{count, list, text};
use crate::links::{named, page};
use crate::tables::{col, table, Cell, Col, PauseMark, Row, Table};
use crate::theme::{Tone, TEXT};
use crate::Board;
use eframe::egui::{Align, Label, Layout, RichText, Ui};
use serde_json::Value;

/// A few of what the terminal board's toasts say (devboard/hooks/toasts.ts), from the read
fn notes(b: &Board) -> Vec<(String, Tone)> {
    let r = &b.read;
    let t = &r["tests_job"];
    let mut all: Vec<(String, Tone)> = b.failed.iter().map(|f| (f.clone(), Tone::Bad)).collect();
    if text(t, "result") == "failed" {
        all.push((
            format!(
                "The tests job failed on {}: {} tests",
                text(t, "tag"),
                list(&t["failed"]).len()
            ),
            Tone::Bad,
        ));
    }
    let back = count(&r["errors_counts"], "came_back");
    if back > 0 {
        all.push((format!("{back} error came back"), Tone::Warn));
    }
    for x in list(&r["releases"]).iter().take(2) {
        all.push((
            format!("Released {} at {}", text(x, "tag"), text(x, "when")),
            Tone::Good,
        ));
    }
    // a system the daily run found red, one per system and sha (the maintainer, 2026-10-29: "I wanna see as much
    // progress as possible on mac first": told, not queued as a fix)
    for s in list(&r["systems"]) {
        all.push((
            format!(
                "{} fails on {} in the daily run of the three systems",
                text(s, "system"),
                text(s, "sha")
            ),
            Tone::Warn,
        ));
    }
    all.retain(|(words, _)| !b.dismissed.contains(words));
    all
}

/// Drawn only while there is something new: with nothing to show the card is not there (the maintainer, 2026-10-29: "I
/// think notifications should hide if empty"), and it comes back with the next note
pub fn notifications(ui: &mut Ui, b: &mut Board) {
    let all = notes(b);
    if all.is_empty() {
        return;
    }
    let open = !b.folded.contains("NOTIFICATIONS");
    let seen: Vec<String> = all.iter().map(|(words, _)| words.clone()).collect();
    let head = Head::new("NOTIFICATIONS", "Notifications").facts(vec![fact(
        all.len(),
        "new",
        Tone::Accent,
    )]);
    section(
        ui,
        b,
        false,
        head,
        |ui, b| {
            // the window's memory only: no command (the item, 2026-10-29)
            if open
                && action(
                    ui,
                    b,
                    Icon::AllSeen,
                    "Mark all seen",
                    "notifications",
                    Kind::Plain,
                    vec![],
                )
            {
                b.dismissed.extend(seen);
            }
        },
        |ui, b| {
            for (words, tone) in all {
                ui.horizontal(|ui| {
                    dot(ui, tone.colour(), true);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if quiet(ui, b, Icon::Close, "Dismiss", &words, true, vec![]) {
                            b.dismissed.insert(words.clone());
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(Label::new(RichText::new(&words).color(TEXT)).truncate());
                        });
                    });
                });
            }
        },
    );
}

pub fn errors(ui: &mut Ui, b: &mut Board) {
    let c = &b.read["errors_counts"];
    let (back, handled, going) = (
        count(c, "came_back"),
        count(c, "handled_today"),
        count(c, "in_progress"),
    );
    let head = Head::new("ERRORS", "Errors").facts(vec![
        fact(
            back,
            "came back this week",
            if back > 0 { Tone::Bad } else { Tone::Plain },
        ),
        fact(handled, "handled today", Tone::Plain),
        fact(
            going,
            "in progress",
            if going > 0 { Tone::Warn } else { Tone::Plain },
        ),
    ]);
    let open = !b.folded.contains("ERRORS");
    let done: Vec<String> = list(&b.read["errors"])
        .iter()
        .filter(|x| x["done"].as_bool() == Some(true))
        .map(|x| text(x, "id").to_string())
        .collect();
    section(
        ui,
        b,
        false,
        head,
        |ui, b| {
            if open {
                let mut clear = vec!["errorwatch", "--clear-shown"];
                clear.extend(done.iter().map(String::as_str));
                let command = if done.is_empty() { vec![] } else { cmd(&clear) };
                action(ui, b, Icon::CleanUp, "Clear done", "", Kind::Plain, command);
            }
        },
        |ui, b| {
            let rows: Vec<Row> = list(&b.read["errors"])
                .iter()
                .map(|x| Row {
                    cells: vec![
                        text(x, "time").into(),
                        text(x, "severity").into(),
                        text(x, "message").into(),
                        state(x),
                    ],
                    title: text(x, "id").into(),
                    under: decided(x),
                    more: reported(x),
                    md: String::new(),
                    link: named("Its record", page(text(x, "link"))),
                    building: false,
                    vip: false,
                    pause: PauseMark::None,
                    goes_on: String::new(),
                })
                .collect();
            let t = Table {
                key: "ERRORS",
                columns: &ERRORS,
                actions: &[(Icon::CleanUp, "Clear")],
                act: &|_, row| {
                    if done.contains(&row.title) {
                        cmd(&["errorwatch", "--clear-shown", &row.title])
                    } else {
                        vec![]
                    }
                },
                menu: &[],
                first: 6,
            };
            table(ui, b, t, rows);
        },
    );
}

const ERRORS: [Col; 4] = [
    col("When", Cell::Time),
    col("Level", Cell::Pill),
    col("What happened", Cell::Title),
    col("State", Cell::Pill),
];

/// What the triage decided, in the terminal board's words (Errors.tsx decided())
fn decided(x: &Value) -> String {
    let o = &x["outcome"];
    let (title, what) = (text(o, "title").trim_end_matches('.'), text(o, "text"));
    match text(o, "kind") {
        "" => String::new(),
        "bug" => format!("Bug queued: {title}"),
        "already" => format!("Already queued: {what}"),
        "back" => format!(
            "Came back after {}: {title}",
            Some(text(o, "fixedIn"))
                .filter(|f| !f.is_empty())
                .unwrap_or("its fix")
        ),
        "network" => "Network drop, nothing queued".into(),
        "known" => "Known, nothing queued".into(),
        "gone" => "Closed in PR Watch before the triage".into(),
        other => other.into(),
    }
}

/// Who reported it ("Reported by fix-API-5159-web-167"), under an open error's triage line
fn reported(x: &Value) -> Vec<String> {
    let source = text(x, "source");
    let mut chars = source.chars();
    match chars.next() {
        Some(c) => vec![c.to_uppercase().chain(chars).collect()],
        None => vec![],
    }
}

/// Where it is now; one that came back after its fix says so first
fn state(x: &Value) -> String {
    if text(&x["outcome"], "kind") == "back" {
        "came back".into()
    } else {
        text(x, "status").into()
    }
}
