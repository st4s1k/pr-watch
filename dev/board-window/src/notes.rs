use crate::cards::{chevron, section, Head};
use crate::controls::{dot, web_link, Controls, Kind};
use crate::lane::Lanes;
use crate::links::Links;
use crate::nosession::{ActionFace, NoSession};
use crate::parts::fact;
use crate::queue::pictures;
use crate::reader::errors::{ErrorRow, Errors, Kind as Decided, Outcome};
use crate::reader::flight::InFlight;
use crate::reader::queue::QueueRow;
use crate::reader::releases::{Made, Release};
use crate::reader::testsjob::Outcome as JobOutcome;
use crate::run::cmd;
use crate::tables::{col, table, Cell, Col, Row, Table};
use crate::whatsnew::head;
use crate::{Board, Error};
use eframe::egui::{vec2, Align, Label, RichText, Sense, Ui};
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, Tone, CONTROL_HIGH};
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
struct NoteLink {
    label: String,
    url: String,
}

struct Note {
    key: String,
    words: String,
    tone: Tone,
    lines: Vec<String>,
    links: Vec<NoteLink>,
}

impl Note {
    fn keyed(key: Option<String>, words: String, tone: Tone) -> Self {
        Note {
            key: key.unwrap_or_else(|| words.clone()),
            words,
            tone,
            lines: vec![],
            links: vec![],
        }
    }
}

const SHOWN: usize = 8;

fn millions(x: f64) -> String {
    if x < 1.0 {
        format!("{x:.2}")
    } else {
        format!("{x:.1}")
    }
}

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

fn notes(b: &Board) -> Vec<Note> {
    let snap = &b.snap;
    let mut all: Vec<Note> = b
        .news
        .iter()
        .map(|n| Note {
            key: n.key.clone(),
            words: head(n.titles.len()),
            tone: Tone::Green,
            lines: n.titles.clone(),
            links: vec![],
        })
        .collect();
    all.extend(b.failed.iter().map(|f| {
        Note::keyed(
            Some(format!("failed:{}:{}", f.at, f.words)),
            f.words.clone(),
            Tone::Red,
        )
    }));
    if let Some(job) = snap
        .tests_job
        .as_ref()
        .as_ref()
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
                Tone::Amber,
            ));
        } else {
            all.push(Note::keyed(
                key,
                format!("The tests job failed on {}: {n} tests", job.tag),
                Tone::Red,
            ));
        }
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    for l in snap.lanes.iter() {
        all.extend(picture_notes(l.key, l.name, &l.queue.rows, &home));
        let Ok(InFlight::Item(f)) = &l.flight else {
            continue;
        };
        if f.source
            .is_some_and(|s| s != crate::reader::sources::Step::Subscription)
        {
            continue;
        }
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
                tone: Tone::Amber,
                lines: vec![],
                links: vec![],
            });
        }
    }
    let errors = &*snap.errors;
    let back = errors.as_ref().map_or(0, |e| e.counts.came_back);
    if back > 0 {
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
            Tone::Amber,
        ));
    }
    all.extend(release_notes(
        &snap.releases.rows,
        jiff::Timestamp::now().as_second(),
    ));
    for s in snap.systems.iter() {
        let key = s.at.map(|at| format!("red:{}:{}:{at}", s.system, s.sha));
        all.push(Note::keyed(
            key,
            format!(
                "{} fails on {} in the check of the three systems",
                s.system, s.sha
            ),
            Tone::Amber,
        ));
    }
    for alert in snap.github_alerts.iter() {
        let links = alert
            .url
            .iter()
            .map(|url| NoteLink {
                label: url.clone(),
                url: url.clone(),
            })
            .collect();
        all.push(Note {
            key: alert.key.clone(),
            words: alert.words.clone(),
            tone: if alert.urgent { Tone::Red } else { Tone::Amber },
            lines: vec![],
            links,
        });
    }
    all.retain(|n| !b.seen.has(&n.key));
    all
}

