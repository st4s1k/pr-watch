use eframe::egui::{IconData, ViewportBuilder};

const PNG: &[u8] = include_bytes!("../assets/devboard-icon.png");

pub struct Window;

impl Window {
    pub fn icon() -> IconData {
        let Ok(pic) = image::load_from_memory_with_format(PNG, image::ImageFormat::Png) else {
            return IconData::default();
        };
        let pic = pic.into_rgba8();
        let (width, height) = pic.dimensions();
        IconData {
            rgba: pic.into_raw(),
            width,
            height,
        }
    }

    pub fn viewport() -> ViewportBuilder {
        ViewportBuilder::default()
            .with_title("pr-watch dev")
            .with_inner_size([1100.0, 900.0])
            .with_icon(Self::icon())
    }
}
