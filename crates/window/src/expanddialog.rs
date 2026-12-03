use crate::expand::ExpandView;
use crate::ticketbody::TicketBody;
use crate::tickets::{TicketRow, Tickets};
use eframe::egui::{
    containers::Sides, Context, Frame, Id, Margin, Modal, RichText, ScrollArea, Ui, Vec2,
};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;

pub struct ExpandDialog;

impl ExpandDialog {
    pub fn show(ctx: &Context, slot: &mut Option<ExpandView>, tickets: Option<&Tickets>) {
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
        view.poll();
        let size = ctx.content_rect().size() * theme::SCREEN_SHARE;
        let modal =
            Modal::new(Id::unique("prw-expand")).show(ctx, |ui| Self::body(ui, view, row, size));
        if modal.inner || modal.should_close() {
            *slot = None;
        }
    }

    fn body(ui: &mut Ui, view: &mut ExpandView, row: &TicketRow, size: Vec2) -> bool {
        let margin = f32::from(theme::KIT_CARD_PAD);
        Frame::new()
            .inner_margin(Margin::same(theme::KIT_CARD_PAD))
            .show(ui, |ui| {
                ui.set_width(size.x - 2.0 * margin);
                ui.set_height(size.y - 2.0 * margin);
                Self::content(ui, view, row)
            })
            .inner
    }

    fn content(ui: &mut Ui, view: &mut ExpandView, row: &TicketRow) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut closed = false;
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| TicketBody::key_link(ui, row),
            |ui| {
                closed = widgets::icon_button(ui, Icon::Cross, "Close the ticket", false).clicked();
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
                TicketBody::status(ui, row);
                ui.add_space(theme::SECTION_GAP);
                TicketBody { row, view }.show(ui);
            });
        closed
    }
}
