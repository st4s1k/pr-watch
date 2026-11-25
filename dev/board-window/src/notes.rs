// Notifications (each with its Dismiss, all with Mark all seen, the name a lane's Done has for the same act) and Errors
// (folded at first to its header and its facts; open, a table: each error, what its triage decided and where that is),
// as the terminal board's Notifications.tsx and Errors.tsx.
use crate::cards::{chevron, section, Head};
use crate::controls::{dot, Controls, Kind};
use crate::icons::Icon;
use crate::lane::Lanes;
use crate::links::Links;
use crate::nosession::NoSession;
use crate::parts::fact;
use crate::read::{errors as errors_of, lanes, released, systems, tests_job};
use crate::reader::errors::{ErrorRow, Errors, Kind as Decided, Outcome};
use crate::reader::flight::InFlight;
use crate::reader::releases::{Made, Release};
use crate::reader::testsjob::Outcome as JobOutcome;
use crate::run::cmd;
use crate::tables::{col, table, Cell, Col, Row, Table};
use crate::theme::{Tone, CONTROL_HIGH, TEXT, TEXT2};
use crate::whatsnew::head;
use crate::{Board, Error};
use eframe::egui::{vec2, Align, Label, Layout, RichText, Sense, TextStyle, Ui};

/// One note: the key it is marked seen by, its words and its tone. The key is the event, so a later event with the same words
/// shows again; a costly build's is its lane and its item (part): its number moves on while it builds, and one mark holds for
/// the whole build
struct Note {
    key: String,
    words: String,
    tone: Tone,
    lines: Vec<String>, // under the words, one each (the devboard's update: its titles)
}

impl Note {
    /// A note keyed by its event; with no event to key by, by its words
    fn keyed(key: Option<String>, words: String, tone: Tone) -> Self {
        Note {
            key: key.unwrap_or_else(|| words.clone()),
            words,
            tone,
            lines: vec![],
        }
    }
}

/// The titles a note shows before its "Show all"
const SHOWN: usize = 8;

/// M units as the old toast wrote them, one decimal ("9.0"); a small build, two ("0.32"), or 0.32 and 0.07 would read as 0.3
/// and 0.1, which is not twice
fn millions(x: f64) -> String {
    if x < 1.0 {
        format!("{x:.2}")
    } else {
        format!("{x:.1}")
    }
}

/// An item's title as one build: "One look across the app, part 2" for "One look across the app, part 2 of 5: ...", the same
/// while the part builds and ships though its words change; any other title as it is (the old board's partKey)
fn part_key(item: &str) -> &str {
    let Some(at) = item.find(", part ") else {
        return item;
    };
    let from = at + ", part ".len();
    match item[from..].bytes().take_while(u8::is_ascii_digit).count() {
        0 => item,
        n => &item[..from + n],
    }
}

