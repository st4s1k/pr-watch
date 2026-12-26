use crate::appmenu::AppMenu;
use crate::menuaction::MenuAction;
use crate::menuicon::{IconLook, Ink, MenuIcon};
use crate::traymenu::{Choice, Entry};
use eframe::egui::Context;
use num_traits::ToPrimitive;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayFrame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

impl DisplayFrame {
    pub fn from_logical(x: f64, y: f64, width: f64, height: f64, scale: f64) -> DisplayFrame {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        DisplayFrame {
            x: (x * scale).to_f32().unwrap_or_default(),
            y: (y * scale).to_f32().unwrap_or_default(),
            width: (width * scale).to_f32().unwrap_or_default(),
            height: (height * scale).to_f32().unwrap_or_default(),
            scale: scale.to_f32().unwrap_or(1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub display: Option<DisplayFrame>,
}

impl Click {
    pub fn physical(
        x: f64,
        y: f64,
        width: u32,
        height: u32,
        display: Option<DisplayFrame>,
    ) -> Click {
        Click {
            x: x.to_f32().unwrap_or_default(),
            y: y.to_f32().unwrap_or_default(),
            width: width.to_f32().unwrap_or_default(),
            height: height.to_f32().unwrap_or_default(),
            display,
        }
    }
}

pub trait Item {
    fn set_icon(&self, rgba: Vec<u8>, side: u32, template: bool);
    fn set_title(&self, title: &str);
    fn set_tooltip(&self, tip: &str);
    fn set_menu(&self, entries: &[Entry]);
    fn set_app_menu(&self, menu: &AppMenu);
    fn set_highlighted(&self, highlighted: bool);
    fn window_number(&self) -> Option<isize> {
        None
    }
}

pub struct Listen {
    pub clicks: SyncSender<Click>,
    pub choices: SyncSender<Choice>,
    pub menu_actions: SyncSender<MenuAction>,
    pub wake: Context,
}

pub trait Bar {
    fn item(&self, autosave_name: &str, listen: Listen) -> Option<Box<dyn Item>>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrayShown {
    pub look: IconLook,
    pub ink: Ink,
    pub count: usize,
    pub tip: String,
}

pub struct Tray {
    bar: Box<dyn Bar>,
    item: Option<Box<dyn Item>>,
    tried: bool,
    shown: Option<TrayShown>,
    menu: Option<Vec<Entry>>,
    app_menu: Option<AppMenu>,
    highlighted: Option<bool>,
    clicks: Receiver<Click>,
    choices: Receiver<Choice>,
    menu_actions: Receiver<MenuAction>,
    sender: SyncSender<Click>,
    chooser: SyncSender<Choice>,
    action_sender: SyncSender<MenuAction>,
}

impl Tray {
    #[cfg(feature = "dev")]
    pub const AUTOSAVE_NAME: &'static str = "PRWatchDevStatusItem";
    #[cfg(not(feature = "dev"))]
    pub const AUTOSAVE_NAME: &'static str = "PRWatchStatusItem";

    pub fn new(bar: Box<dyn Bar>) -> Self {
        let (sender, clicks) = sync_channel(64);
        let (chooser, choices) = sync_channel(64);
        let (action_sender, menu_actions) = sync_channel(64);
        Tray {
            bar,
            item: None,
            tried: false,
            shown: None,
            menu: None,
            app_menu: None,
            highlighted: None,
            clicks,
            choices,
            menu_actions,
            sender,
            chooser,
            action_sender,
        }
    }

    pub fn prepare(&mut self, ctx: &Context) {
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
    }

    pub fn show(&mut self, ctx: &Context, shown: TrayShown) {
        self.prepare(ctx);
        let Some(item) = &self.item else {
            return;
        };
        if self.shown.as_ref() == Some(&shown) {
            return;
        }
        let prev = self.shown.as_ref();
        if prev.is_none_or(|p| p.look != shown.look || p.ink != shown.ink) {
            if let Ok(rgba) = MenuIcon::rgba(&shown.look, shown.ink, MenuIcon::SIDE) {
                item.set_icon(rgba, MenuIcon::SIDE, MenuIcon::template(&shown.look));
            }
        }
        if prev.is_none_or(|p| p.count != shown.count) {
            let title = if shown.count > 0 {
                format!(" {}", shown.count)
            } else {
                String::new()
            };
            item.set_title(&title);
        }
        if prev.is_none_or(|p| p.tip != shown.tip) {
            item.set_tooltip(&shown.tip);
        }
        self.shown = Some(shown);
    }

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

    pub fn set_highlighted(&mut self, highlighted: bool) {
        let Some(item) = &self.item else {
            return;
        };
        if self.highlighted != Some(highlighted) {
            item.set_highlighted(highlighted);
            self.highlighted = Some(highlighted);
        }
    }

    pub fn window_number(&self) -> Option<isize> {
        self.item.as_deref().and_then(Item::window_number)
    }

    pub fn clicked(&self) -> Option<Click> {
        self.clicks.try_iter().last()
    }

    pub fn chosen(&self) -> Vec<Choice> {
        self.choices.try_iter().collect()
    }

    pub fn menu_actions(&self) -> Vec<MenuAction> {
        self.menu_actions.try_iter().collect()
    }

    pub fn remove(&mut self) {
        self.tried = true;
        self.item = None;
    }
}
