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

const EVERY: Duration = Duration::from_secs(2);
const KEY: &str = "CHECK LOG";
const HIGH: f32 = 264.0;

#[derive(Clone)]
enum Got {
    Pending,
    Empty,
    Ready(CheckLog),
}

pub struct Open {
    at: String,
    want: Want,
    live: Arc<AtomicBool>,
    got: Got,
    rx: Receiver<Option<CheckLog>>,
}

impl Open {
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

    #[must_use]
    pub fn renewed(self, b: &Board, want: &Want) -> Open {
        let got = self.got.clone();
        Open {
            got,
            ..Self::read(b, &self.at, want, None)
        }
    }

    pub fn read(b: &Board, at: &str, want: &Want, pick: Option<String>) -> Open {
        let (send, rx) = channel();
        let live = Arc::new(AtomicBool::new(want.live));
        let (tools, again, mine, flag) = (
            b.tools.clone(),
            Arc::clone(&b.ctx),
            want.opens.clone(),
            Arc::clone(&live),
        );
        std::thread::spawn(move || loop {
            let got = tools
                .as_deref()
                .and_then(|t| checklog::read(t, &mine, pick.as_deref()));
            if send.send(got).is_err() {
                return;
            }
            if let Some(ctx) = again
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .as_ref()
            {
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
            got: Got::Pending,
            rx,
        }
    }

    pub fn shown(at: &str, want: Want, log: CheckLog) -> Open {
        Open {
            at: at.into(),
            want,
            live: Arc::new(AtomicBool::new(false)),
            got: Got::Ready(log),
            rx: channel().1,
        }
    }

    pub fn under(ui: &mut Ui, b: &mut Board, at: &str) {
        let Some(open) = b.check.as_mut().filter(|o| o.is_at(at)) else {
            return;
        };
        while let Ok(got) = open.rx.try_recv() {
            open.got = match got {
                Some(log) => Got::Ready(log),
                None => Got::Empty,
            };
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
            &Head::new(
                &format!("{} CHECK LOG", at.to_uppercase()),
                &format!("{word} log"),
            ),
            |ui, b| {
                if live {
                    pill(ui, "live", Tone::Accent, true);
                }
                if let Got::Ready(log) = &got {
                    if log.steps.len() > 1 {
                        picked = Controls::dropdown(
                            ui,
                            &format!("{word} log step"),
                            &log.step,
                            &log.steps,
                            &[],
                        );
                    }
                }
                if Controls::quiet(ui, b, Icon::Close, "Close log", "check", true, vec![]) {
                    b.check = None;
                }
            },
            |ui, b| match &got {
                Got::Pending => quiet(ui, "loading", TEXT3),
                Got::Empty => quiet(ui, "log removed", TEXT3),
                Got::Ready(log) => {
                    let area = body(ui, log, b.selected.as_deref() == Some(KEY));
                    if Wheel::select(ui, b, KEY, area) {
                        Wheel::keep(ui, area);
                    }
                }
            },
        );
        if let Some(step) = picked {
            b.check = Some(Self::read(b, at, &want, Some(step)));
        }
    }
}

fn line(ui: &mut Ui, words: &str, colour: Color32) {
    let text = RichText::new(words)
        .font(FontId::monospace(SMALL))
        .color(colour);
    ui.add(Label::new(text).extend().selectable(true));
}

pub fn body(ui: &mut Ui, log: &CheckLog, wheel: bool) -> Rect {
    let source = ScrollSource {
        mouse_wheel: wheel,
        ..ScrollSource::default()
    };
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
