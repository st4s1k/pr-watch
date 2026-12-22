#![allow(dead_code)]
use crate::clock::FrameClock;
use crate::common::fixed::{
    Fixed, ACTIVITY_WORLD, ERRORS_WORLD, EVENTS_WORLD, QUEUE_WORLD, REVIEWS_WORLD, SESSIONS_WORLD,
    STAGES_STORY, STAGES_TICKETS_WORLD, TICKETS_WORLD, USAGE_WORLD, WORLD,
};
use crate::common::watching::{fix_clock, CHAT_DRAFT_WORLD, CHAT_WORLD, REPOS_WORLD};
use crate::long::Long;
use eframe::egui;
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::folds::Folds;
use prw_window::health::{Check, Health};
use prw_window::longlist::{LongList, Tally};
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::panel::PanelAnswer;
use prw_window::panelstate::PanelState;
use prw_window::panelview::PanelView;
use prw_window::rowactions::Show;
use prw_window::search::{Scope, Search};
use prw_window::settings::Section;
use prw_window::window::Window;
use std::path::PathBuf;
use std::time::Duration;

const ROWS: usize = 60;
const OPEN_ERRORS: usize = 2;
pub const FRAMES: usize = 30;
const WELCOME_WORLD: &str = include_str!("../worlds/welcome-all-missing.json");
const PANEL_WORLD: &str = include_str!("../worlds/panel.json");

pub struct Screen {
    pub name: &'static str,
    pub drawn: &'static [(&'static str, usize)],
    pub limit: u64,
    pub in_view: bool,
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
        }
        clock.elapsed()
    }

    pub fn is_panel(&self) -> bool {
        matches!(self, Shown::Panel(_))
    }

    pub fn tally(&self) -> Tally {
        match self {
            Shown::Window(harness) => LongList::tally(&harness.ctx),
            Shown::Panel(harness) => LongList::tally(&harness.ctx),
        }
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
            })
            .in_view(),
            Screen::pane(
                "PR reviews",
                &[("ReviewRowView::show", ROWS)],
                reviews,
                |app| only(app, Pane::Reviews),
            )
            .in_view(),
            Screen::pane("My tickets", &[("RowView::show", ROWS)], tickets, |app| {
                only(app, Pane::Tickets);
            })
            .in_view(),
            Screen::pane("Stages", &[("List::entry", ROWS)], stages, |app| {
                only(app, Pane::Tickets);
                app.state.folds.keep(&Folds::ticket("API-212"), true);
                app.state.show = Some(Show::Stages("API-212".into()));
            }),
            Screen::pane("New ticket", &[], draft, |app| {
                only(app, Pane::Draft);
                app.open_chat(ChatUse::clean());
                app.focus_pane(Pane::Draft);
            }),
            Screen::pane(
                "Sessions",
                &[("SessionRowView::show", ROWS)],
                sessions,
                |app| only(app, Pane::Sessions),
            )
            .in_view(),
            Screen::pane(
                "Review queue",
                &[("QueueRowView::show", ROWS)],
                queue,
                |app| only(app, Pane::Queue),
            )
            .in_view(),
            Screen::pane("Usage", &[], usage, |app| only(app, Pane::Usage)),
            Screen::pane("Errors", &[("ErrorsPane::row", ROWS)], errors, |app| {
                only(app, Pane::Errors);
            })
            .in_view(),
            Screen::pane("Health", &[("ErrorsPane::check", ROWS)], health, |app| {
                only(app, Pane::Errors);
            }),
            Screen::pane(
                "Activity",
                &[("ActivityPane::row", ROWS)],
                activity,
                |app| only(app, Pane::Activity),
            )
            .in_view(),
            Screen::pane("Logs", &[("LogRow::show", ROWS)], logs, |app| {
                only(app, Pane::Logs);
            })
            .in_view(),
            Screen::pane(
                "Settings",
                &[("ReposSection::repo", ROWS)],
                settings,
                |app| {
                    only(app, Pane::Settings);
                    app.state.settings.section = Section::ReposRules;
                },
            )
            .in_view(),
            Screen::pane("Welcome", &[("WelcomePane::row", ROWS)], plain, |app| {
                only(app, Pane::Welcome);
                let rows = Long::world(WELCOME_WORLD, &[("/rows", ROWS)]);
                app.state
                    .welcome
                    .set_answer(Some(serde_json::from_str(rows).expect("a welcome world")));
            }),
            Screen::pane("Search popup", &[("Search::row", ROWS)], my_prs, |app| {
                let mut search = Search::new(Scope::All);
                search.query = "a".into();
                app.state.search = Some(search);
            })
            .in_view(),
            Screen::pane("Chat", &[("MessageView::show", ROWS)], chat, |app| {
                only(app, Pane::Chat);
                app.open_chat(ChatUse::clean());
            })
            .in_view(),
            Screen {
                name: "Menu-bar panel",
                drawn: &[("PanelView::pr_row", ROWS)],
                limit: Self::limit_of("Menu-bar panel"),
                in_view: false,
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
            limit: Self::limit_of(name),
            in_view: false,
            prw,
            kind: Kind::Pane(set_up),
        }
    }

    pub fn named(name: &str) -> Screen {
        Self::all()
            .into_iter()
            .find(|screen| screen.name == name)
            .unwrap_or_else(|| panic!("no screen is named {name}"))
    }

    fn in_view(self) -> Screen {
        Screen {
            in_view: true,
            ..self
        }
    }

    fn limit_of(name: &str) -> u64 {
        match name {
            "My PRs" | "PR reviews" => 2000,
            "My tickets" => 1500,
            "Stages" => 1900,
            "New ticket" | "Health" | "Logs" => 2800,
            "Sessions" | "Errors" | "Activity" => 1400,
            "Review queue" => 2900,
            "Usage" => 2300,
            "Settings" | "Search popup" => 2600,
            "Chat" | "Welcome" => 2200,
            "Menu-bar panel" => 1200,
            _ => 0,
        }
    }

    pub fn draws_fewer_rows_than_it_holds(&self) {
        let tally = self.warmed().tally();
        assert!(
            tally.rows >= ROWS,
            "{} holds {ROWS} rows in its lists: {tally:?}",
            self.name
        );
        assert!(
            0 < tally.drawn && tally.drawn < tally.rows,
            "{} draws only the rows in view: {tally:?}",
            self.name
        );
    }

    pub fn allowed(self, limit: u64) -> Screen {
        Screen { limit, ..self }
    }

    pub fn over(&self, allocations: u64) -> Option<String> {
        (allocations > self.limit).then(|| {
            format!(
                "{} allocates {allocations} times in a frame, its limit is {}",
                self.name, self.limit
            )
        })
    }

    pub fn warmed(&self) -> Shown {
        let mut shown = self.show();
        shown.step();
        shown
    }

    fn show(&self) -> Shown {
        fix_clock();
        let prw = (self.prw)();
        match self.kind {
            Kind::Pane(set_up) => {
                let mut harness = window(self.name, prw, set_up);
                harness.run_steps(8);
                Shown::Window(Box::new(harness))
            }
            Kind::Panel => Self::panel(&prw),
        }
    }

    fn panel(prw: &Fixed) -> Shown {
        let mut state = PanelState::default();
        state.poll(prw, 0.0);
        state.poll(prw, 0.0);
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up_alike)
            .with_size(egui::vec2(300.0, 760.0))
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