pub fn unread_count(b: &Board) -> usize {
    notes(b).len()
}

fn picture_notes(lane_key: &str, lane_name: &str, rows: &[QueueRow], home: &Path) -> Vec<Note> {
    rows.iter()
        .filter(|r| r.drawn)
        .map(|r| {
            let links = r
                .picture
                .iter()
                .filter_map(|p| {
                    let full = pictures::placed(p, home);
                    Links::file(&full.to_string_lossy()).map(|url| NoteLink {
                        label: p.clone(),
                        url,
                    })
                })
                .collect();
            Note {
                key: format!("picture:{lane_key}:{}", r.id),
                words: format!(
                    "{lane_name}: {} — picture drawn, waits for your Yes",
                    r.title
                ),
                tone: Tone::Amber,
                lines: vec![],
                links,
            }
        })
        .collect()
}

fn release_notes(rows: &[Release], now: i64) -> Vec<Note> {
    rows.iter()
        .filter(|x| matches!(x.made, Made::PrWatch | Made::Ticketboard) && now - x.at < 15 * 60)
        .map(|x| Note {
            key: format!("release:{}:{}", x.tag, x.at),
            words: format!("Released {} at {}", x.tag, x.when),
            tone: Tone::Green,
            lines: x.titles.clone(),
            links: vec![],
        })
        .collect()
}

fn notifications_rows(ui: &mut Ui, b: &mut Board, all: Vec<Note>) {
    let t = theme::tokens(ui.ctx());
    for Note {
        key,
        words,
        tone,
        lines,
        links,
    } in all
    {
        SplitRow::single(Controls::quiet_w())
            .align(Align::Min)
            .min_height(CONTROL_HIGH)
            .show(
                ui,
                |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(theme::SECTION_GAP, CONTROL_HIGH),
                        eframe::egui::Layout::left_to_right(Align::Center),
                        |ui| {
                            dot(ui, tone.colour(t), true);
                        },
                    );
                    ui.vertical(|ui| {
                        ui.add(Label::new(RichText::new(&words).color(t.text)).wrap());
                        titles(ui, &key, &lines);
                        for link in &links {
                            web_link(ui, &link.label, &link.url);
                        }
                    });
                },
                |ui| {
                    if Controls::quiet(ui, b, Icon::Cross, "Dismiss", &words, true, vec![]) {
                        b.mark_seen([key.clone()]);
                    }
                },
            );
    }
}

pub fn notifications(ui: &mut Ui, b: &mut Board) {
    let all = notes(b);
    if all.is_empty() {
        return;
    }
    let open = !b.folded.contains("NOTIFICATIONS");
    let seen: Vec<String> = all.iter().map(|n| n.key.clone()).collect();
    let mut head =
        Head::new("NOTIFICATIONS", "Notifications").facts(vec![fact(all.len(), "new", Tone::Blue)]);
    if open {
        head = head.actions_width(Controls::action_w(ui, "Mark all seen"));
    }
    section(
        ui,
        b,
        false,
        &head,
        |ui, b| {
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
                b.mark_seen(seen);
            }
        },
        |ui, b| notifications_rows(ui, b, all),
    );
}

