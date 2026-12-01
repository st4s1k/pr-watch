use super::menu::Look;
use num_traits::ToPrimitive;
use tray_icon::Icon;

const SIZE: u32 = 36;
const WINDOW: &[u8] = include_bytes!("../../assets/icons/app-window.svg");
const PAUSE: &[u8] = include_bytes!("../../assets/icons/pause.svg");

pub struct MenuIcon;

impl MenuIcon {
    pub fn of(look: Look) -> Option<Icon> {
        let (svg, alpha) = match look {
            Look::Lit => (WINDOW, 1.0),
            Look::Paused => (PAUSE, 1.0),
            Look::Dim => (WINDOW, 0.4),
        };
        let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default()).ok()?;
        let mut pixmap = resvg::tiny_skia::Pixmap::new(SIZE, SIZE)?;
        let scale = SIZE.to_f32().unwrap_or_default() / tree.size().width();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        let rgba: Vec<u8> = pixmap
            .pixels()
            .iter()
            .flat_map(|px| {
                let faded = (f32::from(px.alpha()) * alpha).to_u8();
                [0, 0, 0, faded.unwrap_or_default()]
            })
            .collect();
        Icon::from_rgba(rgba, SIZE, SIZE).ok()
    }
}
