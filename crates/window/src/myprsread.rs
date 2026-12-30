#[cfg(feature = "plus")]
use crate::folds::Folds;
use crate::framelayout::FrameLayout;
use crate::myprs::MyPrs;
use crate::pane::Pane;
use crate::pending::Listed;
use crate::prw::Prw;
use crate::reading::Reading;
use crate::said::{Press, Said};
use crate::state::State;
use std::sync::mpsc::Receiver;

const REFRESH_EVERY: f64 = 10.0;

pub struct MyPrsRead {
    checking: Option<Receiver<Result<String, String>>>,
    reading: Option<Receiver<Result<MyPrs, String>>>,
    again: bool,
    changes: Option<Receiver<()>>,
}

impl MyPrsRead {
    pub fn new(changes: Option<Receiver<()>>) -> Self {
        MyPrsRead {
            checking: None,
            reading: None,
            again: false,
            changes,
        }
    }

    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub fn check_now(&mut self, prw: &dyn Prw, said: &mut Said) {
        if self.is_checking() {
            return;
        }
        said.wait(Press::Check, "Checking…");
        self.checking = Some(prw.check_now());
    }

    pub fn poll_check(
        &mut self,
        prw: &dyn Prw,
        state: &mut State,
        frame: &FrameLayout,
        said: &mut Said,
    ) {
        let Some(rx) = &self.checking else {
            return;
        };
        let Some(outcome) = Reading::<Result<String, String>>::recv_raw(rx) else {
            return;
        };
        self.checking = None;
        match outcome {
            Some(result) => {
                said.answer(Press::Check, result);
                self.read_fresh(prw, state, frame);
                state.sessions.refresh(prw);
                if frame.on_screen(Pane::Reviews) {
                    state.reviews.refresh(prw);
                }
            }
            None => said.failed(Press::Check, "Check now ended without an answer".into()),
        }
    }

    pub fn read(&mut self, prw: &dyn Prw, state: &mut State, frame: &FrameLayout) {
        if self.reading.is_some() {
            return;
        }
        self.ask(prw, state, frame);
    }

    pub fn read_fresh(&mut self, prw: &dyn Prw, state: &mut State, frame: &FrameLayout) {
        if self.reading.is_some() {
            self.again = true;
            return;
        }
        self.ask(prw, state, frame);
    }

    fn ask(&mut self, prw: &dyn Prw, state: &mut State, frame: &FrameLayout) {
        self.again = false;
        self.reading = Some(prw.my_prs());
        if frame.on_screen(Pane::Welcome) || state.welcome.awaits_first_answer() {
            state.welcome.read(prw);
        }
        let shown = frame.on_screen(Pane::Errors);
        state.errors.read_round(prw, shown);
        state.queue.read_round(prw);
        state.update.read_round(prw);
        state.mentions.read(prw);
        Self::read_merged(prw, state, frame);
        if frame.on_screen(Pane::Recent) {
            state.recent.read(prw);
        }
        #[cfg(feature = "plus")]
        if frame.on_screen(Pane::List) {
            let open = state.folds.open(&Folds::history("all"), false);
            state.history.read(prw, open);
        }
    }

    fn read_merged(prw: &dyn Prw, state: &mut State, frame: &FrameLayout) {
        if frame.on_screen(Pane::List) || frame.on_screen(Pane::Reviews) {
            state.merged.read(prw, state.repo_filter.as_deref());
        }
    }

    pub fn poll_read(
        &mut self,
        prw: &dyn Prw,
        state: &mut State,
        frame: &FrameLayout,
        now: f64,
    ) -> bool {
        if let Some(rx) = &self.reading {
            let Some(result) = Reading::recv(rx, "Reading My PRs") else {
                return false;
            };
            self.reading = None;
            state.read_at = Some(now);
            let mut close_tickets = false;
            let landed =
                match result {
                    Ok(data) => {
                        let signed_in = cfg!(feature = "plus") && data.jira_signed_in;
                        state.settings.file_changed(&data.config_stamp, prw);
                        if state.repo_filter.as_deref().is_some_and(|picked| {
                            !data.watched.iter().any(|repo| repo.name == picked)
                        }) {
                            state.repo_filter = None;
                        }
                        state.my_prs = Some(data);
                        state.read_failed = None;
                        state.set_jira_signed_in(signed_in);
                        close_tickets = !signed_in;
                        state.settings.keys.read_unloaded(prw);
                        true
                    }
                    Err(why) => {
                        state.read_failed = Some(why);
                        false
                    }
                };
            if self.again {
                self.ask(prw, state, frame);
            } else if landed {
                state.pending.listed(Listed::MyPrs);
            }
            return close_tickets;
        }
        match state.read_at {
            Some(at) if REFRESH_EVERY - (now - at) > 0.0 => {}
            _ => self.read(prw, state, frame),
        }
        false
    }

    pub fn poll_changes(&mut self, prw: &dyn Prw, state: &mut State, frame: &FrameLayout) {
        let changed = self
            .changes
            .as_ref()
            .is_some_and(|changes| changes.try_iter().count() > 0);
        if changed {
            state.mentions.read(prw);
            if frame.on_screen(Pane::Reviews) {
                state.reviews.refresh(prw);
            }
            if frame.on_screen(Pane::List) || frame.on_screen(Pane::Detail) {
                self.read_fresh(prw, state, frame);
            } else {
                Self::read_merged(prw, state, frame);
            }
        }
    }

    pub fn next_wait(&self, read_at: Option<f64>, now: f64) -> Option<f64> {
        read_at
            .filter(|_| self.reading.is_none())
            .map(|at| (REFRESH_EVERY - (now - at)).max(0.0))
    }
}
