// The devboard's window: its title, size and icon (the maintainer's pick, 2026-10-30: variant B, the PR mark with an
// amber "</>" badge on a violet squircle). The icon is the 128 px picture, read into RGBA for the Dock and Cmd+Tab.
use eframe::egui::{IconData, ViewportBuilder};

const PNG: &[u8] = include_bytes!("../assets/devboard-icon.png");

/// The window's own values: its icon and its viewport
pub struct Window;

impl Window {
    pub fn icon() -> IconData {
        let pic = image::load_from_memory_with_format(PNG, image::ImageFormat::Png)
            .expect("the icon picture is a PNG")
            .into_rgba8();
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
