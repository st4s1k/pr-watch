use super::pixels;
use eframe::egui::{Rangef, Rect};
use image::RgbaImage;
use std::ops::Range;

#[derive(Debug, PartialEq)]
pub struct Cutout {
    pub across: Range<u32>,
    pub down: Range<u32>,
}

impl Cutout {
    pub fn of(part: Rect, ppp: f32, picture: &RgbaImage) -> Option<Cutout> {
        Some(Cutout {
            across: Self::along(part.x_range(), ppp, picture.width())?,
            down: Self::along(part.y_range(), ppp, picture.height())?,
        })
    }

    fn along(part: Rangef, ppp: f32, length: u32) -> Option<Range<u32>> {
        let start = pixels(part.min * ppp);
        let end = start.saturating_add(pixels(part.span() * ppp)).min(length);
        (part.max > 0.0 && start < end).then_some(start..end)
    }

    pub fn image(part: Rect, ppp: f32, picture: &RgbaImage) -> Option<RgbaImage> {
        let Cutout { across, down } = Self::of(part, ppp, picture)?;
        let (wide, high) = (across.end - across.start, down.end - down.start);
        let cut = image::imageops::crop_imm(picture, across.start, down.start, wide, high);
        Some(cut.to_image())
    }
}
