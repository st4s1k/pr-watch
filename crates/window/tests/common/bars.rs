use prw_window::appmenu::AppMenu;
use prw_window::menuaction::MenuAction;
use prw_window::tray::{Bar, Click, Item, Listen, Tray};
use prw_window::traymenu::{Choice, Entry};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlowCall {
    Icon,
    Menu,
}

impl SlowCall {
    pub const TAKES: Duration = Duration::from_millis(120);
}

#[derive(Clone, Default)]
pub struct Bars {
    pub clicks: Arc<Mutex<Option<SyncSender<Click>>>>,
    pub choices: Arc<Mutex<Option<SyncSender<Choice>>>>,
    pub actions: Arc<Mutex<Option<SyncSender<MenuAction>>>>,
    pub menus: Arc<Mutex<Vec<Vec<Entry>>>>,
    pub app_menus: Arc<Mutex<Vec<AppMenu>>>,
    pub highlighted: Arc<Mutex<Vec<bool>>>,
    pub status_window: Arc<Mutex<Option<isize>>>,
    pub removed: Arc<Mutex<usize>>,
    pub slow: Arc<Mutex<Option<SlowCall>>>,
    pub elapsed: Arc<Mutex<Duration>>,
}

struct FakeBar(Bars);
struct FakeItem(Bars);

impl Bars {
    pub fn tray(&self) -> Tray {
        Tray::new(Box::new(FakeBar(self.clone())))
    }

    pub fn frame_clock(&self) -> impl Fn() -> Duration + 'static {
        let elapsed = Arc::clone(&self.elapsed);
        move || *elapsed.lock().unwrap()
    }

    pub fn choose_in_menu_bar(&self, action: MenuAction) {
        let sender = self.actions.lock().unwrap().clone();
        sender.expect("the icon was made").send(action).unwrap();
    }

    fn called(&self, call: SlowCall) {
        if *self.slow.lock().unwrap() == Some(call) {
            *self.elapsed.lock().unwrap() += SlowCall::TAKES;
        }
    }
}

impl Bar for FakeBar {
    fn item(&self, _autosave_name: &str, listen: Listen) -> Option<Box<dyn Item>> {
        *self.0.clicks.lock().unwrap() = Some(listen.clicks);
        *self.0.choices.lock().unwrap() = Some(listen.choices);
        *self.0.actions.lock().unwrap() = Some(listen.menu_actions);
        Some(Box::new(FakeItem(self.0.clone())))
    }
}

impl Item for FakeItem {
    fn set_icon(&self, _rgba: Vec<u8>, _side: u32, _template: bool) {
        self.0.called(SlowCall::Icon);
    }
    fn set_title(&self, _title: &str) {}
    fn set_tooltip(&self, _tip: &str) {}
    fn set_menu(&self, entries: &[Entry]) {
        self.0.called(SlowCall::Menu);
        self.0.menus.lock().unwrap().push(entries.to_vec());
    }
    fn set_app_menu(&self, menu: &AppMenu) {
        self.0.app_menus.lock().unwrap().push(menu.clone());
    }
    fn set_highlighted(&self, highlighted: bool) {
        self.0.highlighted.lock().unwrap().push(highlighted);
    }
    fn window_number(&self) -> Option<isize> {
        *self.0.status_window.lock().unwrap()
    }
}

impl Drop for FakeItem {
    fn drop(&mut self) {
        *self.0.removed.lock().unwrap() += 1;
    }
}
