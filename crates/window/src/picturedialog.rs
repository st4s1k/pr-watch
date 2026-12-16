use eframe::egui::{
    self, containers::Sides, Frame, Id, Image, ImageSource, Margin, Modal, RichText, Stroke,
};
use prw_ui::controls;
use prw_ui::theme;
use std::path::Path;

const DRAWN: [&str; 3] = ["png", "jpg", "jpeg"];
const MIN_WIDTH: f32 = 260.0;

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
                    let image = Image::new(open.source.clone())
                        .fit_to_original_size(1.0)
                        .max_size(size)
                        .alt_text(open.name.as_str());
                    let floor = MIN_WIDTH.min(size.x);
                    let width = image
                        .load_for_size(ui.ctx(), size)
                        .ok()
                        .and_then(|poll| poll.size())
                        .map_or(floor, |natural| {
                            image.calc_size(size, Some(natural)).x.clamp(floor, size.x)
                        });
                    ui.set_max_width(width);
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
                            closed = controls::close_mark(ui, "Close the picture").clicked();
                        },
                    );
                    ui.add_space(theme::SMALL_GAP);
                    Frame::new()
                        .stroke(Stroke::new(1.0, t.hair))
                        .show(ui, |ui| {
                            ui.add(image);
                        });
                });
            closed
        });
        if modal.inner || modal.should_close() {
            *slot = None;
        }
    }
}
