// The cards between Usage and the lanes: Waiting on the side (a name, its count, what it waits on), Sessions (the
// runners' and yours side by side; its Log opens the log under it), Released (a table of the releases), as the
// terminal board's Waiting.tsx, Sessions.tsx, Log.tsx and Released.tsx.
use crate::cards::{chevron, section, Head};
use crate::cells::ROW_HIGH;
use crate::controls::{action, menu_action, Kind};
use crate::run::cmd;
use crate::sessionrow::{session_row, End, SessionRow};
use crate::icons::Icon;
use crate::parts::{cut, fact, fill, grid};
use crate::read::{count, list, num, text, waiting as waiting_of, watchdog as watchdog_of};
use crate::reader::doctors::MOST;
use crate::links::{commit, named, release};
use crate::tables::{col, nothing, table, Cell, Col, PauseMark, Row, Table};
use crate::theme::{regular, semibold, Tone, BODY, RED, SMALL, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{
    self, collapsing_header::CollapsingState, vec2, Align, Label, Layout, RichText, Sense, Ui, UiBuilder,
};

pub fn waiting(ui: &mut Ui, b: &mut Board) {
    let (w, mine) = (watchdog_of(&b.read), waiting_of(&b.read));
    // a row that could not be read shows "?" and its reason, in red
    let row = |name, shown: Result<(String, String), String>| match shown {
        Ok((n, words)) => (name, n, words, false),
        Err(why) => (name, "?".to_string(), why, true),
    };
    let rows = [
        row("Inbox", mine.inbox.map(|n| (n.to_string(), (if n == 0 { "Empty" } else { "To apply" }).to_string()))),
        ("Doctors", format!("{} of {MOST}", w.doctors), w.last.clone(), false),
        row(
            "Groom",
            mine.groom.map(|asks| {
                let titles: Vec<&str> = asks.iter().map(|a| a.title.as_str()).collect();
                (asks.len().to_string(), format!("Asks: {}", titles.join("; ")))
            }),
        ),
        row(
            "Docs",
            mine.docs.map(|docs| match docs {
                Some(d) => (d.queued.to_string(), format!("Queued, last {}", d.when)),
                None => ("0".to_string(), "No sweep yet".to_string()),
            }),
        ),
    ];
    section(
        ui,
        b,
        false,
        Head::new("WAITING", "Waiting on the side"),
        |_, _| {},
        |ui, _| {
            grid(ui, "waiting", 3, |ui| {
                for (name, n, words, red) in rows {
                    ui.label(RichText::new(name).color(TEXT2));
                    ui.label(RichText::new(n).font(semibold(BODY)).color(TEXT));
                    ui.horizontal(|ui| {
                        fill(ui);
                        cut(ui, &words, regular(BODY), if red { RED } else { TEXT3 });
                    });
                    ui.end_row();
                }
            });
        },
    );
}

/// The air above each subheading of the Sessions card, over the 3 pt between its rows (the maintainer, 2026-10-31: "a
/// little bit of space above runners and your pr-watch sessions"): a subheading then stands with the rows under it, not as
/// the last line of the group above
const SUBHEAD_GAP: f32 = 6.0;

fn subhead(ui: &mut Ui, words: &str) {
    ui.add_space(SUBHEAD_GAP);
    ui.label(RichText::new(words).font(semibold(BODY)).color(TEXT2));
}

pub fn sessions(ui: &mut Ui, b: &mut Board) {
    let s = b.read["sessions"].clone();
    let (runner, other, away) = (
        list(&s["runner"]).to_vec(),
        list(&s["other"]).to_vec(),
        list(&s["away"]).to_vec(),
    );
    let head = Head::new("SESSIONS", "Sessions").facts(vec![
        fact(runner.len(), "runner", Tone::Plain),
        fact(other.len(), "yours", Tone::Plain),
    ]);
    section(
        ui,
        b,
        false,
        head,
        |ui, b| {
            let words = if b.log { "Close log" } else { "Log" };
            if action(ui, b, Icon::Log, words, "", Kind::Plain, vec![]) {
                b.log = !b.log;
            }
            // the idle sessions of your own the read picked (cleanup.ts), ended each by its pid and session id
            let idle = list(&b.read["sessions"]["cleanup"]).to_vec();
            let mut ends = vec!["endsession"];
            for x in &idle {
                ends.extend([text(x, "pid"), text(x, "sid")]);
            }
            if idle.is_empty() {
                if action(ui, b, Icon::CleanUp, "Clean up", "", Kind::Plain, vec![]) {
                    b.failed.push("Clean up: no idle session to clean up.".into());
                }
            } else {
                // it names them first: the card is folded at first, and you have not seen the list (the old board asked)
                let names: Vec<&str> = idle.iter().map(|x| text(x, "name")).collect();
                let way = format!("End {}: {}", idle.len(), names.join(", "));
                menu_action(ui, b, Icon::CleanUp, "Clean up", Kind::Plain, vec![(way.as_str(), cmd(&ends))]);
            }
        },
        |ui, b| {
            subhead(ui, "Runners");
            for x in &runner {
                let name = format!("{} {}", text(x, "lane"), text(x, "label"));
                let end = cmd(&["endsession", text(x, "pid"), "runner"]);
                let way = format!("End the {} session", text(x, "label"));
                session_row(
                    ui,
                    b,
                    SessionRow {
                        dot: Some((crate::theme::GREEN, true)),
                        name: &name,
                        owner: text(x, "label"),
                        state: format!("busy {} min", count(x, "minutes")),
                        more: format!("pid {}, {:.2} M units so far", text(x, "pid"), num(x, "cost")),
                        path: "",
                        open: cmd(&["session-window", text(x, "pid"), text(x, "label")]),
                        end: End::Menu(way.as_str(), end),
                    },
                );
            }
            subhead(ui, "Your pr-watch sessions");
            for x in &other {
                let state = format!("{}, {}", text(x, "state"), age(count(x, "minutes")));
                session_row(
                    ui,
                    b,
                    SessionRow {
                        dot: Some((crate::theme::ACCENT, text(x, "state") == "busy")),
                        name: text(x, "name"),
                        owner: text(x, "name"),
                        state,
                        more: String::new(),
                        path: "",
                        open: cmd(&["session-window", text(x, "pid"), text(x, "name")]),
                        end: End::No,
                    },
                );
            }
            away_sessions(ui, b, &away);
        },
    );
    if b.log {
        section(
            ui,
            b,
            false,
            Head::new("LOG", "Log"),
            |_, _| {},
            |ui, b| {
                for x in list(&b.read["log"]) {
                    cut(ui, x.as_str().unwrap_or(""), regular(SMALL), TEXT3);
                }
            },
        );
    }
}

/// The other Claude sessions on this Mac, folded under their count: each has Session, and End asks first;
/// six rows show, the rest scroll. The fold is the card headers' own (their chevron, `cards::chevron`), its words in the
/// subheadings' grey (the maintainer, 2026-10-31: "inconsistent spoiler, plz use a chevron and not white text")
fn away_sessions(ui: &mut Ui, b: &mut Board, away: &[serde_json::Value]) {
    let n = away.len();
    let words = format!("{n} other Claude session{} on this Mac", if n == 1 { "" } else { "s" });
    let mut fold = CollapsingState::load_with_default_open(ui.ctx(), ui.make_persistent_id("away"), false);
    ui.add_space(SUBHEAD_GAP);
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HIGH), Sense::click());
    let mut line = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
    line.spacing_mut().item_spacing.x = 4.0;
    let flip = chevron(&mut line, fold.openness(ui.ctx()), 12.0, &words);
    line.add(Label::new(RichText::new(&words).font(regular(BODY)).color(TEXT2)).truncate());
    if flip || row.clicked() {
        fold.toggle(ui);
    }
    fold.show_body_indented(&row, ui, |ui| {
        egui::ScrollArea::vertical()
            .max_height(6.0 * 22.0)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0; // rows of 22 px, no gap
                ui.spacing_mut().button_padding.y = 2.0;
                for x in away {
                    let end = cmd(&["endsession", text(x, "pid"), text(x, "sid")]);
                    let way = format!("End {}", text(x, "name"));
                    session_row(
                        ui,
                        b,
                        SessionRow {
                            dot: None,
                            name: text(x, "name"),
                            owner: text(x, "name"),
                            state: format!("{}, {}", text(x, "state"), age(count(x, "minutes"))),
                            more: String::new(),
                            path: text(x, "folder"),
                            open: cmd(&["session-window", text(x, "pid"), text(x, "name")]),
                            end: End::Menu(way.as_str(), end),
                        },
                    );
                }
            });
    });
}

