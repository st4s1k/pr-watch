use crate::icon::AppIcon;
use crate::phone::{PhoneAnswer, PhoneState};
use eframe::egui::{self, ColorImage, Context, Id, RichText, TextureHandle, TextureOptions, Ui};
use num_traits::ToPrimitive;
use prw_ui::theme;
use prw_ui::widgets;

const QR_SIDE: f32 = 160.0;

pub struct PhoneSection<'a> {
    pub state: &'a PhoneState,
}

impl PhoneSection<'_> {
    pub fn ui(&self, ui: &mut Ui) -> Option<bool> {
        let t = theme::tokens(ui.ctx());
        let Some(phone) = self.state.feed.answer.as_ref() else {
            if let Some(why) = &self.state.feed.failed {
                ui.label(RichText::new(why.as_str()).color(t.red));
            }
            return None;
        };
        let mut pressed = None;
        ui.horizontal(|ui| {
            let mut on = phone.on;
            let words = if phone.on { "On" } else { "Off" };
            ui.label(RichText::new(words).color(t.text));
            ui.add_enabled_ui(!self.state.is_switching(), |ui| {
                if widgets::switch(ui, &mut on, "Open on your phone").changed() {
                    pressed = Some(on);
                }
            });
        });
        if !phone.url.is_empty() {
            Self::address(ui, phone);
        }
        for line in &phone.lines {
            ui.add_space(theme::ROW_GAP);
            let colour = if line.level == "bad" {
                t.red
            } else if line.level == "warn" {
                t.amber
            } else {
                t.muted
            };
            ui.label(RichText::new(line.text.as_str()).color(colour));
        }
        if let Some(why) = self.state.refused() {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(why).color(t.red));
        }
        pressed
    }

    fn address(ui: &mut Ui, phone: &PhoneAnswer) {
        ui.add_space(theme::ROW_GAP);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Label::new(RichText::new(phone.url.as_str()).monospace()).selectable(true),
            );
            if widgets::link(ui, "Copy", false).clicked() {
                ui.ctx().copy_text(phone.url.clone());
            }
        });
        if let Some(texture) = Self::qr(ui.ctx(), phone) {
            ui.add_space(theme::ROW_GAP);
            ui.add(
                egui::Image::new(&texture)
                    .fit_to_exact_size(egui::vec2(QR_SIDE, QR_SIDE))
                    .alt_text("QR code of the address"),
            );
        }
    }

    fn qr(ctx: &Context, phone: &PhoneAnswer) -> Option<TextureHandle> {
        if phone.qr.is_empty() {
            return None;
        }
        let id = Id::unique(("phone qr", phone.url.as_str()));
        if let Some(kept) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
            return Some(kept);
        }
        let side = (QR_SIDE * 2.0).to_u32().unwrap_or_default();
        let rgba = AppIcon::render_rgba(&phone.qr, side).ok()?;
        let image = ColorImage::from_rgba_unmultiplied([side as usize; 2], &rgba);
        let texture = ctx.load_texture("phone-qr", image, TextureOptions::NEAREST);
        ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
        Some(texture)
    }
}
