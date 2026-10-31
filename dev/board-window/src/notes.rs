// Notifications (each with its Dismiss, all with Mark all seen, the name a lane's Done has for the same act) and Errors
// (folded at first to its header and its facts; open, a table: each error, what its triage decided and where that is),
// as the terminal board's Notifications.tsx and Errors.tsx.
use crate::cards::{section, Head};
use crate::controls::{action, dot, quiet, Kind};
use crate::icons::Icon;
use crate::lane::unread_lines;
use crate::run::cmd;
use crate::parts::{cut, fact};
use crate::read::{errors as errors_of, released, systems, tests_job};
use crate::reader::errors::{ErrorRow, Errors, Kind as Decided, Outcome};
use crate::reader::testsjob::Outcome as JobOutcome;
use crate::links::{named, page};
use crate::tables::{col, table, Cell, Col, PauseMark, Row, Table};
use crate::theme::{regular, Tone, BODY, TEXT};
use crate::Board;
use eframe::egui::{Align, Layout, Ui};

/// A few of what the terminal board's toasts say (devboard/hooks/toasts.ts), from the read
fn notes(b: &Board) -> Vec<(String, Tone)> {
    let r = &b.read;
    let mut all: Vec<(String, Tone)> = b.failed.iter().map(|f| (f.clone(), Tone::Bad)).collect();
    if let Some(job) = tests_job(r).ok().filter(|j| j.result == Some(JobOutcome::Failed)) {
        all.push((format!("The tests job failed on {}: {} tests", job.tag, job.failed.len()), Tone::Bad));
    }
    let back = errors_of(r).map_or(0, |e| e.counts.came_back);
    if back > 0 {
        all.push((format!("{back} error came back"), Tone::Warn));
    }
    for x in released(r).rows.iter().take(2) {
        all.push((format!("Released {} at {}", x.tag, x.when), Tone::Good));
    }
    // a system the daily run found red, one per system and sha (the maintainer, 2026-10-29: "I wanna see as much
    // progress as possible on mac first": told, not queued as a fix)
    for s in systems(r) {
        all.push((format!("{} fails on {} in the daily run of the three systems", s.system, s.sha), Tone::Warn));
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
                            cut(ui, &words, regular(BODY), TEXT);
                        });
                    });
                });
            }
        },
    );
}

/// The head's facts: the counts; no errors yet said as such; what could not be read in red, never a calm 0
fn facts(found: &Result<Errors, String>) -> Vec<crate::parts::Fact> {
    let Ok(e) = found else { return vec![fact("not read", "", Tone::Bad)] };
    if e.none_yet && e.bad.is_empty() {
        return vec![fact("", "No errors yet", Tone::Plain)];
    }
    let c = &e.counts;
    let mut all = vec![
        fact(c.came_back, "came back this week", if c.came_back > 0 { Tone::Bad } else { Tone::Plain }),
        fact(c.handled_today, "handled today", Tone::Plain),
        fact(c.in_progress, "in progress", if c.in_progress > 0 { Tone::Warn } else { Tone::Plain }),
    ];
    if !e.bad.is_empty() {
        all.push(fact(e.bad.len(), "not read", Tone::Bad));
    }
    all
}

pub fn errors(ui: &mut Ui, b: &mut Board) {
    let found = errors_of(&b.read);
    let head = Head::new("ERRORS", "Errors").facts(facts(&found));
    let open = !b.folded.contains("ERRORS");
    let done = found.as_ref().map(Errors::finished).unwrap_or_default();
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
            let e = match &found {
                Ok(e) => e,
                Err(why) => return unread_lines(ui, &[why.clone()]),
            };
            let rows: Vec<Row> = e
                .rows
                .iter()
                .map(|x| Row {
                    cells: vec![x.when.clone(), x.severity.clone(), x.message.clone(), state(x)],
                    title: x.id.clone(),
                    under: x.outcome.as_ref().map(decided).unwrap_or_default(),
                    more: reported(&x.source),
                    md: String::new(),
                    link: named("Its record", page(&x.link)),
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
            if !rows.is_empty() {
                table(ui, b, t, rows);
            }
            unread_lines(ui, &e.bad);
        },
    );
}

const ERRORS: [Col; 4] = [
    col("When", Cell::Time),
    col("Level", Cell::Pill),
    col("What happened", Cell::Title),
    col("State", Cell::Pill),
];

/// What the triage decided, in the terminal board's words (Errors.tsx decided()); a kind it does not give says so
fn decided(o: &Outcome) -> String {
    let title = o.title.trim_end_matches('.');
    match &o.kind {
        Err(word) => format!("kind \"{word}\" is not one the triage gives"),
        Ok(Decided::Bug) => format!("Bug queued: {title}"),
        Ok(Decided::Already) => format!("Already queued: {}", o.text),
        Ok(Decided::Back) => format!("Came back after {}: {title}", if o.fixed_in.is_empty() { "its fix" } else { &o.fixed_in }),
        Ok(Decided::Network) => "Network drop, nothing queued".into(),
        Ok(Decided::Known) => "Known, nothing queued".into(),
        Ok(Decided::Gone) => "Closed in PR Watch before the triage".into(),
        Ok(Decided::Other) => format!("Not queued: {}", o.text),
    }
}

/// Who reported it ("Reported by fix-API-5159-web-167"), under an open error's triage line
fn reported(source: &str) -> Vec<String> {
    let mut chars = source.chars();
    match chars.next() {
        Some(c) => vec![c.to_uppercase().chain(chars).collect()],
        None => vec![],
    }
}

/// Where it is now; one that came back after its fix says so first
fn state(x: &ErrorRow) -> String {
    if x.outcome.as_ref().is_some_and(|o| o.kind == Ok(Decided::Back)) {
        "came back".into()
    } else {
        x.status.words()
    }
}
