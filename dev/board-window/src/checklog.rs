// The Check log under In flight: a press on Check opens the log of the check's step (reader/checklog.rs) as a part under the
// card, until Close log. It is read on a thread of its own, never in a frame; while the check runs it is read again every 2 s, a
// "live" pill says so. A step dropdown shows when the check has more than one log. A log that is gone says "log removed".
use crate::cards::{part, Head};
use crate::controls::Controls;
use crate::icons::Icon;
use crate::parts::{pill, quiet};
use crate::reader::checklog::{self, CheckLog};
use crate::reader::stagelog::Want;
use crate::reader::stages::StageName;
use crate::theme::{semibold, Tone, BODY, RED, SMALL, TEXT3};
use crate::wheel::Wheel;
use crate::Board;
use eframe::egui::{
    scroll_area::ScrollSource, Color32, FontId, Label, Rect, RichText, ScrollArea, Ui,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

/// How often the log is read again while its check runs
const EVERY: Duration = Duration::from_secs(2);
/// The part's key in the board's selection: a click in the log selects it, then the wheel scrolls it
const KEY: &str = "CHECK LOG";
/// The log's area is at most this high: 12 rows of 22 px
const HIGH: f32 = 264.0;

/// The log opened under the card `at`: the step's logs, whether it is read again, and the last answer (none
/// before one came; some(none) when no log file exists)
pub struct Open {
    at: String,
    want: Want,
    live: Arc<AtomicBool>,
    got: Option<Option<CheckLog>>,
    rx: Receiver<Option<CheckLog>>,
}

impl Open {
    /// Whether this is the log opened under the card `at`
    pub fn is_at(&self, at: &str) -> bool {
        self.at == at
    }

    pub fn stage(&self) -> StageName {
        self.want.stage
    }

    pub fn keeps(&self, want: &Want) -> bool {
        let same = self.want.stage == want.stage
            && self.want.commit == want.commit
            && self.want.opens == want.opens;
        if same {
            self.live.store(want.live, Ordering::Relaxed);
        }
        same
    }

    pub fn follows(&self, want: &Want) -> bool {
        self.want.stage == want.stage && self.want.commit == want.commit
    }

    pub fn renewed(self, b: &Board, want: &Want) -> Open {
        let got = self.got.clone();
        Open {
            got,
            ..Self::read(b, &self.at, want, None)
        }
    }

    /// The reading, on a thread of its own: it sends at once, and again every 2 s while `want.live`, until nobody takes it (Close)
    pub fn read(b: &Board, at: &str, want: &Want, pick: Option<String>) -> Open {
        let (send, rx) = channel();
        let live = Arc::new(AtomicBool::new(want.live));
        let (tools, again, mine, flag) = (
            b.tools.clone(),
            b.ctx.clone(),
            want.opens.clone(),
            live.clone(),
        );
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
            want: want.clone(),
            live,
            got: None,
            rx,
        }
    }

    /// The log `log` of what `want` opens, shown under the card `at`, with no thread behind it
    pub fn shown(at: &str, want: Want, log: CheckLog) -> Open {
        Open {
            at: at.into(),
            want,
            live: Arc::new(AtomicBool::new(false)),
            got: Some(Some(log)),
            rx: channel().1,
        }
    }

    /// The stage's log, when it is the one opened under the card `at`
    pub fn under(ui: &mut Ui, b: &mut Board, at: &str) {
        let Some(open) = b.check.as_mut().filter(|o| o.is_at(at)) else {
            return;
        };
        while let Ok(got) = open.rx.try_recv() {
            open.got = Some(got);
        }
        let live = open.live.load(Ordering::Relaxed);
        let (got, want, word) = (
            open.got.clone(),
            Want {
                live,
                ..open.want.clone()
            },
            open.stage().word(),
        );
        let mut picked = None;
        part(
            ui,
            b,
            false,
            Head::new(
                &format!("{} CHECK LOG", at.to_uppercase()),
                &format!("{word} log"),
            ),
            |ui, b| {
                if live {
                    pill(ui, "live", Tone::Accent, true);
                }
                if let Some(log) = got.clone().flatten().filter(|l| l.steps.len() > 1) {
                    picked = Controls::dropdown(
                        ui,
                        &format!("{word} log step"),
                        &log.step,
                        &log.steps,
                        &[],
                    );
                }
                if Controls::quiet(ui, b, Icon::Close, "Close log", "check", true, vec![]) {
                    b.check = None;
                }
            },
            |ui, b| match &got {
                None => quiet(ui, "loading", TEXT3),
                Some(None) => quiet(ui, "log removed", TEXT3),
                Some(Some(log)) => {
                    let area = body(ui, log, b.selected.as_deref() == Some(KEY));
                    if Wheel::select(ui, b, KEY, area) {
                        Wheel::keep(ui, area); // the log took what it could; the board gets no rest
                    }
                }
            },
        );
        if let Some(step) = picked {
            b.check = Some(Self::read(b, at, &want, Some(step)));
        }
    }
}

/// One line of the log: monospace, as long as it is (the area scrolls sideways), its text selectable
fn line(ui: &mut Ui, words: &str, colour: Color32) {
    let text = RichText::new(words)
        .font(FontId::monospace(SMALL))
        .color(colour);
    ui.add(Label::new(text).extend().selectable(true));
}

/// What failed first (each name, its lines in red), how many earlier lines are not shown, then the last lines, in an area of a
/// bounded height that scrolls both ways (the wheel moves it only while `wheel`: the view is selected); gives the area's rect
pub fn body(ui: &mut Ui, log: &CheckLog, wheel: bool) -> Rect {
    let source = ScrollSource {
        mouse_wheel: wheel,
        ..ScrollSource::default()
    }; // only a selected log takes the wheel
    let area = ScrollArea::both()
        .id_salt("check log")
        .scroll_source(source)
        .max_height(HIGH)
        .auto_shrink([false, true]);
    area.show(ui, |ui| {
        for failure in &log.failed {
            ui.add(
                Label::new(RichText::new(&failure.name).font(semibold(BODY)).color(RED))
                    .extend()
                    .selectable(true),
            );
            failure.lines.iter().for_each(|words| line(ui, words, RED));
        }
        if log.cut > 0 {
            quiet(ui, format!("{} earlier lines not shown", log.cut), TEXT3);
        }
        if log.log.is_empty() && log.failed.is_empty() {
            quiet(ui, "no lines yet", TEXT3);
        }
        log.log.iter().for_each(|words| line(ui, words, TEXT3));
    })
    .inner_rect
}
