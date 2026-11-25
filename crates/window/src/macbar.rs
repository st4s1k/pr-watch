// The Mac's menu bar, as the window's `Bar`: one `NSStatusItem` made through the tray-icon crate and given its autosave name, so
// macOS keeps the place the person cmd-drags it to. It must be made on the main thread with the event loop running, which is
// where the window draws its first frame. A left click on it opens the panel; a right click opens its menu (`TrayMenu`). The
// Dock icon wears the same count as a badge, as the Swift app's did.
use crate::appmenu::AppMenu;
use crate::menuaction::MenuAction;
use crate::menuicon::{IconLook, Ink, MenuIcon};
use crate::tray::{Bar, Click, Item, Listen};
use crate::traymenu::{Choice, Entry};
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use objc2_foundation::NSString;
use std::cell::RefCell;
use tray_icon::menu::accelerator::{Accelerator, Code, Modifiers};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// The Mac's menu bar.
pub struct MacBar;

/// The status item and its pictures.
struct MacItem {
    icon: TrayIcon,
    app_menu: RefCell<Option<Menu>>,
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
            let _ = clicks.send(Click {
                x: rect.position.x as f32,
                y: rect.position.y as f32,
                width: rect.size.width as f32,
                height: rect.size.height as f32,
            });
            wake.request_repaint();
        }));
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if let Some(choice) = Choice::named(event.id.as_ref()) {
                let _ = choices.send(choice);
                wake_menu.request_repaint();
            } else if let Some(action) = MenuAction::from_id(event.id.as_ref()) {
                let _ = menu_actions.send(action);
                wake_menu.request_repaint();
            }
        }));
        let plain = MenuIcon::rgba(&IconLook::default(), Ink::Dark, MenuIcon::SIDE).ok()?;
        let icon = Icon::from_rgba(plain, MenuIcon::SIDE, MenuIcon::SIDE).ok()?;
        let made = TrayIconBuilder::new()
            .with_icon(icon)
            .with_icon_as_template(true)
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        if let Some(status_item) = made.ns_status_item() {
            status_item.setAutosaveName(Some(&NSString::from_str(autosave_name)));
        }
        Some(Box::new(MacItem {
            icon: made,
            app_menu: RefCell::new(None),
        }))
    }
}

impl Item for MacItem {
    fn set_icon(&self, rgba: Vec<u8>, side: u32, template: bool) {
        if let Ok(icon) = Icon::from_rgba(rgba, side, side) {
            let _ = self.icon.set_icon_with_as_template(Some(icon), template);
        }
    }

    fn set_title(&self, title: &str) {
        self.icon.set_title(Some(title));
        // the Dock icon's badge: the same count, none when there is none
        if let Some(main) = MainThreadMarker::new() {
            let badge = (!title.trim().is_empty()).then(|| NSString::from_str(title.trim()));
            NSApplication::sharedApplication(main)
                .dockTile()
                .setBadgeLabel(badge.as_deref());
        }
    }

    fn set_tooltip(&self, tip: &str) {
        let _ = self.icon.set_tooltip(Some(tip));
    }

    fn set_menu(&self, entries: &[Entry]) {
        let menu = Menu::new();
        for entry in entries {
            let _ = match entry {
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
            };
        }
        self.icon.set_menu(Some(Box::new(menu)));
    }

    fn set_app_menu(&self, menu: &AppMenu) {
        let app = Submenu::new("PR Watch", true);
        let settings_key = Accelerator::new(Some(Modifiers::SUPER), Code::Comma);
        let _ = app.append_items(&[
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
        ]);

        let view = Submenu::new("View", true);
        let _ = view.append(&MenuItem::with_id(
            MenuAction::ResetLayout.id(),
            "Reset layout",
            true,
            None,
        ));
        let _ = view.append(&PredefinedMenuItem::separator());
        for item in &menu.view_panes {
            let _ = view.append(&MenuItem::with_id(
                item.action.id(),
                item.title(),
                item.enabled,
                None,
            ));
        }

        let help = Submenu::new("Help", true);
        let _ = help.append(&MenuItem::with_id(
            MenuAction::Welcome.id(),
            "Welcome",
            true,
            None,
        ));

        let bar = Menu::new();
        let _ = bar.append_items(&[&app, &view, &help]);
        bar.init_for_nsapp();
        help.set_as_help_menu_for_nsapp();
        *self.app_menu.borrow_mut() = Some(bar);
    }
}

impl Drop for MacItem {
    fn drop(&mut self) {
        if let Some(menu) = self.app_menu.borrow().as_ref() {
            menu.remove_for_nsapp();
        }
    }
}
