use crate::appmenu::AppMenu;
use crate::menuaction::MenuAction;
use crate::menuicon::{IconLook, Ink, MenuIcon};
use crate::tray::{Bar, Click, DisplayFrame, Item, Listen};
use crate::traymenu::{Choice, Entry};
use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEvent, NSScreen, NSStatusBarButton};
use objc2_foundation::NSString;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use tray_icon::menu::accelerator::{Accelerator, Code, Modifiers};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

fn warn_menu<E: std::fmt::Display>(what: &str, result: Result<(), E>) {
    if let Err(why) = result {
        tracing::warn!(%why, what, "menu update failed");
    }
}

pub struct MacBar;

struct MacItem {
    icon: TrayIcon,
    app_menu: RefCell<Option<Menu>>,
    highlighted: Cell<bool>,
}

impl MacItem {
    fn status_button(&self, main: MainThreadMarker) -> Option<Retained<NSStatusBarButton>> {
        self.icon
            .ns_status_item()
            .and_then(|status_item| status_item.button(main))
    }

    fn apply_highlight(&self, highlighted: bool) {
        if let Some(main) = MainThreadMarker::new() {
            if let Some(button) = self.status_button(main) {
                button.highlight(highlighted);
            }
        }
    }
}

impl Bar for MacBar {
    fn item(&self, autosave_name: &str, listen: Listen) -> Option<Box<dyn Item>> {
        let Listen {
            clicks,
            choices,
            menu_actions,
            wake,
        } = listen;
        let wake_menu = wake.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            let TrayIconEvent::Click {
                rect,
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            else {
                return;
            };
            if let Err(why) = clicks.try_send(Click::physical(
                rect.position.x,
                rect.position.y,
                rect.size.width,
                rect.size.height,
                screen_for_click(),
            )) {
                tracing::warn!(%why, "tray click dropped");
            }
            wake.request_repaint();
        }));
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            if let Some(choice) = Choice::named(event.id.as_ref()) {
                if let Err(why) = choices.try_send(choice) {
                    tracing::warn!(%why, "tray menu choice dropped");
                }
                wake_menu.request_repaint();
            } else if let Some(action) = MenuAction::from_id(event.id.as_ref()) {
                if let Err(why) = menu_actions.try_send(action) {
                    tracing::warn!(%why, "app menu action dropped");
                }
                wake_menu.request_repaint();
            }
        })));
        let plain = MenuIcon::rgba(&IconLook::default(), Ink::Dark, MenuIcon::SIDE).ok()?;
        let icon = Icon::from_rgba(plain, MenuIcon::SIDE, MenuIcon::SIDE).ok()?;
        let made = TrayIconBuilder::new()
            .with_icon_templated(icon)
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        if let Some(status_item) = made.ns_status_item() {
            status_item.setAutosaveName(Some(&NSString::from_str(autosave_name)));
        }
        Some(Box::new(MacItem {
            icon: made,
            app_menu: RefCell::new(None),
            highlighted: Cell::new(false),
        }))
    }
}

impl Item for MacItem {
    fn set_icon(&self, rgba: Vec<u8>, side: u32, template: bool) {
        if let Ok(icon) = Icon::from_rgba(rgba, side, side) {
            let result = if template {
                self.icon.set_icon_templated(Some(icon))
            } else {
                self.icon.set_icon(Some(icon))
            };
            if let Err(why) = result {
                tracing::warn!(%why, "tray icon update failed");
            }
            if self.highlighted.get() {
                self.apply_highlight(true);
            }
        }
    }

    fn set_title(&self, title: &str) {
        self.icon.set_title(Some(title));
        if self.highlighted.get() {
            self.apply_highlight(true);
        }
        if let Some(main) = MainThreadMarker::new() {
            let badge = (!title.trim().is_empty()).then(|| NSString::from_str(title.trim()));
            NSApplication::sharedApplication(main)
                .dockTile()
                .setBadgeLabel(badge.as_deref());
        }
    }

    fn set_tooltip(&self, tip: &str) {
        if let Err(why) = self.icon.set_tooltip(Some(tip)) {
            tracing::warn!(%why, "tray tooltip update failed");
        }
    }

