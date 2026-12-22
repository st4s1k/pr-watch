use crate::expand::ExpandView;
use crate::prw::Prw;
use crate::ticketbody::TicketBody;
use crate::tickets::{TicketRow, Tickets};
use eframe::egui::{containers::Sides, Context, Id, RichText, ScrollArea, Ui};
use prw_ui::controls;
use prw_ui::dialog::Dialog;
use prw_ui::theme;

pub struct ExpandDialog;

impl ExpandDialog {
    pub fn show(
        ctx: &Context,
        slot: &mut Option<ExpandView>,
        tickets: Option<&Tickets>,
        prw: &dyn Prw,
    ) {
        let Some(view) = slot.as_mut() else {
            return;
        };
        let Some(tickets) = tickets else {
            return;
        };
        let Some(row) = tickets.row(&view.key) else {
            *slot = None;
            return;
        };
        view.poll(prw);
        let size = ctx.content_rect().size() * theme::SCREEN_SHARE;
        let modal = Dialog::sized(ctx, Id::unique("prw-expand"), size, |ui| {
            Self::content(ui, view, row)
        });
        if modal.inner || modal.should_close() {
            *slot = None;
            return;
        }
        view.pictures.dialog(ctx);
    }

    fn content(ui: &mut Ui, view: &mut ExpandView, row: &TicketRow) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut closed = false;
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| TicketBody::key_link(ui, row),
            |ui| {
                closed = controls::close_mark(ui, "Close the ticket").clicked();
            },
        );
        ui.separator();
        ScrollArea::vertical()
            .id_salt("expand-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.label(
                    RichText::new(row.title.as_str())
                        .font(theme::semibold(theme::HEADING))
                        .color(t.text),
                );
                TicketBody::status(ui, row, &[]);
                ui.add_space(theme::SECTION_GAP);
                TicketBody { row, view }.show(ui);
            });
        closed
    }
}
