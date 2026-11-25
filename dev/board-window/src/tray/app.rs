// The menu bar icon's loop: a winit event loop with no Dock icon and no window. Every 3 s it reads the board's files (live.rs); when what the
// icon shows changed (menu.rs), the menu is made again and the icon set. A press runs the Runners card's own `prw-dev run` calls
// on a thread of its own. The icon is made at the loop's start, on the main thread, as AppKit wants.
use super::icon;
use super::menu::{Entry, Look, Press, Shown};
use crate::reader::Kept;
use serde_json::Value;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{TrayIcon, TrayIconBuilder};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
use winit::window::WindowId;

/// Seconds between two reads
const EVERY: Duration = Duration::from_secs(3);

/// Runs the loop until Quit; the exit status
pub fn run(tools: PathBuf) -> i32 {
    let built = EventLoop::<Press>::with_user_event()
        .with_activation_policy(ActivationPolicy::Accessory)
        .build();
    let Ok(event_loop) = built else {
        eprintln!("the menu bar icon could not start the loop");
        return 1;
    };
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        if let Some(press) = Press::from_id(e.id.as_ref()) {
            let _ = proxy.send_event(press);
        }
    }));
    let mut app = App {
        tools,
        kept: Kept::default(),
        read: Value::Null,
        shown: None,
        tray: None,
        code: 0,
    };
    let _ = event_loop.run_app(&mut app);
    app.code
}

struct App {
    tools: PathBuf,
    kept: Kept,
    read: Value, // the last good read: a press takes its calls from it
    shown: Option<Shown>,
    tray: Option<TrayIcon>,
    code: i32,
}

impl App {
    /// Reads, and makes the menu and the icon again when what they show changed
    fn refresh(&mut self) {
        if let Ok(read) = crate::live::read(&self.tools, &mut self.kept) {
            self.read = read;
        }
        let now = Shown::of(&self.read);
        if self.shown.as_ref() == Some(&now) {
            return;
        }
        if let Some(tray) = &self.tray {
            tray.set_menu(Some(Box::new(Self::menu(&now))));
            tray.set_icon_with_as_template(icon::MenuIcon::of(now.look), true)
                .ok(); // the plain set_icon drops the template flag
        }
        self.shown = Some(now);
    }

    fn item(press: Press, words: &str, on: bool) -> MenuItem {
        MenuItem::with_id(press.id(), words, on, None)
    }

    /// The menu, made from `Shown::entries`
    fn menu(s: &Shown) -> Menu {
        let menu = Menu::new();
        for entry in s.entries() {
            let _ = match entry {
                Entry::Row(row) => menu.append(&MenuItem::new(row, false, None)),
                Entry::Separator => menu.append(&PredefinedMenuItem::separator()),
                Entry::Item(press, words, on) => menu.append(&Self::item(press, words, on)),
                Entry::Sub(words, items) => {
                    let made: Vec<MenuItem> =
                        items.iter().map(|(p, w)| Self::item(*p, w, true)).collect();
                    let refs: Vec<&dyn tray_icon::menu::IsMenuItem> =
                        made.iter().map(|i| i as _).collect();
                    match Submenu::with_items(words, true, &refs) {
                        Ok(sub) => menu.append(&sub),
                        Err(e) => Err(e),
                    }
                }
            };
        }
        menu
    }

    /// Runs the press's calls on a thread; an error goes to stderr (boot.log)
    fn call(&self, press: Press) {
        let (tools, calls) = (self.tools.clone(), press.calls(&self.read));
        std::thread::spawn(move || {
            for call in calls {
                if let Err(e) = crate::control::World::press(&tools, &call, true) {
                    eprintln!("{call:?}: {e}");
                }
            }
        });
    }

    /// Whether the maintainer wants everything stopped: asked in a question with the Stop now words
    fn sure(&self) -> bool {
        let (title, lines) = crate::runners::stop_now_words(&self.read);
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(title)
            .set_description(lines.join("\n\n"))
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                "Stop all and quit".into(),
                "Cancel".into(),
            ))
            .show();
        answer == rfd::MessageDialogResult::Custom("Stop all and quit".into())
    }

    fn quit(&mut self, event_loop: &ActiveEventLoop) {
        if Shown::of(&self.read).runs {
            if !self.sure() {
                return;
            }
            // the end runs in its own tmux session, so the call returns at once
            if let Err(e) = crate::control::World::press(
                &self.tools,
                &["stop-all".to_string(), "now".to_string()],
                true,
            ) {
                eprintln!("stop-all now: {e}");
            }
        }
        event_loop.exit();
    }
}

impl ApplicationHandler<Press> for App {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if cause == StartCause::Init {
            let look = Look::Dim;
            self.tray = TrayIconBuilder::new()
                .with_icon_as_template(true)
                .with_icon(icon::MenuIcon::of(look).expect("the icon draws"))
                .with_tooltip("PR Watch devboard")
                .build()
                .map_err(|e| eprintln!("the menu bar icon could not be made: {e}"))
                .ok();
            self.refresh();
        }
        if matches!(
            cause,
            StartCause::Init | StartCause::ResumeTimeReached { .. }
        ) {
            if cause != StartCause::Init {
                self.refresh();
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + EVERY));
        }
    }

    fn resumed(&mut self, _: &ActiveEventLoop) {}

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}

    fn user_event(&mut self, event_loop: &ActiveEventLoop, press: Press) {
        match press {
            Press::Open => {
                if let Err(e) = crate::bundle::Bundle::open(&self.tools) {
                    eprintln!("open: {e}");
                }
            }
            Press::StopNow => {
                crate::once::ask_stop_now(&self.tools);
                if let Err(e) = crate::bundle::Bundle::open(&self.tools) {
                    eprintln!("open: {e}");
                    crate::once::clear_ask(&self.tools); // no window will answer it
                }
            }
            Press::Quit => self.quit(event_loop),
            _ => self.call(press),
        }
    }
}
