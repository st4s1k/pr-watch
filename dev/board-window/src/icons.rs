// The board's icons: Lucide's (assets/icons, ISC), drawn white so each takes the colour of the words beside it.
// egui_extras' SVG loader draws them (board.rs installs it), at the size they are shown, so they stay sharp.
use eframe::egui::{include_image, vec2, Image, ImageSource};
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Pause,
    Play,
    Stop,
    Session,
    Close,
    Plus,
    Minus,
    Left,
    Right,
    Check,
    AllSeen,
    Log,
    CleanUp,
    Vip,
    Unvip,
    Park,
    Unpark,
    SortUp,
    SortDown,
    Fine,
    Alert,
    Release,
    Commit,
    Pending,
    Failed,
    Restart,
    Up,
    Down,
    // a lane's own mark (lanehead.rs)
    AppWindow,
    Bug,
    Flask,
    Wrench,
    Cog,
    SwatchBook,
}

impl Icon {
    pub fn source(self) -> ImageSource<'static> {
        match self {
            Icon::Pause => include_image!("../assets/icons/pause.svg"),
            Icon::Play => include_image!("../assets/icons/play.svg"),
            Icon::Stop => include_image!("../assets/icons/square.svg"),
            Icon::Session => include_image!("../assets/icons/terminal.svg"),
            Icon::Close => include_image!("../assets/icons/x.svg"),
            Icon::Plus => include_image!("../assets/icons/plus.svg"),
            Icon::Minus => include_image!("../assets/icons/minus.svg"),
            Icon::Left => include_image!("../assets/icons/chevron-left.svg"),
            Icon::Right => include_image!("../assets/icons/chevron-right.svg"),
            Icon::Check => include_image!("../assets/icons/check.svg"),
            Icon::AllSeen => include_image!("../assets/icons/check-check.svg"),
            Icon::Log => include_image!("../assets/icons/scroll-text.svg"),
            Icon::CleanUp => include_image!("../assets/icons/eraser.svg"),
            Icon::Vip => include_image!("../assets/icons/star.svg"),
            Icon::Unvip => include_image!("../assets/icons/star-off.svg"),
            Icon::Park => include_image!("../assets/icons/circle-parking.svg"),
            Icon::Unpark => include_image!("../assets/icons/undo-2.svg"),
            Icon::SortUp => include_image!("../assets/icons/arrow-up.svg"),
            Icon::SortDown => include_image!("../assets/icons/arrow-down.svg"),
            Icon::Fine => include_image!("../assets/icons/circle-check.svg"),
            Icon::Alert => include_image!("../assets/icons/triangle-alert.svg"),
            Icon::Release => include_image!("../assets/icons/tag.svg"),
            Icon::Commit => include_image!("../assets/icons/git-commit-horizontal.svg"),
            Icon::Pending => include_image!("../assets/icons/circle-dashed.svg"),
            Icon::Failed => include_image!("../assets/icons/circle-alert.svg"),
            Icon::Restart => include_image!("../assets/icons/rotate-cw.svg"),
            Icon::Up | Icon::Down => include_image!("../assets/icons/chevron-right.svg"), // turned by image()
            Icon::AppWindow => include_image!("../assets/icons/app-window.svg"),
            Icon::Bug => include_image!("../assets/icons/bug.svg"),
            Icon::Flask => include_image!("../assets/icons/flask-conical.svg"),
            Icon::Wrench => include_image!("../assets/icons/wrench.svg"),
            Icon::Cog => include_image!("../assets/icons/cog.svg"),
            Icon::SwatchBook => include_image!("../assets/icons/swatch-book.svg"),
        }
    }

    /// The icon as an image `size` points square, in `colour`
    pub fn image(self, size: f32, colour: eframe::egui::Color32) -> Image<'static> {
        let image = Image::new(self.source())
            .fit_to_exact_size(eframe::egui::vec2(size, size))
            .tint(colour);
        match self {
            Icon::Up => image.rotate(-FRAC_PI_2, vec2(0.5, 0.5)),
            Icon::Down => image.rotate(FRAC_PI_2, vec2(0.5, 0.5)),
            _ => image,
        }
    }
}
