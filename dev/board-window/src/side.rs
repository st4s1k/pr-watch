// The cards between Usage and the lanes: Waiting on the side, Sessions (its Log opens under it), Released, as the
// terminal board's Waiting.tsx, Sessions.tsx, Log.tsx and Released.tsx.
use crate::cards::{chevron, section, Head};
use crate::cells::ROW_HIGH;
use crate::controls::{action, menu_action, Kind};
use crate::nosession::action_why;
use crate::run::cmd;
use crate::sessionrow::{session_row, End, SessionRow};
use crate::sessionview::{self, Target};
use crate::groomlist::{self, by_item};
use crate::icons::Icon;
use crate::parts::{cut, fact, fill, grid};
use crate::lane::unread_lines;
use crate::read::{log as log_of, released as released_of, sessions as sessions_of, waiting as waiting_of, watchdog as watchdog_of};
use crate::reader::doctors::MOST;
use crate::reader::releases::Made;
use crate::reader::sessions::{runner_words, Own};
use crate::links::{commit, named, release};
use crate::tables::{col, nothing, table, Cell, Col, Row, Table};
use crate::theme::{regular, semibold, Tone, BODY, RED, SMALL, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{
    self, collapsing_header::CollapsingState, vec2, Align, Label, Layout, RichText, Sense, Ui, UiBuilder,
};
use jiff::{tz::TimeZone, Timestamp};

pub fn waiting(ui: &mut Ui, b: &mut Board) {
    let (w, mine) = (watchdog_of(&b.read), waiting_of(&b.read));
    // a row that could not be read shows "?" and its reason, in red
    let row = |name, shown: Result<(String, String), String>| match shown {
        Ok((n, words)) => (name, n, words, false),
        Err(why) => (name, "?".to_string(), why, true),
    };
    let items = by_item(mine.groom.as_deref().unwrap_or_default());
    let groom = Some(items.len()).filter(|n| *n > 0);
    let clock = mine.clock.clone();
    let rows = [
        row("Inbox", mine.inbox.map(|n| (n.to_string(), (if n == 0 { "Empty" } else { "To apply" }).to_string()))),
        ("Doctors", format!("{} of {MOST}", w.doctors), w.last.clone(), false),
        row("Groom", mine.groom.as_ref().map(|a| (a.len().to_string(), if a.is_empty() { "Nothing asked" } else { "" }.to_string())).map_err(Clone::clone)),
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
        |ui, b| {
            let mut open = false;
            grid(ui, "waiting", 3, |ui| {
                for (name, n, words, red) in rows {
                    ui.label(RichText::new(name).color(TEXT2));
                    ui.label(RichText::new(n).font(semibold(BODY)).color(TEXT));
                    ui.horizontal(|ui| {
                        fill(ui);
                        let mut left = |ui: &mut Ui| match groom.filter(|_| name == "Groom") {
                            Some(n) => open = groomlist::cell(ui, n),
                            None => drop(cut(ui, &words, regular(BODY), if red { RED } else { TEXT3 })),
                        };
                        if name == "Groom" {
                            groomlist::with_clock(ui, b, &clock, left);
                        } else {
                            left(ui);
                        }
                    });
                    ui.end_row();
                    if open && name == "Groom" {
                        groomlist::rows(ui, &items);
                    }
                }
            });
        },
    );
}

/// The air above each Sessions subheading (the maintainer, 2026-10-31: "a little bit of space above runners and your
/// pr-watch sessions"), so it stands with the rows under it
const SUBHEAD_GAP: f32 = 6.0;

fn subhead(ui: &mut Ui, words: &str) {
    ui.add_space(SUBHEAD_GAP);
    ui.label(RichText::new(words).font(semibold(BODY)).color(TEXT2));
}

pub fn sessions(ui: &mut Ui, b: &mut Board) {
    let s = sessions_of(&b.read);
    let head = Head::new("SESSIONS", "Sessions").facts(vec![
        fact(s.runner.len(), "runner", Tone::Plain),
        fact(s.yours.len(), "yours", Tone::Plain),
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
            // your idle sessions the read picked (reader/claudes.rs), ended each by its pid and session id
            let mut ends = vec!["endsession"];
            for x in &s.cleanup {
                ends.extend([x.pid.as_str(), x.sid.as_str()]);
            }
            if s.cleanup.is_empty() {
                action_why(ui, b, Icon::CleanUp, "Clean up", "", Kind::Plain, Some("No idle session to clean up."), vec![]);
            } else {
                // it names them first: the card is folded at first, and you have not seen the list (the old board asked)
                let names: Vec<&str> = s.cleanup.iter().map(|x| x.name.as_str()).collect();
                let way = format!("End {}: {}", s.cleanup.len(), names.join(", "));
                menu_action(ui, b, Icon::CleanUp, "Clean up", Kind::Plain, vec![(way.as_str(), cmd(&ends))]);
            }
        },
        |ui, b| {
            subhead(ui, "Runners");
            // a record or a ps the read could not make sense of, in red where the rows would be
            for line in &s.bad {
                cut(ui, line, regular(BODY), RED);
            }
            let (now, zone) = (Timestamp::now(), TimeZone::system());
            for x in &s.runner {
                let name = format!("{} {}", x.lane, x.label);
                let end = cmd(&["endsession", &x.pid, "runner"]);
                let way = format!("End the {} session", x.label);
                let (state, more, hover, red) = runner_words(x, now, &zone);
                session_row(
                    ui,
                    b,
                    SessionRow {
                        dot: Some((crate::theme::GREEN, true)),
                        name: &name,
                        owner: &x.label,
                        state,
                        more,
                        red,
                        hover,
                        path: "",
                        open: Some(Target::of_runner(x)),
                        end: End::Menu(way.as_str(), end),
                    },
                );
            }
            subhead(ui, "Your pr-watch sessions");
            for x in &s.yours {
                session_row(
                    ui,
                    b,
                    SessionRow {
                        dot: Some((crate::theme::ACCENT, x.state == "busy")),
                        name: &x.name,
                        owner: &x.name,
                        state: format!("{}, {}", x.state, age(x.minutes)),
                        more: String::new(),
                        red: false,
                        hover: String::new(),
                        path: "",
                        open: Some(Target::of_own(x)),
                        end: End::No,
                    },
                );
            }
            away_sessions(ui, b, &s.others);
        },
    );
    if b.log {
        section(
            ui,
            b,
            false,
            Head::new("LOG", "Log"),
            |_, _| {},
            |ui, b| match log_of(&b.read) {
                Ok(lines) => {
                    for x in &lines {
                        cut(ui, x, regular(SMALL), TEXT3);
                    }
                }
                Err(why) => {
                    cut(ui, &format!("Log: {why}"), regular(SMALL), RED);
                }
            },
        );
    }
    sessionview::under(ui, b, "SESSIONS");
}

/// The other Claude sessions on this Mac, folded under their count: each has Session, and End asks first; six rows
/// show. The fold is the card headers' own (their chevron, `cards::chevron`), its words in the
/// subheadings' grey (the maintainer, 2026-10-31: "inconsistent spoiler, plz use a chevron and not white text")
fn away_sessions(ui: &mut Ui, b: &mut Board, away: &[Own]) {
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
                    let end = cmd(&["endsession", &x.pid, &x.sid]);
                    let way = format!("End {}", x.name);
                    session_row(
                        ui,
                        b,
                        SessionRow {
                            dot: None,
                            name: &x.name,
                            owner: &x.name,
                            state: format!("{}, {}", x.state, age(x.minutes)),
                            more: String::new(),
                            red: false,
                            hover: String::new(),
                            path: &x.folder,
                            open: Some(Target::of_own(x)),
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
    let all = released_of(&b.read);
    let web = b.web.as_str();
    let rows: Vec<Row> = all
        .rows
        .iter()
        .map(|x| {
            let title = x.titles.first().cloned().unwrap_or_default();
            // open, the rest of what it released, and its page: the release's for PR Watch's own, else the commit's
            let mut more: Vec<String> = x.titles.iter().skip(1).cloned().collect();
            let link = match x.made {
                Made::PrWatch => named("Its release page", release(web, &x.tag)),
                _ => named("Its commit page", commit(web, &x.sha)),
            };
            if link.is_none() && !x.sha.is_empty() {
                more.push(format!("Commit {}", x.sha.chars().take(9).collect::<String>()));
            }
            Row {
                cells: vec![x.tag.clone(), x.when.clone(), title.clone()],
                title,
                more,
                link,
                ..Row::default()
            }
        })
        .collect();
    // what it could not read is counted in the head and said in red under the rows (honest state)
    let mut facts = vec![fact(all.today, "today", Tone::Good)];
    if !all.bad.is_empty() {
        facts.push(fact(all.bad.len(), "not read", Tone::Bad));
    }
    let head = Head::new("RELEASED", "Released").facts(facts);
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
            unread_lines(ui, &all.bad);
        },
    );
}