    fn set_menu(&self, entries: &[Entry]) {
        let menu = Menu::new();
        for entry in entries {
            warn_menu(
                "tray menu entry",
                match entry {
                    Entry::Line(text) => menu.append(&MenuItem::new(text, false, None)),
                    Entry::Separator => menu.append(&PredefinedMenuItem::separator()),
                    Entry::Item {
                        choice,
                        title,
                        enabled,
                        checked: None,
                    } => menu.append(&MenuItem::with_id(choice.name(), title, *enabled, None)),
                    Entry::Item {
                        choice,
                        title,
                        enabled,
                        checked: Some(on),
                    } => menu.append(&CheckMenuItem::with_id(
                        choice.name(),
                        title,
                        *enabled,
                        *on,
                        None,
                    )),
                },
            );
        }
        self.icon.set_menu(Some(Box::new(menu)));
    }

    fn set_app_menu(&self, menu: &AppMenu) {
        let app = Submenu::new("PR Watch", true);
        let settings_key = Accelerator::new(Modifiers::META, Code::Comma);
        warn_menu(
            "app submenu",
            app.append_items(&[
                &PredefinedMenuItem::about(None, None),
                &PredefinedMenuItem::separator(),
                &MenuItem::with_id(
                    MenuAction::Settings.id(),
                    "Settings…",
                    true,
                    Some(settings_key),
                ),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::services(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::hide(None),
                &PredefinedMenuItem::hide_others(None),
                &PredefinedMenuItem::show_all(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::quit(None),
            ]),
        );

        let view = Submenu::new("View", true);
        warn_menu(
            "view reset layout",
            view.append(&MenuItem::with_id(
                MenuAction::ResetLayout.id(),
                "Reset layout",
                true,
                None,
            )),
        );
        warn_menu(
            "view separator",
            view.append(&PredefinedMenuItem::separator()),
        );
        for item in &menu.view_panes {
            warn_menu(
                "view pane",
                view.append(&MenuItem::with_id(
                    item.action.id(),
                    item.title(),
                    item.enabled,
                    None,
                )),
            );
        }

        let help = Submenu::new("Help", true);
        warn_menu(
            "help welcome",
            help.append(&MenuItem::with_id(
                MenuAction::Welcome.id(),
                "Welcome",
                true,
                None,
            )),
        );
        warn_menu(
            "help documentation",
            help.append(&MenuItem::with_id(
                MenuAction::Documentation.id(),
                "Documentation",
                true,
                None,
            )),
        );
        warn_menu(
            "help report bug",
            help.append(&MenuItem::with_id(
                MenuAction::ReportBug.id(),
                "Report a bug\u{2026}",
                true,
                None,
            )),
        );

        let bar = Menu::new();
        warn_menu("menu bar", bar.append_items(&[&app, &view, &help]));
        bar.init_for_nsapp();
        help.set_as_help_menu_for_nsapp();
        *self.app_menu.borrow_mut() = Some(bar);
    }

    fn set_highlighted(&self, highlighted: bool) {
        self.highlighted.set(highlighted);
        self.apply_highlight(highlighted);
    }

    fn window_number(&self) -> Option<isize> {
        let main = MainThreadMarker::new()?;
        let button = self.status_button(main)?;
        button.window().map(|window| window.windowNumber())
    }
}

impl Drop for MacItem {
    fn drop(&mut self) {
        if let Some(menu) = self.app_menu.borrow().as_ref() {
            menu.remove_for_nsapp();
        }
    }
}

fn screen_for_click() -> Option<DisplayFrame> {
    let mtm = MainThreadMarker::new()?;
    let point = NSEvent::mouseLocation();
    let screens = NSScreen::screens(mtm);
    let mut edge = None;
    for screen in screens {
        let frame = screen.frame();
        let right = frame.origin.x + frame.size.width;
        let top = frame.origin.y + frame.size.height;
        if point.x >= frame.origin.x
            && point.x < right
            && point.y >= frame.origin.y
            && point.y < top
        {
            return Some(DisplayFrame::from_logical(
                frame.origin.x,
                frame.origin.y,
                frame.size.width,
                frame.size.height,
                screen.backingScaleFactor(),
            ));
        }
        if edge.is_none()
            && point.x >= frame.origin.x
            && point.x <= right
            && point.y >= frame.origin.y
            && point.y <= top
        {
            edge = Some(DisplayFrame::from_logical(
                frame.origin.x,
                frame.origin.y,
                frame.size.width,
                frame.size.height,
                screen.backingScaleFactor(),
            ));
        }
    }
    edge
}
