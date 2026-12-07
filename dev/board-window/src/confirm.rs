use crate::controls::Kind;
use crate::run::Cmd;
use crate::theme::ICON_BOX;
use crate::Board;
use eframe::egui::{self, Ui};
use prw_ui::icons::Icon;
use prw_ui::question::{self, Answer, Question};
use prw_ui::theme::DEVBOARD;

#[derive(Clone)]
pub struct Ask {
    pub title: String,
    pub lines: Vec<String>,
    pub words: String,
    pub icon: Icon,
    pub cmd: Cmd,
    fresh: bool,
}

impl Ask {
    pub fn new(title: &str, lines: Vec<String>, words: &str, icon: Icon, cmd: Cmd) -> Self {
        Self {
            title: title.into(),
            lines,
            words: words.into(),
            icon,
            cmd,
            fresh: true,
        }
    }
}

fn slot() -> egui::Id {
    egui::Id::unique("board-window-ask")
}

fn want_slot() -> egui::Id {
    egui::Id::unique("board-window-want-stop-now")
}

pub fn want_stop_now(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(want_slot(), true));
    ctx.request_repaint();
}

pub fn take_stop_now(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(want_slot()))
        .unwrap_or(false)
}

pub fn ask(ctx: &egui::Context, question: Ask) {
    ctx.data_mut(|d| d.insert_temp(slot(), question));
    ctx.request_repaint();
}

pub fn show(ui: &mut Ui, b: &mut Board) {
    show_ctx(ui.ctx(), b);
}

pub fn show_ctx(ctx: &egui::Context, b: &mut Board) {
    crate::pausewhy::show_ctx(ctx, b);
    if !b.read.is_null() && take_stop_now(ctx) {
        ask(
            ctx,
            crate::runners::stop_now(b, crate::run::cmd(&["stop-all", "now"])),
        );
    }
    let Some(mut asked) = ctx.data(|d| d.get_temp::<Ask>(slot())) else {
        return;
    };
    let icon = asked
        .icon
        .image(ICON_BOX)
        .tint(Kind::Danger.colour(&DEVBOARD));
    let question = Question {
        title: &asked.title,
        lines: &asked.lines,
        words: &asked.words,
        icon: Some(icon),
    };
    let answer = question::show(ctx, question, asked.fresh);
    if answer == Answer::Yes {
        b.press(asked.words.clone(), asked.cmd.clone());
    }
    if answer != Answer::Waiting {
        ctx.data_mut(|d| d.remove::<Ask>(slot()));
    } else if asked.fresh {
        asked.fresh = false;
        ctx.data_mut(|d| d.insert_temp(slot(), asked));
    }
}