/// A few of what the terminal board's toasts say (it was devboard/hooks/toasts.ts), from the read
fn notes(b: &Board) -> Vec<Note> {
    let r = &b.read;
    // the devboard's own update first: what changed since the last window (whatsnew.rs)
    let mut all: Vec<Note> = b
        .news
        .iter()
        .map(|n| Note {
            key: n.key.clone(),
            words: head(n.titles.len()),
            tone: Tone::Good,
            lines: n.titles.clone(),
        })
        .collect();
    all.extend(b.failed.iter().map(|f| {
        Note::keyed(
            Some(format!("failed:{}:{}", f.at, f.words)),
            f.words.clone(),
            Tone::Bad,
        )
    }));
    if let Some(job) = tests_job(r)
        .ok()
        .filter(|j| j.result == Some(JobOutcome::Failed))
    {
        let key = job.ended.map(|t| format!("tests:{}:{t}", job.tag));
        let n = job.failed.len();
        if job.pages {
            all.push(Note::keyed(
                key,
                format!(
                    "The tests job on {}: {n} page test{} failed, parked; the release went",
                    job.tag,
                    if n == 1 { "" } else { "s" }
                ),
                Tone::Warn,
            ));
        } else {
            all.push(Note::keyed(
                key,
                format!("The tests job failed on {}: {n} tests", job.tag),
                Tone::Bad,
            ));
        }
    }
    // a build at twice its usual cost, once per build (the maintainer, 2026-10-31, "yes" to a note for it after one cost
    // 29.9 M against a usual 5.4 M and nobody saw it until it was done): the lane, the item whole, what it has cost so far and
    // what a build like it usually costs, both in M units as the lane's flight carries them (units: its session's own cost,
    // usual: the median of the last ten builds of its size and kind). The old board's toast, lost with it
    for l in lanes(r) {
        let Ok(InFlight::Item(f)) = &l.flight else {
            continue;
        };
        let (Some(units), Some(usual)) = (f.units, f.usual) else {
            continue;
        };
        if usual > 0.0 && units >= 2.0 * usual {
            let words = format!(
                "{}: {} has cost {} M, twice a usual build ({} M)",
                l.name,
                f.item,
                millions(units),
                millions(usual)
            );
            all.push(Note {
                key: format!("costly:{}:{}", l.key, part_key(&f.item)),
                words,
                tone: Tone::Warn,
                lines: vec![],
            });
        }
    }
    let errors = errors_of(r);
    let back = errors.as_ref().map_or(0, |e| e.counts.came_back);
    if back > 0 {
        // keyed by the newest error that came back: a later one is a new event
        let newest = errors
            .iter()
            .flat_map(|e| &e.rows)
            .filter_map(|row| {
                row.outcome
                    .as_ref()
                    .filter(|o| o.kind == Ok(Decided::Back))
                    .map(|o| (&row.id, &o.at))
            })
            .max_by(|a, b| a.1.cmp(b.1));
        let key = newest.map(|(id, at)| format!("back:{id}:{at}"));
        all.push(Note::keyed(
            key,
            format!("{back} error came back"),
            Tone::Warn,
        ));
    }
    all.extend(release_notes(
        &released(r).rows,
        jiff::Timestamp::now().as_second(),
    ));
    // a system the check found red, one per system and sha (the maintainer, 2026-10-29: "I wanna see as much
    // progress as possible on mac first": told, not queued as a fix)
    for s in systems(r) {
        let key = s.at.map(|at| format!("red:{}:{}:{at}", s.system, s.sha));
        all.push(Note::keyed(
            key,
            format!(
                "{} fails on {} in the check of the three systems",
                s.system, s.sha
            ),
            Tone::Warn,
        ));
    }
    all.retain(|n| !b.seen.has(&n.key));
    all
}

/// A note for each app and Ticket board release under 15 min old, with its titles (the Devboard's own update has its note above)
fn release_notes(rows: &[Release], now: i64) -> Vec<Note> {
    rows.iter()
        .filter(|x| matches!(x.made, Made::PrWatch | Made::Ticketboard) && now - x.at < 15 * 60)
        .map(|x| Note {
            key: format!("release:{}:{}", x.tag, x.at),
            words: format!("Released {} at {}", x.tag, x.when),
            tone: Tone::Good,
            lines: x.titles.clone(),
        })
        .collect()
}

/// Drawn only while there is something new: with nothing to show the card is not there (the maintainer, 2026-10-29: "I
/// think notifications should hide if empty"), and it comes back with the next note
pub fn notifications(ui: &mut Ui, b: &mut Board) {
    let all = notes(b);
    if all.is_empty() {
        return;
    }
    let open = !b.folded.contains("NOTIFICATIONS");
    let seen: Vec<String> = all.iter().map(|n| n.key.clone()).collect();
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
            // kept in state/.board-seen.json, no command (the item, 2026-10-29)
            if open
                && Controls::action(
                    ui,
                    b,
                    Icon::AllSeen,
                    "Mark all seen",
                    "notifications",
                    Kind::Plain,
                    vec![],
                )
            {
                b.seen.mark(seen);
            }
        },
        |ui, b| {
            // a note wraps, its mark and its Dismiss on its first line: a costly build's item can be a hundred characters and a
            // cut line would lose the cost at its end (the old board wrapped them, the maintainer, 2026-10-13: "can't see
            // what's written when lines are long")
            let lift = (CONTROL_HIGH - ui.text_style_height(&TextStyle::Body)) / 2.0;
            for Note {
                key,
                words,
                tone,
                lines,
            } in all
            {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(8.0, CONTROL_HIGH),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            dot(ui, tone.colour(), true);
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if Controls::quiet(ui, b, Icon::Close, "Dismiss", &words, true, vec![]) {
                            b.seen.mark([key.clone()]);
                        }
                        ui.vertical(|ui| {
                            ui.add_space(lift);
                            ui.add(Label::new(RichText::new(&words).color(TEXT)).wrap());
                            titles(ui, &key, &lines);
                        });
                    });
                });
            }
        },
    );
}

