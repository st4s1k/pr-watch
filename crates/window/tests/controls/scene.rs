use crate::common::fixed::Fixed;
use eframe::egui::Role;
use prw_window::pane::Pane;

#[derive(Clone, Copy)]
pub enum Nth {
    First,
    Last,
    At(usize),
}

#[derive(Clone, Copy)]
pub struct Target {
    pub label: &'static str,
    pub nth: Nth,
    pub role: Option<Role>,
}

impl Target {
    pub const fn label(label: &'static str) -> Self {
        Target {
            label,
            nth: Nth::First,
            role: None,
        }
    }

    pub const fn last(label: &'static str) -> Self {
        Target {
            label,
            nth: Nth::Last,
            role: None,
        }
    }

    pub const fn at(label: &'static str, at: usize) -> Self {
        Target {
            label,
            nth: Nth::At(at),
            role: None,
        }
    }

    pub const fn role(role: Role, label: &'static str) -> Self {
        Target {
            label,
            nth: Nth::First,
            role: Some(role),
        }
    }

    pub const fn row(label: &'static str) -> Self {
        Self::label(label)
    }
}

#[derive(Clone, Copy)]
pub enum Expect {
    Sends(&'static str),
    Shows(&'static str),
    Hides(&'static str),
    Opens(&'static str),
}

#[derive(Clone, Copy)]
pub struct Ask {
    pub confirm: Target,
}

#[derive(Clone, Copy)]
pub enum Surface {
    Pane(Pane),
    Panel,
}

#[derive(Clone, Copy)]
pub enum Step {
    Press(Target),
    Type(Target, &'static str),
}

pub struct Scene {
    pub key: &'static str,
    pub surface: Surface,
    pub hover: Option<Target>,
    pub types: Option<&'static str>,
    pub world: Box<dyn Fn() -> Fixed>,
    pub steps: Vec<Step>,
    pub press: Target,
    pub expect: Expect,
    pub ask: Option<Ask>,
}

impl Scene {
    pub fn of(key: &'static str, pane: Pane, world: impl Fn() -> Fixed + 'static) -> Self {
        let label = key.split_once(" › ").map_or(key, |(_, label)| label);
        Scene {
            key,
            surface: Surface::Pane(pane),
            hover: None,
            types: None,
            world: Box::new(world),
            steps: Vec::new(),
            press: Target::label(label),
            expect: Expect::Shows(""),
            ask: None,
        }
    }

    pub fn panel(key: &'static str, world: impl Fn() -> Fixed + 'static) -> Self {
        let mut scene = Self::of(key, Pane::List, world);
        scene.surface = Surface::Panel;
        scene
    }

    pub fn after(mut self, steps: &[Target]) -> Self {
        self.steps = steps.iter().copied().map(Step::Press).collect();
        self
    }

    pub fn typing(mut self, label: &'static str, words: &'static str) -> Self {
        self.steps.push(Step::Type(Target::label(label), words));
        self
    }

    pub fn pressing(mut self, press: Target) -> Self {
        self.press = press;
        self
    }

    pub fn typed(mut self, words: &'static str) -> Self {
        self.types = Some(words);
        self
    }

    pub fn hovering(mut self, target: Target) -> Self {
        self.hover = Some(target);
        self
    }

    pub fn sends(mut self, request: &'static str) -> Self {
        self.expect = Expect::Sends(request);
        self
    }

    pub fn shows(mut self, label: &'static str) -> Self {
        self.expect = Expect::Shows(label);
        self
    }

    pub fn hides(mut self, label: &'static str) -> Self {
        self.expect = Expect::Hides(label);
        self
    }

    pub fn opens(mut self, url: &'static str) -> Self {
        self.expect = Expect::Opens(url);
        self
    }

    pub fn asks(mut self, confirm: Target) -> Self {
        self.ask = Some(Ask { confirm });
        self
    }
}
