#![allow(dead_code)]
use crate::clock::FrameClock;
use crate::common::fixed::{
    Fixed, ACTIVITY_WORLD, ERRORS_WORLD, EVENTS_WORLD, QUEUE_WORLD, REVIEWS_WORLD, SESSIONS_WORLD,
    STAGES_STORY, STAGES_TICKETS_WORLD, TICKETS_WORLD, USAGE_WORLD, WORLD,
};
use crate::common::watching::{CHAT_DRAFT_WORLD, CHAT_WORLD, REPOS_WORLD};
use crate::long::Long;
use eframe::egui;
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::folds::Folds;
use prw_window::health::{Check, Health};
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::panel::PanelAnswer;
use prw_window::panelstate::PanelState;
use prw_window::panelview::PanelView;
use prw_window::rowactions::Show;
use prw_window::search::{Scope, Search};
use prw_window::settings::Section;
use prw_window::welcome::Welcome;
use prw_window::window::Window;
use std::path::PathBuf;
use std::time::Duration;

const ROWS: usize = 60;
const OPEN_ERRORS: usize = 2;
pub const FRAMES: usize = 30;
pub const FRAME_LIMIT_MS: f64 = 8.0;
const SERIES: usize = 3;
const WELCOME_WORLD: &str = include_str!("../worlds/welcome-all-missing.json");
const PANEL_WORLD: &str = include_str!("../worlds/panel.json");

pub struct Screen {
    pub name: &'static str,
    pub drawn: &'static [(&'static str, usize)],
    pub limit_ms: f64,
    prw: fn() -> Fixed,
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Kind {
    Pane(fn(&mut App)),
    Panel,
}

pub enum Shown {
    Window(Box<Harness<'static, App>>),
    Panel(Box<Harness<'static>>),
}

impl Shown {
    pub fn step(&mut self) -> Duration {
        let clock = FrameClock::start();
        match self {
            Shown::Window(harness) => harness.step(),
            Shown::Panel(harness) => harness.step(),
        };
        clock.elapsed()
    }

    pub fn median(&mut self) -> Duration {
        median((0..FRAMES).map(|_| self.step()).collect())
    }

    pub fn is_panel(&self) -> bool {
        matches!(self, Shown::Panel(_))
    }
}

pub fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

impl Screen {
    pub fn all() -> Vec<Screen> {
        vec![
            Screen::pane("My PRs", &[("List::row", ROWS)], my_prs, |app| {
                app.state.selected = Some("api#221".into());
            }),
            Screen::pane(
                "PR reviews",
                &[("ReviewRowView::show", ROWS)],
                reviews,
                |app| only(app, Pane::Reviews),
            )
            .allowed(12.5),
            Screen::pane("My tickets", &[("RowView::show", ROWS)], tickets, |app| {
                only(app, Pane::Tickets)
            })
            .allowed(12.5),
            Screen::pane("Stages", &[("List::entry", ROWS)], stages, |app| {
                only(app, Pane::Tickets);
                app.state.folds.keep(&Folds::ticket("API-212"), true);
                app.state.show = Some(Show::Stages("API-212".into()));
            }),
            Screen::pane("New ticket", &[], draft, |app| {
                only(app, Pane::Draft);
                app.open_chat(ChatUse::new_ticket());
                app.focus_pane(Pane::Draft);
            }),
            Screen::pane(
                "Sessions",
                &[("SessionRowView::show", ROWS)],
                sessions,
                |app| only(app, Pane::Sessions),
            ),
            Screen::pane(
                "Review queue",
                &[("QueueRowView::show", ROWS)],
                queue,
                |app| only(app, Pane::Queue),
            )
            .allowed(11.5),
            Screen::pane("Usage", &[], usage, |app| only(app, Pane::Usage)).allowed(13.5),
            Screen::pane("Errors", &[("ErrorsPane::row", ROWS)], errors, |app| {
                only(app, Pane::Errors)
            })
            .allowed(20.5),
            Screen::pane("Health", &[("ErrorsPane::check", ROWS)], health, |app| {
                only(app, Pane::Errors)
            }),
            Screen::pane(
                "Activity",
                &[("ActivityPane::row", ROWS)],
                activity,
                |app| only(app, Pane::Activity),
            ),
            Screen::pane("Logs", &[("LogRow::show", ROWS)], logs, |app| {
                only(app, Pane::Logs)
            }),
            Screen::pane(
                "Settings",
                &[("ReposSection::repo", ROWS), ("RulesSection::row", ROWS)],
                settings,
                |app| {
                    only(app, Pane::Settings);
                    app.state.settings.section = Section::ReposRules;
                },
            )
            .allowed(45.0),
            Screen::pane("Welcome", &[("WelcomePane::row", ROWS)], plain, |app| {
                only(app, Pane::Welcome);
                let rows = Long::world(WELCOME_WORLD, &[("/rows", ROWS)]);
                app.state.welcome.answer = Some(Welcome::parse(rows).expect("a welcome world"));
            }),
            Screen::pane("Search popup", &[("Search::row", ROWS)], my_prs, |app| {
                let mut search = Search::new(Scope::All);
                search.query = "a".into();
                app.state.search = Some(search);
            })
            .allowed(13.0),
            Screen::pane("Chat", &[("MessageView::show", ROWS)], chat, |app| {
                only(app, Pane::Chat);
                app.open_chat(ChatUse::new_ticket());
            })
            .allowed(15.0),
            Screen {
                name: "Menu-bar panel",
                drawn: &[("PanelView::pr_row", ROWS)],
                limit_ms: FRAME_LIMIT_MS,
                prw: panel,
                kind: Kind::Panel,
            },
        ]
    }

    fn pane(
        name: &'static str,
        drawn: &'static [(&'static str, usize)],
        prw: fn() -> Fixed,
        set_up: fn(&mut App),
    ) -> Screen {
        Screen {
            name,
            drawn,
            limit_ms: FRAME_LIMIT_MS,
            prw,
            kind: Kind::Pane(set_up),
        }
    }

