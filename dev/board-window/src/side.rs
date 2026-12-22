use crate::cards::{part, section, Head};
use crate::controls::{Controls, Kind};
use crate::lane::Lanes;
use crate::links::Links;
use crate::nosession::{ActionFace, NoSession};
use crate::parts::{cut, fact, quiet};
use crate::reader::releases::Made;
use crate::reader::sessions::{runner_words, Own};
use crate::run::cmd;
use crate::sessionrow::{session_row, End, SessionRow};
use crate::sessionview::{Target, View};
use crate::tables::{col, no_rows, nothing, table, Cell, Col, Row, Table};
use crate::Board;
use eframe::egui::{self, RichText, Ui};
use jiff::{tz::TimeZone, Timestamp};
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, regular, semibold, Tone, BODY, SMALL};

const SUBHEAD_GAP: f32 = 6.0;
const ROWS_GAP: f32 = 3.0;
const AWAY: &str = "OTHER SESSIONS";

pub struct Side;

impl Side {
    fn subhead(ui: &mut Ui, words: &str) {
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        let t = theme::tokens(ui.ctx());
        ui.add_space(SUBHEAD_GAP);
        ui.label(RichText::new(words).font(semibold(BODY)).color(t.muted));
        ui.add_space(ROWS_GAP);
    }

    fn sessions_actions(ui: &mut Ui, b: &mut Board) {
        let s = std::sync::Arc::clone(&b.snap.sessions);
        if Controls::log(ui, b, "", b.log) {
            b.log = !b.log;
        }
        let mut ends = vec!["endsession"];
        for x in &s.cleanup {
            ends.extend([x.pid.as_str(), x.sid.as_str()]);
        }
        if s.cleanup.is_empty() {
            NoSession::action_why(
                ui,
                b,
                &ActionFace {
                    icon: Icon::CleanUp,
                    words: "Clean up",
                    kind: Kind::Plain,
                },
                "",
                Some("No idle session to clean up."),
                vec![],
            );
        } else {
            let names: Vec<&str> = s.cleanup.iter().map(|x| x.name.as_str()).collect();
            let way = format!("End {}: {}", s.cleanup.len(), names.join(", "));
            Controls::menu_action(
                ui,
                b,
                Icon::CleanUp,
                "Clean up",
                Kind::Plain,
                &[(way.as_str(), cmd(&ends))],
            );
        }
    }