/// The titles under a note, one line each: the first eight, the rest behind a "Show all" fold (a list folds, never "and N
/// more")
fn titles(ui: &mut Ui, key: &str, lines: &[String]) {
    let line = |ui: &mut Ui, t: &String| {
        ui.add(Label::new(RichText::new(t).color(TEXT2)).wrap());
    };
    lines.iter().take(SHOWN).for_each(|t| line(ui, t));
    if lines.len() > SHOWN {
        // the board's own chevron, as every other fold draws it; open or folded is kept for this window only
        let id = ui.make_persistent_id(("titles", key));
        let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        ui.horizontal(|ui| {
            let flip = chevron(ui, if open { 1.0 } else { 0.0 }, 12.0, "Show all");
            let words =
                ui.add(Label::new(RichText::new("Show all").color(TEXT2)).sense(Sense::click()));
            if flip || words.clicked() {
                open = !open;
            }
        });
        ui.data_mut(|d| d.insert_temp(id, open));
        if open {
            lines[SHOWN..].iter().for_each(|t| line(ui, t));
        }
    }
}

/// The head's facts: the counts; no errors yet said as such; what could not be read in red, never a calm 0
fn facts(found: &Result<Errors, Error>) -> Vec<crate::parts::Fact> {
    let Ok(e) = found else {
        return vec![fact("not read", "", Tone::Bad)];
    };
    if e.none_yet && e.bad.is_empty() {
        return vec![fact("", "No errors yet", Tone::Plain)];
    }
    let c = &e.counts;
    let mut all = vec![
        fact(
            c.came_back,
            "came back this week",
            if c.came_back > 0 {
                Tone::Bad
            } else {
                Tone::Plain
            },
        ),
        fact(c.handled_today, "handled today", Tone::Plain),
        fact(
            c.in_progress,
            "in progress",
            if c.in_progress > 0 {
                Tone::Warn
            } else {
                Tone::Plain
            },
        ),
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
                let why = done.is_empty().then_some("No finished error to clear.");
                NoSession::action_why(
                    ui,
                    b,
                    Icon::CleanUp,
                    "Clear done",
                    "",
                    Kind::Plain,
                    why,
                    command,
                );
            }
        },
        |ui, b| {
            let e = match &found {
                Ok(e) => e,
                Err(why) => return Lanes::unread_lines(ui, &[why.to_string()]),
            };
            let rows: Vec<Row> = e
                .rows
                .iter()
                .map(|x| Row {
                    cells: vec![
                        x.when.clone(),
                        x.severity.clone(),
                        x.message.clone(),
                        state(x),
                    ],
                    title: x.id.clone(),
                    under: x.outcome.as_ref().map(decided).unwrap_or_default(),
                    more: reported(&x.source),
                    md: String::new(),
                    link: Links::named("Its record", Links::page(&x.link)),
                    ..Row::default()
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
            Lanes::unread_lines(ui, &e.bad);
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
        Ok(Decided::Back) => format!(
            "Came back after {}: {title}",
            if o.fixed_in.is_empty() {
                "its fix"
            } else {
                &o.fixed_in
            }
        ),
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
    if x.outcome
        .as_ref()
        .is_some_and(|o| o.kind == Ok(Decided::Back))
    {
        "came back".into()
    } else {
        x.status.words()
    }
}

#[cfg(test)]
#[path = "tests/notes.rs"]
mod tests;
