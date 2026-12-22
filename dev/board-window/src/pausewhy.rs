use crate::run::Cmd;
use crate::Board;
use eframe::egui::{vec2, Context, Id, Key, Modal, RichText, TextEdit, Ui};
use prw_ui::question::framed;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, semibold, ASK_WIDTH, CONTROL_HIGH, HEADING, ROW_GAP, SECTION_GAP};

pub const PRESETS: [&str; 2] = ["usage", "a restart on new code"];

#[derive(Clone)]
pub struct Ask {
    pub title: String,
    pub what: String,
    pub cmd: Cmd,
    other: String,
    fresh: bool,
}

impl Ask {
    pub fn new(title: &str, what: &str, cmd: Cmd) -> Self {
        Self {
            title: title.into(),
            what: what.into(),
            cmd,
            other: String::new(),
            fresh: true,
        }
    }
}

fn slot() -> Id {
    Id::unique("board-window-pause-why")
}

pub fn ask(ctx: &Context, question: Ask) {
    ctx.data_mut(|d| d.insert_temp(slot(), question));
    ctx.request_repaint();
}

fn with_reason(mut cmd: Cmd, why: &str) -> Cmd {
    let why = why.trim();
    if !why.is_empty() {
        for call in &mut cmd {
            call.push(why.to_string());
        }
    }
    cmd
}

enum Choice {
    Waiting,
    Pick(String),
    Cancel,
}

fn body(ui: &mut Ui, asked: &mut Ask) -> Choice {
    let t = theme::tokens(ui.ctx());
    ui.set_max_width(ASK_WIDTH);
    ui.label(
        RichText::new(&asked.title)
            .font(semibold(HEADING))
            .color(t.text),
    );
    ui.add_space(ROW_GAP);
    framed(ui);
    for preset in PRESETS {
        let button = prw_ui::controls::button(RichText::new(preset).color(t.text))
            .min_size(vec2(ASK_WIDTH, CONTROL_HIGH));
        if ui.add(button).clicked() {
            return Choice::Pick(preset.to_string());
        }
    }
    ui.add_space(ROW_GAP);
    let mut picked = None;
    ui.horizontal(|ui| {
        let save_w = SplitRow::button_w(ui, "Save", false).max(CONTROL_HIGH);
        let field_w = ASK_WIDTH - save_w - ui.spacing().item_spacing.x;
        let field = TextEdit::singleline(&mut asked.other).hint_text("Other");
        let input = ui.add(field.desired_width(field_w));
        if asked.fresh {
            input.request_focus();
        }
        let ready = !asked.other.trim().is_empty();
        let save = ui.add_enabled(
            ready,
            prw_ui::controls::button("Save").min_size(vec2(CONTROL_HIGH, CONTROL_HIGH)),
        );
        let enter = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if ready && (save.clicked() || enter) {
            picked = Some(asked.other.trim().to_string());
        }
    });
    if let Some(why) = picked {
        return Choice::Pick(why);
    }
    ui.add_space(SECTION_GAP);
    if ui
        .add(prw_ui::controls::button("Cancel").min_size(vec2(CONTROL_HIGH, CONTROL_HIGH)))
        .clicked()
    {
        return Choice::Cancel;
    }
    Choice::Waiting
}

pub fn show_ctx(ctx: &Context, b: &mut Board) {
    let Some(mut asked) = ctx.data(|d| d.get_temp::<Ask>(slot())) else {
        return;
    };
    let modal =
        Modal::new(Id::unique("board-window-pause-why-modal")).show(ctx, |ui| body(ui, &mut asked));
    match modal.inner {
        Choice::Pick(why) => {
            ctx.data_mut(|d| d.remove::<Ask>(slot()));
            b.press(asked.what, with_reason(asked.cmd, &why));
        }
        Choice::Cancel => {
            ctx.data_mut(|d| d.remove::<Ask>(slot()));
        }
        Choice::Waiting if modal.should_close() => {
            ctx.data_mut(|d| d.remove::<Ask>(slot()));
        }
        Choice::Waiting => {
            asked.fresh = false;
            ctx.data_mut(|d| d.insert_temp(slot(), asked));
        }
    }
}
