// The menu bar icon's three pictures, drawn from the board's own SVGs: lit (the window), paused (the pause bars) and dim (the
// window at 40 %). Template images: macOS colours them for a light or dark bar.
use super::menu::Look;
use tray_icon::Icon;

const SIZE: u32 = 36;
const WINDOW: &[u8] = include_bytes!("../../assets/icons/app-window.svg");
const PAUSE: &[u8] = include_bytes!("../../assets/icons/pause.svg");

/// The menu bar icon
pub struct MenuIcon;

impl MenuIcon {
    /// The icon for a look
    pub fn of(look: Look) -> Option<Icon> {
        let (svg, alpha) = match look {
            Look::Lit => (WINDOW, 1.0),
            Look::Paused => (PAUSE, 1.0),
            Look::Dim => (WINDOW, 0.4),
        };
        let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default()).ok()?;
        let mut pixmap = resvg::tiny_skia::Pixmap::new(SIZE, SIZE)?;
        let scale = SIZE as f32 / tree.size().width();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        // a template uses only the shape: black, with the alpha
        let rgba: Vec<u8> = pixmap
            .pixels()
            .iter()
            .flat_map(|px| [0, 0, 0, (px.alpha() as f32 * alpha) as u8])
            .collect();
        Icon::from_rgba(rgba, SIZE, SIZE).ok()
    }
}
