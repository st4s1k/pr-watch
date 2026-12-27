use super::known::KnownRow;
use super::late::{Late, LateGate, Released};
use super::listed::ListedIndex;
use super::row::{Answer, Outcome, Step, TargetPane};
use crate::common::fixed::{ACTIONS_WORLD, REVIEWS_CARDS_WORLD};
use crate::controls::scene::Target;
use crate::controls::shown::{Shown, VisibleControl};
use crate::controls::worlds::{Worlds, GROUPED};
use eframe::egui::Role;
use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};

const PANEL_WORLD: &str = include_str!("../worlds/panel.json");
const ERR_TEXT: &str = "server error";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    NoPanic,
    FoldStays,
    ErrorFreesButton,
    NoDoubleOrder,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    None,
    PanicOnPress,
    StaleFoldFlip,
    StuckAfterError,
    DoubleOrder,
}

#[derive(Clone, Copy)]
enum Buttons {
    Plain,
    Dialogs,
}

#[derive(Clone, Copy)]
struct Clicked {
    pane: TargetPane,
    target: Target,
    sent_before: usize,
}

impl Clicked {
    fn name(&self) -> String {
        format!("{}/{}", self.pane.name(), self.target.label)
    }
}

#[derive(Clone, Copy)]
struct PressedFold {
    click: Clicked,
    is_open: bool,
}

struct PendingPress {
    click: Clicked,
    request: Released,
}

#[derive(Clone, Copy, Default)]
pub struct Reached {
    presses: usize,
    folds_after_late_answer: usize,
    buttons_after_error: usize,
    double_presses_with_order: usize,
}

impl Reached {
    pub fn of(self, rule: Rule) -> usize {
        match rule {
            Rule::NoPanic => self.presses,
            Rule::FoldStays => self.folds_after_late_answer,
            Rule::ErrorFreesButton => self.buttons_after_error,
            Rule::NoDoubleOrder => self.double_presses_with_order,
        }
    }
}

pub struct Runner {
    shown: Shown,
    gate: LateGate,
    pane: TargetPane,
    trace: Vec<String>,
    rule: Rule,
    fault: Fault,
    known: &'static [KnownRow],
    pressed_folds: Vec<PressedFold>,
    pending_presses: Vec<PendingPress>,
    reached: Reached,
}

impl Runner {
    pub fn open(name: &str, rule: Rule, fault: Fault) -> Self {
        let mut fixed = Worlds::prs_of(GROUPED);
        fixed.tickets = ACTIONS_WORLD;
        fixed.reviews = REVIEWS_CARDS_WORLD;
        fixed.panel = Some(serde_json::from_str(PANEL_WORLD).expect("a valid panel world"));
        let (late, gate) = Late::wrap(fixed);
        let shown = Shown::window_with(TargetPane::MyPrs.pane(), name, Box::new(late));
        gate.start_holding();
        Runner {
            shown,
            gate,
            pane: TargetPane::MyPrs,
            trace: Vec::new(),
            rule,
            fault,
            known: KnownRow::ALL,
            pressed_folds: Vec::new(),
            pending_presses: Vec::new(),
            reached: Reached::default(),
        }
    }

    pub fn play_known_rows_too(mut self) -> Self {
        self.known = &[];
        self
    }

    pub fn button(&self, label: &str) -> usize {
        let buttons = self.visible_buttons(Buttons::Plain);
        (0..buttons.len().pow(2))
            .find(|&idx| pick(&buttons, idx).is_some_and(|button| button.label == label))
            .unwrap_or_else(|| panic!("no button `{label}`: {}", self.shown.labels()))
    }

    pub fn reached(&self) -> Reached {
        self.reached
    }

    pub fn play(&mut self, steps: &[Step]) -> Result<(), String> {
        let played = catch_unwind(AssertUnwindSafe(|| {
            steps.iter().try_for_each(|&step| self.step(step))
        }));
        played
            .unwrap_or_else(|panic| Err(format!("panicked: {}", Self::panic_words(&*panic))))
            .map_err(|why| format!("{why}\n{}", self.trace.join("\n")))
    }

