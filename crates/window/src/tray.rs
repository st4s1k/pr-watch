// The menu-bar icon: one status item that shows what `prw` says (`Panel`): the glyph with its marks, the count after it and the
// hover. It is made once, with one fixed autosave name, so the menu bar keeps the place you cmd-drag it to after a quit, a
// restart and an update (the maintainer, part 33 of the egui window). The menu bar itself is a `Bar`, so a test hands it a fake
// and the window runs the real one (`macbar.rs`) only on a Mac.
use crate::appmenu::AppMenu;
use crate::menuaction::MenuAction;
use crate::menuicon::{IconLook, Ink, MenuIcon};
use crate::traymenu::{Choice, Entry};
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
    /// The menu a right click opens.
    fn set_menu(&self, entries: &[Entry]);
    fn set_app_menu(&self, menu: &AppMenu);
}

/// Where the menu bar sends what happens to the item, and the window to wake each time.
pub struct Listen {
    /// A left click on the icon.
    pub clicks: Sender<Click>,
    /// A row chosen in the right-click menu.
    pub choices: Sender<Choice>,
    pub menu_actions: Sender<MenuAction>,
    pub wake: Context,
}

/// The menu bar: it makes a status item under an autosave name, and sends a click on it, or a choice of its menu, to `listen`.
pub trait Bar {
    /// The item, none where the system has no menu bar to give.
    fn item(&self, autosave_name: &str, listen: Listen) -> Option<Box<dyn Item>>;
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
    menu: Option<Vec<Entry>>,
    app_menu: Option<AppMenu>,
    clicks: Receiver<Click>,
    choices: Receiver<Choice>,
    menu_actions: Receiver<MenuAction>,
    sender: Sender<Click>,
    chooser: Sender<Choice>,
    action_sender: Sender<MenuAction>,
}

impl Tray {
    /// The name macOS keeps the item's place under, in every version.
    pub const AUTOSAVE_NAME: &'static str = "PRWatchStatusItem";

    pub fn new(bar: Box<dyn Bar>) -> Self {
        let (sender, clicks) = channel();
        let (chooser, choices) = channel();
        let (action_sender, menu_actions) = channel();
        Tray {
            bar,
            item: None,
            tried: false,
            shown: None,
            menu: None,
            app_menu: None,
            clicks,
            choices,
            menu_actions,
            sender,
            chooser,
            action_sender,
        }
    }

    /// Makes the item at the first call, and sets it again when `shown` is not what it shows.
    pub fn show(&mut self, ctx: &Context, shown: TrayShown) {
        if !self.tried {
            self.tried = true;
            self.item = self.bar.item(
                Self::AUTOSAVE_NAME,
                Listen {
                    clicks: self.sender.clone(),
                    choices: self.chooser.clone(),
                    menu_actions: self.action_sender.clone(),
                    wake: ctx.clone(),
                },
            );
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

    /// Sets the right-click menu when it is not the one set.
    pub fn set_menu(&mut self, entries: Vec<Entry>) {
        let Some(item) = &self.item else {
            return;
        };
        if self.menu.as_ref() != Some(&entries) {
            item.set_menu(&entries);
            self.menu = Some(entries);
        }
    }

    pub fn set_app_menu(&mut self, menu: AppMenu) {
        let Some(item) = &self.item else {
            return;
        };
        if self.app_menu.as_ref() != Some(&menu) {
            item.set_app_menu(&menu);
            self.app_menu = Some(menu);
        }
    }

    /// The last click on the icon since the last call.
    pub fn clicked(&self) -> Option<Click> {
        self.clicks.try_iter().last()
    }

    /// The rows chosen in the right-click menu since the last call, in order.
    pub fn chosen(&self) -> Vec<Choice> {
        self.choices.try_iter().collect()
    }

    pub fn menu_actions(&self) -> Vec<MenuAction> {
        self.menu_actions.try_iter().collect()
    }

    /// The icon goes out of the menu bar for good (Quit), and is not made again.
    pub fn remove(&mut self) {
        self.tried = true;
        self.item = None;
    }
}
