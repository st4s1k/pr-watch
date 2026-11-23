// The menu-bar icon: one status item that shows what `prw` says (`Panel`): the glyph with its marks, the count after it and the
// hover. It is made once, with one fixed autosave name, so the menu bar keeps the place you cmd-drag it to after a quit, a
// restart and an update (the maintainer, part 33 of the egui window). The menu bar itself is a `Bar`, so a test hands it a fake
// and the window runs the real one (`macbar.rs`) only on a Mac.
use crate::menuicon::{IconLook, Ink, MenuIcon};
use eframe::egui::Context;
use std::sync::mpsc::{channel, Receiver, Sender};

/// A click on the icon: where it stands on the screen, in physical pixels from the top left (the panel opens under it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// One status item of the menu bar, as the window sets it.
pub trait Item {
    /// The icon's pixels, `side` on a side, straight RGBA; a template is tinted by the menu bar.
    fn set_icon(&self, rgba: Vec<u8>, side: u32, template: bool);
    /// The words after the icon.
    fn set_title(&self, title: &str);
    /// The hover.
    fn set_tooltip(&self, tip: &str);
}

/// The menu bar: it makes a status item under an autosave name, and sends a click on it to `clicks`, waking the window.
pub trait Bar {
    /// The item, none where the system has no menu bar to give.
    fn item(
        &self,
        autosave_name: &str,
        clicks: Sender<Click>,
        wake: Context,
    ) -> Option<Box<dyn Item>>;
}

/// What the icon shows. A new one sets the icon, the title and the hover again; the same one sets nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayShown {
    pub look: IconLook,
    pub ink: Ink,
    pub count: usize,
    pub tip: String,
}

/// The menu-bar icon of the window.
pub struct Tray {
    bar: Box<dyn Bar>,
    item: Option<Box<dyn Item>>,
    tried: bool,
    shown: Option<TrayShown>,
    clicks: Receiver<Click>,
    sender: Sender<Click>,
}

impl Tray {
    /// The name macOS keeps the item's place under, in every version.
    pub const AUTOSAVE_NAME: &'static str = "PRWatchStatusItem";

    pub fn new(bar: Box<dyn Bar>) -> Self {
        let (sender, clicks) = channel();
        Tray {
            bar,
            item: None,
            tried: false,
            shown: None,
            clicks,
            sender,
        }
    }

    /// Makes the item at the first call, and sets it again when `shown` is not what it shows.
    pub fn show(&mut self, ctx: &Context, shown: TrayShown) {
        if !self.tried {
            self.tried = true;
            self.item = self
                .bar
                .item(Self::AUTOSAVE_NAME, self.sender.clone(), ctx.clone());
        }
        let Some(item) = &self.item else {
            return;
        };
        if self.shown.as_ref() == Some(&shown) {
            return;
        }
        if let Ok(rgba) = MenuIcon::rgba(&shown.look, shown.ink, MenuIcon::SIDE) {
            item.set_icon(rgba, MenuIcon::SIDE, MenuIcon::template(&shown.look));
        }
        let title = if shown.count > 0 {
            format!(" {}", shown.count)
        } else {
            String::new()
        };
        item.set_title(&title);
        item.set_tooltip(&shown.tip);
        self.shown = Some(shown);
    }

    /// The last click on the icon since the last call.
    pub fn clicked(&self) -> Option<Click> {
        self.clicks.try_iter().last()
    }
}