fn age(min: i64) -> String {
    match min {
        m if m < 60 => format!("{m} min"),
        m if m < 24 * 60 => format!("{} h", m / 60),
        m => format!("{} d", m / (24 * 60)),
    }
}

const RELEASED: [Col; 3] = [
    col("Version", Cell::Pill),
    col("When", Cell::Time),
    col("What", Cell::Title),
];

pub fn released(ui: &mut Ui, b: &mut Board) {
    let all = list(&b.read["releases"]).to_vec();
    let web = text(&b.read, "web").to_string();
    let web = web.as_str();
    let rows: Vec<Row> = all
        .iter()
        .map(|x| {
            let titles: Vec<String> = list(&x["titles"])
                .iter()
                .filter_map(|t| t.as_str().map(String::from))
                .collect();
            let title = titles.first().cloned().unwrap_or_default();
            // open, the rest of what it released, and its page: the commit's for the board's and the tools' own
            // releases (`kind` set), else the release's
            let mut more: Vec<String> = titles.into_iter().skip(1).collect();
            let link = if text(x, "kind").is_empty() {
                named("Its release page", release(web, text(x, "tag")))
            } else {
                named("Its commit page", commit(web, text(x, "sha")))
            };
            if link.is_none() && !text(x, "sha").is_empty() {
                more.push(format!("Commit {}", text(x, "sha").chars().take(9).collect::<String>()));
            }
            Row {
                cells: vec![text(x, "tag").into(), text(x, "when").into(), title.clone()],
                title,
                building: false,
                vip: false,
                pause: PauseMark::None,
                goes_on: String::new(),
                under: String::new(),
                more,
                md: String::new(),
                link,
            }
        })
        .collect();
    let head = Head::new("RELEASED", "Released").facts(vec![fact(all.len(), "today", Tone::Good)]);
    section(
        ui,
        b,
        false,
        head,
        |_, _| {},
        |ui, b| {
            let t = Table {
                key: "RELEASED",
                columns: &RELEASED,
                actions: &[],
                act: &nothing,
                menu: &[],
                first: 3,
            };
            table(ui, b, t, rows);
        },
    );
}
