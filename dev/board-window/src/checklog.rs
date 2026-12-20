use crate::cards::{part, Head};
use crate::controls::Controls;
use crate::live::{self, Latest};
use crate::parts::{self, pill, quiet};
use crate::reader::checklog::{self, CheckLog};
use crate::reader::stagelog::Want;
use crate::reader::stages::StageName;
use crate::Board;
use eframe::egui::{FontId, Label, RichText, Ui};
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, semibold, Tone, BODY, SMALL};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(2);
const KEY: &str = "Check log";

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
    rx: Latest<Option<CheckLog>>,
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
        let (send, rx) = live::latest();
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
            if send.put(got).is_err() {
                return;
            }
            if let Some(ctx) = again.get() {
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
            rx: live::latest().1,
        }
    }

    pub fn under(ui: &mut Ui, b: &mut Board, at: &str) {
        let Some(open) = b.check.as_mut().filter(|o| o.is_at(at)) else {
            return;
        };
        if let Some(got) = open.rx.try_take() {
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
        let t = theme::tokens(ui.ctx());
        let mut picked = None;
        let mut actions_w = Controls::quiet_w();
        if live {
            actions_w = SplitRow::sum_w(
                ui,
                &[
                    prw_ui::parts::pill_width_busy(ui.ctx(), "live", true),
                    actions_w,
                ],
            );
        }
        if let Got::Ready(log) = &got {
            if log.steps.len() > 1 {
                actions_w = SplitRow::sum_w(
                    ui,
                    &[
                        if live {
                            prw_ui::parts::pill_width_busy(ui.ctx(), "live", true)
                        } else {
                            0.0
                        },
                        Controls::dropdown_w(ui, &log.step),
                        Controls::quiet_w(),
                    ],
                );
            }
        }
        part(
            ui,
            b,
            false,
            &Head::new(
                &format!("{} CHECK LOG", at.to_uppercase()),
                &format!("{word} log"),
            )
            .actions_width(actions_w),
            |ui, b| {
                if live {
                    pill(ui, "live", Tone::Blue, true);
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
                if Controls::quiet(ui, b, Icon::Cross, "Close log", "check", true, vec![]) {
                    b.check = None;
                }
            },
            |ui, b| match &got {
                Got::Pending => quiet(ui, "loading", t.faint),
                Got::Empty => quiet(ui, "log removed", t.faint),
                Got::Ready(log) => body(ui, b, log, live),
            },
        );
        if let Some(step) = picked {
            b.check = Some(Self::read(b, at, &want, Some(step)));
        }
    }
}

pub fn body(ui: &mut Ui, b: &mut Board, log: &CheckLog, live: bool) {
    let t = theme::tokens(ui.ctx());
    for failure in &log.failed {
        ui.add(
            Label::new(
                RichText::new(&failure.name)
                    .font(semibold(BODY))
                    .color(t.red),
            )
            .wrap()
            .selectable(true),
        );
        for words in &failure.lines {
            let text = RichText::new(words)
                .font(FontId::monospace(SMALL))
                .color(t.red);
            ui.add(Label::new(text).wrap().selectable(true));
        }
    }
    if log.log.is_empty() && log.failed.is_empty() {
        quiet(ui, "no lines yet", t.faint);
    }
    parts::log_box(ui, b, KEY, &log.log, live);
}