    fn panic_words(panic: &(dyn Any + Send)) -> String {
        panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(ToString::to_string))
            .unwrap_or_else(|| "no words".into())
    }

    fn step(&mut self, step: Step) -> Result<(), String> {
        match step {
            Step::Tab(pane) => self.switch_tab(pane),
            Step::Fold(idx) => self.toggle_fold(idx),
            Step::Press(idx) => self.press(idx),
            Step::DoublePress(idx) => return self.double_press(idx),
            Step::Dialog(idx) => self.open_and_close_dialog(idx),
            Step::Answer(answer) => return self.release_answer(answer),
        }
        Ok(())
    }

    fn switch_tab(&mut self, pane: TargetPane) {
        self.pane = pane;
        self.trace.push(format!("tab {}", pane.name()));
        self.shown.focus_pane(pane.pane());
    }

    fn visible_folds(&self) -> Vec<VisibleControl> {
        let index = ListedIndex::global();
        self.shown
            .visible_controls()
            .into_iter()
            .filter(|c| {
                !c.disabled
                    && c.toggled.is_some()
                    && !matches!(c.role, Role::CheckBox | Role::Switch)
            })
            .filter(|c| index.has(self.pane, &c.label) && !index.is_chrome(&c.label))
            .collect()
    }

    fn visible_buttons(&self, which: Buttons) -> Vec<VisibleControl> {
        let index = ListedIndex::global();
        let mut buttons: Vec<VisibleControl> = self
            .shown
            .visible_controls()
            .into_iter()
            .filter(|c| {
                !c.disabled && matches!(c.role, Role::Button | Role::Link) && c.toggled.is_none()
            })
            .filter(|c| {
                let is_dialog = index.is_dialog(self.pane, &c.label);
                match which {
                    Buttons::Dialogs => is_dialog,
                    Buttons::Plain => !is_dialog && index.has(self.pane, &c.label),
                }
            })
            .collect();
        buttons.sort_by_key(|c| index.is_chrome(&c.label));
        buttons
    }

    fn bring(&mut self, target: Target) -> bool {
        if self.shown.locked(target) != Some(false) {
            return false;
        }
        self.shown.bring(target);
        !self.shown.is_covered(target)
    }

    fn click(&mut self, target: Target) -> bool {
        let is_clicked = self.shown.click(target).is_ok();
        if is_clicked {
            self.shown.run_steps(3);
        }
        is_clicked
    }

    fn click_as(&mut self, word: &str, control: &VisibleControl) -> Option<Clicked> {
        let target = Target::role(control.role, leaked(&control.label));
        if !self.bring(target) {
            return None;
        }
        let click = Clicked {
            pane: self.pane,
            target,
            sent_before: self.gate.sent_count(),
        };
        self.trace.push(format!("{word} {}", click.name()));
        self.click(target).then_some(click)
    }

    fn is_known(&self, click: &Clicked) -> bool {
        let place = ListedIndex::global().place(click.pane, click.target.label);
        self.known
            .iter()
            .any(|row| row.is(self.rule, place, click.target.label))
    }

    fn toggle_fold(&mut self, idx: usize) {
        let folds = self.visible_folds();
        let Some(click) = pick(&folds, idx).and_then(|fold| self.click_as("fold", fold)) else {
            return;
        };
        self.pressed_folds
            .retain(|fold| fold.click.name() != click.name());
        if let Some(is_open) = self.shown.toggled(click.target) {
            self.pressed_folds.push(PressedFold { click, is_open });
        }
    }

    fn press(&mut self, idx: usize) {
        let buttons = self.visible_buttons(Buttons::Plain);
        let Some(click) = pick(&buttons, idx).and_then(|button| self.click_as("press", button))
        else {
            return;
        };
        assert!(self.fault != Fault::PanicOnPress, "planted panic on press");
        self.reached.presses += 1;
        let is_in_pane = !ListedIndex::global().is_chrome(click.target.label);
        let request = self.gate.first_pending(click.sent_before, |route| {
            route.starts_with("POST ") || (is_in_pane && self.pane.has_button_that_reads(route))
        });
        if let Some(request) = request {
            self.pending_presses.push(PendingPress { click, request });
        }
    }

    fn double_press(&mut self, idx: usize) -> Result<(), String> {
        let buttons = self.visible_buttons(Buttons::Plain);
        let Some(click) = pick(&buttons, idx).and_then(|button| self.click_as("press x2", button))
        else {
            return Ok(());
        };
        self.reached.presses += 1;
        let first_sent = self.gate.sent_since(click.sent_before).into_iter().next();
        let count = |controls: &[VisibleControl]| {
            controls
                .iter()
                .filter(|c| c.label == click.target.label && Some(c.role) == click.target.role)
                .count()
        };
        let is_still_there = count(&self.visible_buttons(Buttons::Plain)) >= count(&buttons);
        if is_still_there && !self.shown.is_covered(click.target) {
            self.click(click.target);
        }
        match first_sent {
            Some(route) if self.rule == Rule::NoDoubleOrder && !self.is_known(&click) => {
                self.check_one_order(&click, &route)
            }
            _ => Ok(()),
        }
    }

    fn check_one_order(&mut self, click: &Clicked, route: &str) -> Result<(), String> {
        self.reached.double_presses_with_order += 1;
        if self.fault == Fault::DoubleOrder {
            self.gate.inject_duplicate(route);
        }
        let sent = self.gate.sent_since(click.sent_before);
        let times = sent.iter().filter(|one| *one == route).count();
        if times > 1 && self.gate.open_count(route) > 1 {
            return Err(format!(
                "double order on {}: `{route}` sent {times} times while open",
                click.name()
            ));
        }
        Ok(())
    }

    fn open_and_close_dialog(&mut self, idx: usize) {
        let dialogs = self.visible_buttons(Buttons::Dialogs);
        let opened = pick(&dialogs, idx).and_then(|button| self.click_as("dialog", button));
        if opened.is_none() {
            return;
        }
        let closed = ["Cancel", "Close"].into_iter().find(|label| {
            let target = Target::role(Role::Button, label);
            self.bring(target) && self.click(target)
        });
        self.trace
            .push(format!("closed by {}", closed.unwrap_or("nothing")));
    }

    fn release_answer(&mut self, answer: Answer) -> Result<(), String> {
        let error = (answer.outcome == Outcome::Error).then_some(ERR_TEXT);
        let Some(released) = self.gate.release(answer.turn, error) else {
            return Ok(());
        };
        self.trace.push(format!(
            "answer #{} {} ({})",
            released.id,
            answer.words(),
            released.route
        ));
        self.shown.run_steps(3);
        match self.rule {
            Rule::FoldStays => self.check_folds_after_late(&released),
            Rule::ErrorFreesButton if answer.outcome == Outcome::Error => {
                self.check_button_after_error(&released)
            }
            Rule::ErrorFreesButton | Rule::NoPanic | Rule::NoDoubleOrder => Ok(()),
        }
    }

    fn check_folds_after_late(&mut self, released: &Released) -> Result<(), String> {
        let older: Vec<PressedFold> = self
            .pressed_folds
            .iter()
            .filter(|fold| fold.click.pane == self.pane && released.id < fold.click.sent_before)
            .filter(|fold| !self.is_known(&fold.click))
            .copied()
            .collect();
        for PressedFold { click, is_open } in older {
            if self.fault == Fault::StaleFoldFlip {
                self.click(click.target);
            }
            let Some(is_open_now) = self.shown.toggled(click.target) else {
                continue;
            };
            self.reached.folds_after_late_answer += 1;
            if is_open_now != is_open {
                return Err(format!(
                    "fold {} flipped from {is_open} to {is_open_now} after late answer #{} ({})",
                    click.name(),
                    released.id,
                    released.route
                ));
            }
        }
        Ok(())
    }

    fn check_button_after_error(&mut self, released: &Released) -> Result<(), String> {
        let answered = self
            .pending_presses
            .iter()
            .position(|press| press.request.id == released.id);
        let Some(at) = answered else {
            return Ok(());
        };
        let click = self.pending_presses.remove(at).click;
        if click.pane != self.pane || self.is_known(&click) {
            return Ok(());
        }
        let Some(is_locked) = self.shown.locked(click.target) else {
            return Ok(());
        };
        self.reached.buttons_after_error += 1;
        let blame = |what: &str| {
            Err(format!(
                "button {} {what} after error on `{}`",
                click.name(),
                released.route
            ))
        };
        if self.fault == Fault::StuckAfterError || is_locked || self.shown.is_busy(click.target) {
            return blame("stayed stuck");
        }
        if !self.shown.has_text_contains(ERR_TEXT) {
            return blame("did not show error text");
        }
        if !self.bring(click.target) {
            return Ok(());
        }
        let sent_before = self.gate.sent_count();
        if !self.click(click.target) || self.gate.sent_count() == sent_before {
            return blame("did not work when pressed again");
        }
        Ok(())
    }
}

fn pick(controls: &[VisibleControl], idx: usize) -> Option<&VisibleControl> {
    let mut kinds: Vec<(String, Vec<&VisibleControl>)> = Vec::new();
    for control in controls {
        let kind = ListedIndex::without_ids(&control.label);
        match kinds.iter_mut().find(|(known, _)| *known == kind) {
            Some((_, same)) => same.push(control),
            None => kinds.push((kind, vec![control])),
        }
    }
    let (_, same) = kinds.get(idx.checked_rem(kinds.len())?)?;
    same.get((idx / kinds.len()) % same.len()).copied()
}

fn leaked(label: &str) -> &'static str {
    Box::leak(label.to_string().into_boxed_str())
}