fn titles(ui: &mut Ui, key: &str, lines: &[String]) {
    let tok = theme::tokens(ui.ctx());
    let line = |ui: &mut Ui, t: &String| {
        ui.add(Label::new(RichText::new(t).color(tok.muted)).wrap());
    };
    lines.iter().take(SHOWN).for_each(|t| line(ui, t));
    if lines.len() > SHOWN {
        let id = ui.make_persistent_id(("titles", key));
        let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        ui.horizontal(|ui| {
            let flip = chevron(ui, if open { 1.0 } else { 0.0 }, 12.0, "Show all");
            let words = ui
                .add(Label::new(RichText::new("Show all").color(tok.muted)).sense(Sense::click()));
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

fn facts(found: &Result<Errors, Error>) -> Vec<crate::parts::Fact> {
    let Ok(e) = found else {
        return vec![fact("not read", "", Tone::Red)];
    };
    if e.none_yet && e.bad.is_empty() {
        let mut all = vec![fact("", "No errors yet", Tone::Plain)];
        if e.no_new {
            all.push(fact("", "no new errors", Tone::Plain));
        }
        return all;
    }
    let c = &e.counts;
    let mut all = vec![
        fact(
            c.came_back,
            "came back this week",
            if c.came_back > 0 {
                Tone::Red
            } else {
                Tone::Plain
            },
        ),
        fact(c.handled_today, "handled today", Tone::Plain),
        fact(
            c.in_progress,
            "in progress",
            if c.in_progress > 0 {
                Tone::Amber
            } else {
                Tone::Plain
            },
        ),
    ];
    if c.flow > 0 {
        let words = if c.flow == 1 {
            "flow signal"
        } else {
            "flow signals"
        };
        all.insert(0, fact(c.flow, words, Tone::Blue));
    }
    if !e.bad.is_empty() {
        all.push(fact(e.bad.len(), "not read", Tone::Red));
    }
    if e.no_new {
        all.push(fact("", "no new errors", Tone::Plain));
    }
    all
}

fn check_now_why(b: &Board, found: &Result<Errors, Error>) -> Option<&'static str> {
    if found.as_ref().is_ok_and(|e| e.checking) {
        return Some("Checking PR Watch's errors now.");
    }
    let h = &b.snap.holds;
    if h.stop.is_some() || h.off.iter().any(|x| x == "errors") {
        return Some("The errors loop is stopped.");
    }
    if h.pause.is_some() || h.job_paused("triage").is_some() {
        return Some("The errors loop is paused.");
    }
    if b.snap
        .health
        .as_ref()
        .as_ref()
        .is_ok_and(|p| p.as_ref().is_some_and(|list| !list.is_empty()))
    {
        return Some("The errors loop is held while health is red.");
    }
    None
}

fn errors_check_action(ui: &mut Ui, b: &mut Board, found: &Result<Errors, Error>) {
    let why = check_now_why(b, found);
    let command = if why.is_some() {
        vec![]
    } else {
        cmd(&["errorwatch", "--check-now"])
    };
    NoSession::action_why(
        ui,
        b,
        &ActionFace {
            icon: Icon::Refresh,
            words: "Read again",
            kind: Kind::Plain,
        },
        "",
        why,
        command,
    );
}

fn errors_clear_action(ui: &mut Ui, b: &mut Board, done: &[String]) {
    let mut clear = vec!["errorwatch", "--clear-shown"];
    clear.extend(done.iter().map(String::as_str));
    let command = if done.is_empty() { vec![] } else { cmd(&clear) };
    let why = done.is_empty().then_some("No finished error to clear.");
    NoSession::action_why(
        ui,
        b,
        &ActionFace {
            icon: Icon::CleanUp,
            words: "Clear done",
            kind: Kind::Plain,
        },
        "",
        why,
        command,
    );
}

pub(crate) fn split_id(id: &str, message: &str) -> (String, String) {
    if !id.is_empty() {
        if let Some(rest) = message.strip_prefix(id) {
            if rest
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace() || c == '-' || c == ':')
            {
                let words =
                    rest.trim_start_matches(|c: char| c.is_whitespace() || c == '-' || c == ':');
                if !words.is_empty() {
                    return (words.to_string(), id.to_string());
                }
            }
        }
    }
    (message.to_string(), String::new())
}

fn errors_rows(ui: &mut Ui, b: &mut Board, found: &Result<Errors, Error>, done: &[String]) {
    let e = match found {
        Ok(e) => e,
        Err(why) => return Lanes::unread_lines(ui, &[crate::reader::errors::unread_line(why)]),
    };
    let rows: Vec<Row> = e
        .rows
        .iter()
        .map(|x| {
            let (words, tail_id) = split_id(&x.id, &x.message);
            Row {
                cells: vec![x.when.clone(), x.severity.clone(), words, state(x)],
                note: tail_id.clone(),
                cell_hovers: vec![
                    None,
                    None,
                    (!tail_id.is_empty()).then(|| x.message.clone()),
                    None,
                ],
                title: x.clear_key(),
                under: x.outcome.as_ref().map(decided).unwrap_or_default(),
                more: reported(&x.source),
                md: String::new(),
                link: Links::named("Its record", Links::page(&x.link)),
                ..Row::default()
            }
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
    };
    if !rows.is_empty() {
        table(ui, b, t, rows);
    }
    Lanes::unread_lines(ui, &e.bad);
}

pub fn alerts_body(ui: &mut Ui, b: &mut Board) {
    let found = std::sync::Arc::clone(&b.snap.errors);
    let done = found
        .as_ref()
        .as_ref()
        .map(Errors::finished)
        .unwrap_or_default();
    let errors_open = !b.folded.contains("ALERTS ERRORS");
    let mut errors_head = Head::new("ALERTS ERRORS", "Errors").facts(facts(&found));
    if errors_open {
        errors_head = errors_head.actions_width(SplitRow::sum_w(
            ui,
            &[
                Controls::action_w(ui, "Clear done"),
                Controls::action_w(ui, "Read again"),
            ],
        ));
    }
    section(
        ui,
        b,
        true,
        &errors_head,
        |ui, b| {
            if errors_open {
                errors_clear_action(ui, b, &done);
                errors_check_action(ui, b, &found);
            }
        },
        |ui, b| errors_rows(ui, b, &found, &done),
    );

    let all = notes(b);
    let empty = all.is_empty();
    let notes_open = !b.folded.contains("ALERTS NOTIFICATIONS");
    let seen: Vec<String> = all.iter().map(|n| n.key.clone()).collect();
    let mut notes_head = Head::new("ALERTS NOTIFICATIONS", "Notifications");
    if !empty {
        notes_head = notes_head.facts(vec![fact(all.len(), "new", Tone::Blue)]);
    }
    if notes_open && !empty {
        notes_head = notes_head.actions_width(Controls::action_w(ui, "Mark all seen"));
    }
    section(
        ui,
        b,
        false,
        &notes_head,
        |ui, b| {
            if notes_open
                && !empty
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
                b.mark_seen(seen);
            }
        },
        |ui, b| {
            if all.is_empty() {
                let t = theme::tokens(ui.ctx());
                ui.label(RichText::new("No new notifications.").color(t.faint));
            } else {
                notifications_rows(ui, b, all);
            }
        },
    );
}

pub fn errors(ui: &mut Ui, b: &mut Board) {
    let found = std::sync::Arc::clone(&b.snap.errors);
    let open = !b.folded.contains("ERRORS");
    let mut head = Head::new("ERRORS", "Errors").facts(facts(&found));
    if open {
        head = head.actions_width(SplitRow::sum_w(
            ui,
            &[
                Controls::action_w(ui, "Clear done"),
                Controls::action_w(ui, "Read again"),
            ],
        ));
    }
    let done = found
        .as_ref()
        .as_ref()
        .map(Errors::finished)
        .unwrap_or_default();
    section(
        ui,
        b,
        false,
        &head,
        |ui, b| {
            if open {
                errors_clear_action(ui, b, &done);
                errors_check_action(ui, b, &found);
            }
        },
        |ui, b| errors_rows(ui, b, &found, &done),
    );
}

const ERRORS: [Col; 4] = [
    col("When", Cell::Time),
    col("Level", Cell::Pill).spare(),
    col("What happened", Cell::Title),
    col("State", Cell::Pill),
];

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

fn reported(source: &str) -> Vec<String> {
    let mut chars = source.chars();
    match chars.next() {
        Some(c) => vec![c.to_uppercase().chain(chars).collect()],
        None => vec![],
    }
}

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
