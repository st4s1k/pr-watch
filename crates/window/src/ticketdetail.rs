use crate::chatstate::ChatUse;
use crate::prw::CardAction;
use crate::rowactions::{RowAction, Show};
use crate::ticketbody::TicketBody;
use crate::ticketlist::TicketsState;
use crate::tickets::TicketRow;
use crate::ticketsteps::TicketSteps;
use eframe::egui::{containers::Sides, Frame, Margin, RichText, ScrollArea, Ui};
use prw_ui::chatbutton::ChatButton;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets::{self, selectable};

pub const NONE_PICKED: &str = "Pick a ticket in My tickets";

pub struct TicketDetail<'a> {
    pub tickets: &'a mut TicketsState,
    pub show: &'a mut Option<Show>,
    pub pressed: &'a mut Option<CardAction>,
}

impl TicketDetail<'_> {
    pub fn ui(&mut self, ui: &mut Ui) {
        let TicketsState {
            answer,
            picked,
            chats,
            shown,
            ..
        } = &mut *self.tickets;
        let row = answer
            .as_ref()
            .zip(picked.as_deref())
            .and_then(|(answer, key)| answer.row(key));
        let Some(row) = row else {
            let t = theme::tokens(ui.ctx());
            ui.add_space(theme::WIDE_GAP);
            ui.vertical_centered(|ui| ui.label(RichText::new(NONE_PICKED).color(t.muted)));
            return;
        };
        let unread = chats.unread(&row.key);
        let version = answer
            .as_ref()
            .map(|answer| row.version_in(&answer.versions).to_string())
            .unwrap_or_default();
        let show = &mut *self.show;
        let pressed = &mut *self.pressed;
        ScrollArea::vertical()
            .id_salt("ticket-detail-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::DETAIL_PAD_Y))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width());
                        Self::head(ui, row, unread, show);
                        if let Some(steps) = &row.steps {
                            ui.add_space(theme::SECTION_GAP);
                            if let Some(press) = (TicketSteps { steps }).ui(ui) {
                                *pressed = Some(CardAction::Ticket {
                                    key: row.key.clone(),
                                    version: version.clone(),
                                    press,
                                });
                            }
                        }
                        if let Some(view) = shown.as_mut().filter(|view| view.key == row.key) {
                            ui.add_space(theme::SECTION_GAP);
                            TicketBody { row, view }.show(ui);
                        }
                    });
            });
    }

    fn head(ui: &mut Ui, row: &TicketRow, unread: bool, show: &mut Option<Show>) {
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                TicketBody::key_link(ui, row);
                if let Some(pr) = row.steps.as_ref().and_then(|steps| steps.pr.as_ref()) {
                    controls::web_link(ui, &pr.text, &pr.url);
                }
                ui.add(selectable(
                    RichText::new(row.title.as_str()).font(theme::semibold(theme::TITLE)),
                ));
            },
            |ui| {
                if widgets::icon_button(ui, Icon::Expand, "Expand ticket", false).clicked() {
                    *show = Some(Show::Expand(row.key.clone()));
                }
            },
        );
        ui.add_space(theme::TIGHT_GAP);
        TicketBody::status(ui, row);
        ui.add_space(theme::TIGHT_GAP);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            if row.map
                && prw_ui::widgets::tooltip(
                    RowAction::chip(ui, "Stages"),
                    "Where this ticket is: its steps, Reading to Done",
                )
                .clicked()
            {
                *show = Some(Show::Stages(row.key.clone()));
            }
            let chat = ChatButton {
                about: &row.key,
                words: true,
                unread,
            };
            if chat.show(ui).clicked() {
                *show = Some(Show::Chat(ChatUse::ticket(&row.key)));
            }
        });
    }
}
