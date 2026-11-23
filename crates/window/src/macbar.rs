// The Mac's menu bar, as the window's `Bar`: one `NSStatusItem` made through the tray-icon crate and given its autosave name, so
// macOS keeps the place the person cmd-drags it to. It must be made on the main thread with the event loop running, which is
// where the window draws its first frame.
use crate::menuicon::{IconLook, Ink, MenuIcon};
use crate::tray::{Bar, Click, Item};
use eframe::egui::Context;
use objc2_foundation::NSString;
use std::sync::mpsc::Sender;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// The Mac's menu bar.
pub struct MacBar;

/// The status item and its pictures.
struct MacItem(TrayIcon);

impl Bar for MacBar {
    fn item(
        &self,
        autosave_name: &str,
        clicks: Sender<Click>,
        wake: Context,
    ) -> Option<Box<dyn Item>> {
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
        let plain = MenuIcon::rgba(&IconLook::default(), Ink::Dark, MenuIcon::SIDE).ok()?;
        let icon = Icon::from_rgba(plain, MenuIcon::SIDE, MenuIcon::SIDE).ok()?;
        let made = TrayIconBuilder::new()
            .with_icon(icon)
            .with_icon_as_template(true)
            .build()
            .ok()?;
        if let Some(status_item) = made.ns_status_item() {
            status_item.setAutosaveName(Some(&NSString::from_str(autosave_name)));
        }
        Some(Box::new(MacItem(made)))
    }
}

impl Item for MacItem {
    fn set_icon(&self, rgba: Vec<u8>, side: u32, template: bool) {
        if let Ok(icon) = Icon::from_rgba(rgba, side, side) {
            let _ = self.0.set_icon_with_as_template(Some(icon), template);
        }
    }

    fn set_title(&self, title: &str) {
        self.0.set_title(Some(title));
    }

    fn set_tooltip(&self, tip: &str) {
        let _ = self.0.set_tooltip(Some(tip));
    }
}