    pub fn allowed(self, ms: f64) -> Screen {
        Screen {
            limit_ms: ms,
            ..self
        }
    }

    pub fn drew(&self) -> f64 {
        let mut shown = self.warmed();
        let mut least = f64::MAX;
        for _ in 0..SERIES {
            least = least.min(shown.median().as_secs_f64() * 1000.0);
            if least <= self.limit_ms {
                break;
            }
        }
        least
    }

    pub fn over(&self, ms: f64) -> Option<String> {
        (ms > self.limit_ms).then(|| {
            format!(
                "{} draws a frame in {ms:.2} ms, its limit is {:.2} ms",
                self.name, self.limit_ms
            )
        })
    }

    pub fn warmed(&self) -> Shown {
        let mut shown = self.show();
        shown.step();
        shown
    }

    fn show(&self) -> Shown {
        let prw = (self.prw)();
        match self.kind {
            Kind::Pane(set_up) => {
                let mut harness = window(self.name, prw, set_up);
                harness.run_steps(8);
                Shown::Window(Box::new(harness))
            }
            Kind::Panel => Self::panel(prw),
        }
    }

    fn panel(prw: Fixed) -> Shown {
        let mut state = PanelState::default();
        state.poll(&prw, 0.0);
        state.poll(&prw, 0.0);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(300.0, 760.0))
            .with_context_setup(Window::setup)
            .build_ui(move |ui| {
                PanelView::show(ui, &state, false);
            });
        harness.run_steps(3);
        Shown::Panel(Box::new(harness))
    }
}

pub fn layout(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("profile");
    std::fs::create_dir_all(&dir).unwrap();
    let slug: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    dir.join(format!("{slug}.json"))
}

fn fresh(name: &str) -> PathBuf {
    let file = layout(name);
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(file.with_extension("puffin"));
    file
}

pub fn window(name: &str, prw: Fixed, set_up: fn(&mut App)) -> Harness<'static, App> {
    let file = fresh(name);
    Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(move |_cc| {
            let mut app = App::new(file, Box::new(prw));
            set_up(&mut app);
            app
        })
}

pub fn plain() -> Fixed {
    Fixed::new(prs(WORLD), TICKETS_WORLD, REVIEWS_WORLD)
}

