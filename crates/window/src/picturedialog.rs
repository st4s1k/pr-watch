use eframe::egui::{
    self, containers::Sides, Frame, Id, Image, ImageSource, Margin, Modal, RichText,
};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;
use std::path::Path;

const DRAWN: [&str; 3] = ["png", "jpg", "jpeg"];

#[derive(Clone, Debug)]
pub struct PictureDialog {
    pub name: String,
    pub source: ImageSource<'static>,
}

impl PictureDialog {
    pub fn draws(name: &str) -> bool {
        Path::new(name)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| DRAWN.iter().any(|kind| kind.eq_ignore_ascii_case(ext)))
    }

    pub fn show(ctx: &egui::Context, slot: &mut Option<PictureDialog>) {
        let Some(open) = slot.as_ref() else {
            return;
        };
        let size = ctx.content_rect().size() * theme::SCREEN_SHARE;
        let modal = Modal::new(Id::unique("prw-chat-picture")).show(ctx, |ui| {
            let t = theme::tokens(ui.ctx());
            let mut closed = false;
            Frame::new()
                .inner_margin(Margin::same(theme::KIT_CARD_PAD))
                .show(ui, |ui| {
                    ui.set_max_width(size.x);
                    Sides::new().shrink_left().truncate().show(
                        ui,
                        |ui| {
                            ui.label(
                                RichText::new(open.name.as_str())
                                    .font(theme::semibold(theme::TITLE))
                                    .color(t.text),
                            );
                        },
                        |ui| {
                            closed =
                                widgets::icon_button(ui, Icon::Cross, "Close the picture", false)
                                    .clicked();
                        },
                    );
                    ui.add(
                        Image::new(open.source.clone())
                            .max_size(size)
                            .alt_text(open.name.as_str()),
                    );
                });
            closed
        });
        if modal.inner || modal.should_close() {
            *slot = None;
        }
    }
}
