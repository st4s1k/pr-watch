// One control of the window, set up and pressed: the pane it stands in, the world it is over, the presses that bring it into
// view (a row opened, a section picked), the control itself, and what its press must do.
use crate::common::fixed::Fixed;
use eframe::egui::Role;
use prw_window::pane::Pane;

/// Which of the nodes that carry a label is meant.
#[derive(Clone, Copy)]
pub enum Nth {
    First,
    Last,
    /// The one at this place among the nodes of the label, from the top of the pane (a button every row of a list has, as Move
    /// up, where the first and the last stand greyed).
    At(usize),
}

/// A control found by its label (its accessible name), as the window draws it.
#[derive(Clone, Copy)]
pub struct Target {
    pub label: &'static str,
    pub nth: Nth,
    /// The role of the node, when its label is also another node's (a list's name and its words).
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

    /// The `at`th node of this label, counted from the top from 0.
    pub const fn at(label: &'static str, at: usize) -> Self {
        Target {
            label,
            nth: Nth::At(at),
            role: None,
        }
    }

    /// A node of this role and label: a list's box, not the words beside it.
    pub const fn role(role: Role, label: &'static str) -> Self {
        Target {
            label,
            nth: Nth::First,
            role: Some(role),
        }
    }

    /// A row of a list, by its accessible name (its title, its number and its state).
    pub const fn row(label: &'static str) -> Self {
        Self::label(label)
    }
}

/// What the press must do.
#[derive(Clone, Copy)]
pub enum Expect {
    /// The request reached `prw`, in the page's words (`POST /api/action review-now`). The line must name it.
    Sends(&'static str),
    /// A pane, dialog or line with this label shows, and nothing was sent.
    Shows(&'static str),
    /// Nothing was sent, and the node with this label that stood before the press is gone: a dialog closed.
    Hides(&'static str),
}

/// The question a press asks first: its button that goes on and its Cancel.
#[derive(Clone, Copy)]
pub struct Ask {
    pub confirm: Target,
}

/// Where a control stands: a pane of the window, or the menu-bar panel.
#[derive(Clone, Copy)]
pub enum Surface {
    Pane(Pane),
    Panel,
}

/// One thing done on the way to the control: a press, or words typed into a field.
#[derive(Clone, Copy)]
pub enum Step {
    Press(Target),
    Type(Target, &'static str),
}

pub struct Scene {
    pub key: &'static str,
    pub surface: Surface,
    /// A line the pointer rests on before the control is pressed, for a control that shows on hover.
    pub hover: Option<Target>,
    /// Words typed into the control instead of a press on it: a search box.
    pub types: Option<&'static str>,
    pub world: Box<dyn Fn() -> Fixed>,
    pub steps: Vec<Step>,
    pub press: Target,
    pub expect: Expect,
    pub ask: Option<Ask>,
}

impl Scene {
    /// A control named `key` (`<pane> › <label>`) that is pressed by its own label, over `world`.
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

    /// A control of the menu-bar panel named `key` (`Menu-bar panel › <label>`), pressed by its own label.
    pub fn panel(key: &'static str, world: impl Fn() -> Fixed + 'static) -> Self {
        let mut scene = Self::of(key, Pane::List, world);
        scene.surface = Surface::Panel;
        scene
    }

    /// The presses that bring the control into view, in order.
    pub fn after(mut self, steps: &[Target]) -> Self {
        self.steps = steps.iter().copied().map(Step::Press).collect();
        self
    }

    /// The control is another label than the key's.
    /// Words typed into the field labelled `label`, after the presses so far.
    pub fn typing(mut self, label: &'static str, words: &'static str) -> Self {
        self.steps.push(Step::Type(Target::label(label), words));
        self
    }

    pub fn pressing(mut self, press: Target) -> Self {
        self.press = press;
        self
    }

    /// The control is a field: `words` are typed into it.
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

    pub fn asks(mut self, confirm: Target) -> Self {
        self.ask = Some(Ask { confirm });
        self
    }
}