pub fn only(app: &mut App, pane: Pane) {
    app.close_pane(Pane::List);
    app.close_pane(Pane::Detail);
    app.focus_pane(pane);
}

fn prs(world: &str) -> MyPrs {
    let mut prs = MyPrs::parse(world).expect("a my-prs world");
    prs.jira_signed_in = true;
    prs
}

fn my_prs() -> Fixed {
    let world = Long::world(WORLD, &[("/band/cards", ROWS)]);
    Fixed::new(prs(world), TICKETS_WORLD, REVIEWS_WORLD)
}

fn reviews() -> Fixed {
    let rows = [0, 1, 2, 3].map(|band| format!("/band/bands/{band}/rows"));
    let sizes: Vec<(&str, usize)> = rows.iter().map(|rows| (rows.as_str(), ROWS / 4)).collect();
    Fixed::new(
        prs(WORLD),
        TICKETS_WORLD,
        Long::world(REVIEWS_WORLD, &sizes),
    )
}

fn tickets() -> Fixed {
    let world = Long::world(TICKETS_WORLD, &[("/groups/1/rows", ROWS)]);
    Fixed::new(prs(WORLD), world, REVIEWS_WORLD)
}

fn stages() -> Fixed {
    let story = Long::world(STAGES_STORY, &[("/subtasks", ROWS)]);
    Fixed::new(prs(WORLD), STAGES_TICKETS_WORLD, REVIEWS_WORLD).answering("/api/stages", story)
}

fn draft() -> Fixed {
    let draft = Long::world(CHAT_DRAFT_WORLD, &[("/lines", ROWS), ("/links", ROWS)]);
    plain().answering("/api/newticket/draft", draft)
}

fn sessions() -> Fixed {
    plain().answering(
        "/api/sessions",
        Long::world(SESSIONS_WORLD, &[("/rows", ROWS)]),
    )
}

fn queue() -> Fixed {
    plain().answering(
        "/api/queue",
        Long::world(QUEUE_WORLD, &[("/queues/0/rows", ROWS)]),
    )
}

fn usage() -> Fixed {
    plain().answering(
        "/api/usage",
        Long::world(USAGE_WORLD, &[("/lines", ROWS), ("/kinds", ROWS)]),
    )
}

fn errors() -> Fixed {
    let open = Long::world(ERRORS_WORLD, &[("/errors", OPEN_ERRORS)]);
    plain().answering("/api/errors", Long::world(open, &[("/errors", ROWS)]))
}

fn health() -> Fixed {
    let mut fixed = plain().answering("/api/errors", Long::world(ERRORS_WORLD, &[("/errors", 0)]));
    let check = |at: usize| {
        let red = at.is_multiple_of(5);
        Check {
            id: format!("check-{at}"),
            level: if red { "red" } else { "green" }.into(),
            name: format!("Check {at}"),
            text: "ok".into(),
            fix: if red {
                "Press Fix".into()
            } else {
                String::new()
            },
        }
    };
    fixed.health = Some(Health {
        at: "2026-11-23T14:41:00Z".into(),
        when: "14:41".into(),
        checks: (0..ROWS).map(check).collect(),
        changed: None,
    });
    fixed
}

fn activity() -> Fixed {
    plain().answering(
        "/api/activity",
        Long::world(ACTIVITY_WORLD, &[("/items", ROWS)]),
    )
}

fn logs() -> Fixed {
    plain().answering("/api/logs", Long::world(EVENTS_WORLD, &[("/lines", ROWS)]))
}

fn settings() -> Fixed {
    plain().answering(
        "/api/settings/repos",
        Long::world(
            REPOS_WORLD,
            &[("/repos", ROWS), ("/rules/groups/1/rows", ROWS)],
        ),
    )
}

fn chat() -> Fixed {
    plain().answering("/api/chat", Long::world(CHAT_WORLD, &[("/messages", ROWS)]))
}

fn panel() -> Fixed {
    let mut fixed = plain();
    fixed.panel = Some(
        PanelAnswer::parse(Long::world(PANEL_WORLD, &[("/tiles/0/rows", ROWS)]))
            .expect("a panel world"),
    );
    fixed
}