    fn sessions_rows(ui: &mut Ui, b: &mut Board) {
        let t = theme::tokens(ui.ctx());
        let s = std::sync::Arc::clone(&b.snap.sessions);
        Self::subhead(ui, "Runners");
        for line in &s.bad {
            cut(ui, line, regular(BODY), t.red);
        }
        let (now, zone) = (Timestamp::now(), TimeZone::system());
        for x in &s.runner {
            let name = crate::runners::session_name(&x.lane, &x.label);
            let end = cmd(&["endsession", &x.pid, "runner"]);
            let way = format!("End the {} session", x.label);
            let (state, more, hover, red) = runner_words(x, now, &zone);
            session_row(
                ui,
                b,
                SessionRow {
                    dot: Some((t.green, true)),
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
        if s.runner.is_empty() && s.ps.is_none() {
            quiet(ui, "No runner session runs now.", t.faint);
        }
        Self::subhead(ui, "Your pr-watch sessions");
        if s.yours.is_empty() && s.ps.is_none() {
            quiet(ui, "None of your sessions is open.", t.faint);
        }
        for x in &s.yours {
            session_row(
                ui,
                b,
                SessionRow {
                    dot: Some((t.blue, x.state == "busy")),
                    name: &x.name,
                    owner: &x.name,
                    state: format!("{}, {}", x.state, Self::age(x.minutes)),
                    more: String::new(),
                    red: false,
                    hover: String::new(),
                    path: "",
                    open: Some(Target::of_own(x)),
                    end: End::No,
                },
            );
        }
        Self::away_sessions(ui, b, &s.others);
    }

    pub fn log_fold(ui: &mut Ui, b: &mut Board) {
        let t = theme::tokens(ui.ctx());
        section(
            ui,
            b,
            false,
            &Head::new("LOG", "Log"),
            |_, _| {},
            |ui, b| match b.snap.log.as_ref() {
                Ok(lines) => {
                    for x in lines {
                        cut(ui, x, regular(SMALL), t.faint);
                    }
                }
                Err(why) => {
                    cut(ui, &format!("Log: {why}"), regular(SMALL), t.red);
                }
            },
        );
    }

    fn sessions_extra(ui: &mut Ui, b: &mut Board) {
        if b.log {
            Self::log_fold(ui, b);
        }
        View::under(ui, b, "SESSIONS");
    }

    pub fn sessions_body(ui: &mut Ui, b: &mut Board) {
        ui.horizontal_wrapped(|ui| Self::sessions_actions(ui, b));
        Self::sessions_rows(ui, b);
        Self::sessions_extra(ui, b);
    }

    pub fn sessions(ui: &mut Ui, b: &mut Board) {
        let s = std::sync::Arc::clone(&b.snap.sessions);
        let log_label = if b.log { "Close log" } else { "Log" };
        let right_w = SplitRow::sum_w(
            ui,
            &[
                Controls::action_w(ui, log_label),
                Controls::action_w(ui, "Clean up"),
            ],
        );
        let head = Head::new("SESSIONS", "Sessions")
            .facts(vec![
                fact(s.runner.len(), "runner", Tone::Plain),
                fact(s.yours.len(), "yours", Tone::Plain),
            ])
            .actions_width(right_w);
        section(
            ui,
            b,
            false,
            &head,
            Self::sessions_actions,
            Self::sessions_rows,
        );
        Self::sessions_extra(ui, b);
    }

    fn away_sessions(ui: &mut Ui, b: &mut Board, away: &[Own]) {
        let n = away.len();
        let words = format!(
            "{n} other session{} on this Mac",
            if n == 1 { "" } else { "s" }
        );
        ui.add_space(SUBHEAD_GAP);
        part(
            ui,
            b,
            true,
            &Head::new(AWAY, &words),
            |_, _| {},
            |ui, b| {
                egui::ScrollArea::vertical()
                    .max_height(6.0 * 22.0)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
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
                                    state: format!("{}, {}", x.state, Self::age(x.minutes)),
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
            },
        );
    }

    fn age(min: i64) -> String {
        match min {
            m if m < 60 => format!("{m} min"),
            m if m < 24 * 60 => format!("{} h", m / 60),
            m => format!("{} d", m / (24 * 60)),
        }
    }

    pub fn released_body(ui: &mut Ui, b: &mut Board) {
        let all = std::sync::Arc::clone(&b.snap.releases);
        let web = b.web.as_str();
        let rows: Vec<Row> = all
            .rows
            .iter()
            .map(|x| {
                let title = x.titles.first().cloned().unwrap_or_default();
                let mut more: Vec<String> = x.titles.iter().skip(1).cloned().collect();
                let link = match x.made {
                    Made::PrWatch => Links::named("Its release page", Links::release(web, &x.tag)),
                    _ => Links::named("Its commit page", Links::commit(web, &x.sha)),
                };
                if link.is_none() && !x.sha.is_empty() {
                    more.push(format!(
                        "Commit {}",
                        x.sha.chars().take(9).collect::<String>()
                    ));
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
        let t = Table {
            key: "RELEASED",
            columns: &RELEASED,
            actions: &[],
            act: &nothing,
            menu: &[],
        };
        if all.rows.is_empty() && all.bad.is_empty() {
            no_rows(ui, "No releases yet.");
        }
        table(ui, b, t, rows);
        Lanes::unread_lines(ui, &all.bad);
    }

    pub fn released(ui: &mut Ui, b: &mut Board) {
        let all = std::sync::Arc::clone(&b.snap.releases);
        let mut facts = vec![fact(all.today, "today", Tone::Green)];
        if !all.bad.is_empty() {
            facts.push(fact(all.bad.len(), "not read", Tone::Red));
        }
        let head = Head::new("RELEASED", "Released").facts(facts);
        section(ui, b, false, &head, |_, _| {}, Self::released_body);
    }
}

const RELEASED: [Col; 3] = [
    col("Version", Cell::Pill),
    col("When", Cell::Time),
    col("What", Cell::Title),
];
