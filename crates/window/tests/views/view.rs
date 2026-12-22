use super::fault::{Fault, Found, Place};
use super::world::World;
use crate::common;
use crate::common::fixed::{Fixed, REVIEWS_WORLD, TICKETS_WORLD, WORLD};
use crate::common::windowed::served;
use crate::look;
use eframe::egui::{vec2, Context, Pos2, Rect, Vec2};
use egui_kittest::Harness;
#[cfg(feature = "dev")]
use prw_dev::Board;
use prw_ui::collision;
use prw_ui::kit_harness::semibold_as_regular;
use prw_window::app::App;
use prw_window::appearance::Appearance;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

pub const WIDTHS: [u16; 4] = [1600, 1100, 700, 480];
const HEIGHT: f32 = 900.0;

pub type Window = Harness<'static, App>;
type Feeding = dyn Fn(&mut Fixed, Fill);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Fill {
    Full,
    Empty,
    Long,
}

impl Fill {
    pub fn word(self) -> &'static str {
        match self {
            Fill::Full => "full",
            Fill::Empty => "empty",
            Fill::Long => "long",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Face {
    Bundled,
    Machine,
}

impl Face {
    pub fn setup(self) -> fn(&Context) {
        match self {
            Face::Bundled => |ctx| {
                common::setup(ctx);
                semibold_as_regular(ctx);
            },
            Face::Machine => common::setup,
        }
    }
}

pub struct View {
    pub name: &'static str,
    pub fills: &'static [Fill],
    least: u16,
    pane: Pane,
    prs: World,
    tickets: World,
    reviews: World,
    reads: Vec<(&'static str, World)>,
    #[cfg(feature = "dev")]
    board: Option<fn(Fill) -> Board>,
    feed: Box<Feeding>,
    set_up: Rc<dyn Fn(&mut App)>,
    step: Box<dyn Fn(&mut Window)>,
}

impl View {
    pub fn of(name: &'static str, pane: Pane) -> View {
        View {
            name,
            fills: &[Fill::Full, Fill::Empty, Fill::Long],
            least: 0,
            pane,
            prs: World::fixed(WORLD),
            tickets: World::fixed(TICKETS_WORLD),
            reviews: World::fixed(REVIEWS_WORLD),
            reads: Vec::new(),
            #[cfg(feature = "dev")]
            board: None,
            feed: Box::new(|_, _| {}),
            set_up: Rc::new(|_| {}),
            step: Box::new(|_| {}),
        }
    }

    pub fn fills(self, fills: &'static [Fill]) -> View {
        View { fills, ..self }
    }

    pub fn at_least(self, least: u16) -> View {
        View { least, ..self }
    }

    pub fn prs(self, prs: World) -> View {
        View { prs, ..self }
    }

    pub fn tickets(self, tickets: World) -> View {
        View { tickets, ..self }
    }

    pub fn reviews(self, reviews: World) -> View {
        View { reviews, ..self }
    }

    pub fn answering(mut self, path: &'static str, world: World) -> View {
        self.reads.push((path, world));
        self
    }

    #[cfg(feature = "dev")]
    pub fn board(self, board: fn(Fill) -> Board) -> View {
        View {
            board: Some(board),
            ..self
        }
    }

    pub fn feeding(self, feed: impl Fn(&mut Fixed, Fill) + 'static) -> View {
        View {
            feed: Box::new(feed),
            ..self
        }
    }

    pub fn set_up(self, set_up: impl Fn(&mut App) + 'static) -> View {
        View {
            set_up: Rc::new(set_up),
            ..self
        }
    }

    pub fn then(self, step: impl Fn(&mut Window) + 'static) -> View {
        View {
            step: Box::new(step),
            ..self
        }
    }

    fn fed(&self, fill: Fill) -> Fixed {
        let mut prs: MyPrs = self.prs.read(fill);
        prs.jira_signed_in = true;
        let mut feed = served(prs, self.tickets.filled(fill), self.reviews.filled(fill));
        feed.look = Some(Appearance::default());
        for (path, world) in &self.reads {
            feed = feed.answering(path, world.filled(fill));
        }
        (self.feed)(&mut feed, fill);
        feed
    }

    fn opened(&self, fill: Fill, face: Face, width: u16) -> Window {
        let name = format!("view-{}-{}-{width}", self.name, fill.word());
        let set_up = Rc::clone(&self.set_up);
        let pane = self.pane;
        let size = Self::size(width);
        #[cfg(feature = "dev")]
        let board = self.board.map(|board| board(fill));
        let mut window = look::pane_window_in(
            face.setup(),
            &name,
            pane,
            size,
            self.fed(fill),
            move |app| {
                #[cfg(feature = "dev")]
                app.frame.set_dev_tools(board.is_some());
                #[cfg(feature = "dev")]
                if let Some(board) = board {
                    app.state.dev_panes.set_board(board);
                    app.focus_pane(pane);
                }
                set_up(app);
            },
        );
        (self.step)(&mut window);
        window.run_steps(4);
        window
    }

    fn size(width: u16) -> Vec2 {
        vec2(f32::from(width), HEIGHT)
    }

    pub fn at_each_width<T>(
        &self,
        fill: Fill,
        face: Face,
        mut take: impl FnMut(&mut Window, u16) -> T,
    ) -> Vec<(u16, Result<T, Fault>)> {
        let mut open: Option<Window> = None;
        let mut taken = Vec::new();
        for width in WIDTHS.into_iter().filter(|width| *width >= self.least) {
            let window = open.take();
            let stood = catch_unwind(AssertUnwindSafe(|| {
                let mut window = window.map_or_else(
                    || self.opened(fill, face, width),
                    |window| Self::resized(window, width),
                );
                let one = take(&mut window, width);
                (window, one)
            }));
            taken.push((
                width,
                match stood {
                    Ok((window, one)) => {
                        open = Some(window);
                        Ok(one)
                    }
                    Err(why) => Err(Fault::Panicked {
                        why: Self::said(why.as_ref()),
                    }),
                },
            ));
        }
        taken
    }

    fn resized(mut window: Window, width: u16) -> Window {
        window.set_size(Self::size(width));
        window.run_steps(4);
        window
    }

    fn said(why: &(dyn Any + Send)) -> String {
        why.downcast_ref::<String>()
            .cloned()
            .or_else(|| why.downcast_ref::<&str>().map(ToString::to_string))
            .unwrap_or_default()
    }

    pub fn found(&self, fill: Fill) -> impl Iterator<Item = Found> {
        let view = self.name;
        let faults = self.at_each_width(fill, Face::Bundled, |window, width| {
            Self::faults_in(window, Rect::from_min_size(Pos2::ZERO, Self::size(width)))
        });
        faults.into_iter().flat_map(move |(width, faults)| {
            let faults = faults.unwrap_or_else(|panicked| vec![panicked]);
            let place = Place { view, fill, width };
            faults.into_iter().map(move |fault| Found { place, fault })
        })
    }

    pub fn faults_in<S>(window: &Harness<'static, S>, frame: Rect) -> Vec<Fault> {
        collision::check(&window.ctx, &window.output().shapes, frame)
            .iter()
            .map(Fault::of)
            .collect()
    }
}