fn set_up_alike(ctx: &egui::Context) {
    Window::setup(ctx);
    prw_ui::kit_harness::semibold_as_regular(ctx);
}

fn fresh(name: &str) -> PathBuf {
    let file = layout(name);
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(file.with_extension("puffin"));
    file
}

pub fn window(name: &str, prw: Fixed, set_up: fn(&mut App)) -> Harness<'static, App> {
    let file = fresh(name);
    prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up_alike)
        .with_size(egui::vec2(1400.0, 900.0))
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
    let mut prs = serde_json::from_str::<MyPrs>(world).expect("a my-prs world");
    prs.jira_signed_in = true;
    prs
}

fn my_prs() -> Fixed {
    let world = Long::world(WORLD, &[("/band/cards", ROWS)]);
    Fixed::new(prs(world), TICKETS_WORLD, REVIEWS_WORLD)
}

fn reviews() -> Fixed {
    let rows = [0, 1].map(|band| format!("/band/bands/{band}/rows"));
    let sizes: Vec<(&str, usize)> = rows.iter().map(|rows| (rows.as_str(), ROWS / 2)).collect();
    Fixed::new(
        prs(WORLD),
        TICKETS_WORLD,
        Long::world(REVIEWS_WORLD, &sizes),
    )
}

fn tickets() -> Fixed {
    let world = Long::world(TICKETS_WORLD, &[("/groups/0/sprints/0/rows", ROWS)]);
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
            ..Default::default()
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
    let world = Long::world(
        REPOS_WORLD,
        &[("/repos", ROWS), ("/rules/groups/1/rows", ROWS)],
    );
    plain().answering("/api/settings/repos", Long::unique(world, "/repos", "repo"))
}

fn chat() -> Fixed {
    plain().answering("/api/chat", Long::world(CHAT_WORLD, &[("/messages", ROWS)]))
}

fn panel() -> Fixed {
    let mut fixed = plain();
    fixed.panel = Some(
        serde_json::from_str::<PanelAnswer>(Long::world(PANEL_WORLD, &[("/tiles/0/rows", ROWS)]))
            .expect("a panel world"),
    );
    fixed
}
