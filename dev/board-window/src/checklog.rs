// The Check log under In flight: a press on Check opens the log of the check's step (reader/checklog.rs) as a part under the
// card, until Close log. It is read on a thread of its own, never in a frame; while the check runs it is read again every 2 s, a
// "live" pill says so. A step dropdown shows when the check has more than one log. A log that is gone says "log removed".
use crate::cards::{part, Head};
use crate::controls::{self, dropdown};
use crate::icons::Icon;
use crate::parts::{cut, pill, quiet};
use crate::reader::checklog::{self, CheckLog};
use crate::theme::{regular, semibold, Tone, BODY, RED, SMALL, TEXT, TEXT3};
use crate::Board;
use eframe::egui::Ui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

/// How often the log is read again while its check runs
const EVERY: Duration = Duration::from_secs(2);

/// The log opened under the card `at`: the step's logs, whether it is read again, and the last answer (none
/// before one came; some(none) when no log file exists)
pub struct Open {
    at: String,
    logs: Vec<(String, String)>,
    live: Arc<AtomicBool>,
    got: Option<Option<CheckLog>>,
    rx: Receiver<Option<CheckLog>>,
}

impl Board {
    /// Opens the Check log of `logs` under the card `at`; `live` while the check runs
    pub fn open_check(&mut self, at: &str, logs: &[(String, String)], live: bool) {
        self.folded.remove(&format!("{} CHECK LOG", at.to_uppercase()));
        self.check = Some(self.read_check(at, logs, None, live));
    }

    /// Whether the Check log is open under the card `at`
    pub fn check_open(&self, at: &str) -> bool {
        self.check.as_ref().is_some_and(|o| o.at == at)
    }

    /// What the lane's card shows now: `logs` of the item in flight (none: no item) and whether its check runs. A log opened for
    /// another item shuts; one whose check ended stops being read again
    pub fn sync_check(&mut self, at: &str, logs: &[(String, String)], live: bool) {
        match self.check.as_ref().filter(|o| o.at == at) {
            Some(open) if open.logs == logs => open.live.store(live, Ordering::Relaxed),
            Some(_) => self.check = None,
            None => {}
        }
    }

    /// The reading, on a thread of its own: it sends at once, and again every 2 s while `live`, until nobody takes it (Close)
    fn read_check(
        &self,
        at: &str,
        logs: &[(String, String)],
        pick: Option<String>,
        live: bool,
    ) -> Open {
        let (send, rx) = channel();
        let live = Arc::new(AtomicBool::new(live));
        let (tools, again, mine, flag) = (self.tools.clone(), self.ctx.clone(), logs.to_vec(), live.clone());
        std::thread::spawn(move || loop {
            let got = tools
                .as_deref()
                .and_then(|t| checklog::read(t, &mine, pick.as_deref()));
            if send.send(got).is_err() {
                return;
            }
            if let Some(ctx) = again.lock().unwrap().as_ref() {
                ctx.request_repaint();
            }
            if !flag.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(EVERY);
        });
        Open {
            at: at.into(),
            logs: logs.to_vec(),
            live,
            got: None,
            rx,
        }
    }
}

/// The Check log, when it is the one opened under the card `at`
pub fn under(ui: &mut Ui, b: &mut Board, at: &str) {
    let Some(open) = b.check.as_mut().filter(|o| o.at == at) else {
        return;
    };
    while let Ok(got) = open.rx.try_recv() {
        open.got = Some(got);
    }
    let (got, live, logs) = (open.got.clone(), open.live.load(Ordering::Relaxed), open.logs.clone());
    let mut picked = None;
    part(
        ui,
        b,
        false,
        Head::new(&format!("{} CHECK LOG", at.to_uppercase()), "Check log"),
        |ui, b| {
            if live {
                pill(ui, "live", Tone::Accent, true);
            }
            if let Some(log) = got.clone().flatten().filter(|l| l.steps.len() > 1) {
                picked = dropdown(ui, "Check log step", &log.step, &log.steps, &[]);
            }
            if controls::quiet(ui, b, Icon::Close, "Close log", "check", true, vec![]) {
                b.check = None;
            }
        },
        |ui, _| match &got {
            None => quiet(ui, "loading", TEXT3),
            Some(None) => quiet(ui, "log removed", TEXT3),
            Some(Some(log)) => body(ui, log),
        },
    );
    if let Some(step) = picked {
        b.check = Some(b.read_check(at, &logs, Some(step), live));
    }
}

/// What failed first (each name, its lines in red), how many earlier lines are not shown, then the last lines
fn body(ui: &mut Ui, log: &CheckLog) {
    for failure in &log.failed {
        cut(ui, &failure.name, semibold(BODY), RED);
        failure
            .lines
            .iter()
            .for_each(|line| drop(cut(ui, line, regular(SMALL), RED)));
    }
    if log.cut > 0 {
        quiet(ui, format!("{} earlier lines not shown", log.cut), TEXT3);
    }
    if log.log.is_empty() && log.failed.is_empty() {
        quiet(ui, "no lines yet", TEXT3);
    }
    log.log
        .iter()
        .for_each(|line| drop(cut(ui, line, regular(SMALL), TEXT3)));
}
