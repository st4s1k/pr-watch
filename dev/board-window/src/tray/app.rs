use super::icon;
use super::menu::{Entry, Look, Press, Shown};
use crate::reader::Kept;
use crate::snapshot::Snapshot;
use objc2_foundation::NSString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{TrayIcon, TrayIconBuilder};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
use winit::window::WindowId;

pub const AUTOSAVE_NAME: &str = "prw-dev-tray";
const EVERY: Duration = Duration::from_secs(3);
const LOOK: Duration = Duration::from_secs(60);

pub fn run(tools: PathBuf) -> i32 {
    let built = EventLoop::<Press>::with_user_event()
        .with_activation_policy(ActivationPolicy::Accessory)
        .build();
    let Ok(event_loop) = built else {
        eprintln!("the menu bar icon could not start the loop");
        return 1;
    };
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        if let Some(press) = Press::from_id(e.id.as_ref()) {
            let _ = proxy.send_event(press);
        }
    })));
    let mut app = App {
        tools,
        kept: Kept::default(),
        snap: Arc::new(Snapshot::empty()),
        shown: None,
        tray: None,
        looked: None,
        code: 0,
    };
    let _ = event_loop.run_app(&mut app);
    app.code
}

struct App {
    tools: PathBuf,
    kept: Kept,
    snap: Arc<Snapshot>,
    shown: Option<Shown>,
    tray: Option<TrayIcon>,
    looked: Option<Instant>,
    code: i32,
}

impl App {
    fn revive(&mut self) {
        if self.looked.is_some_and(|at| at.elapsed() < LOOK) {
            return;
        }
        self.looked = Some(Instant::now());
        let tools = self.tools.clone();
        std::thread::spawn(move || {
            let _ = crate::control::World::press(
                &tools,
                &["revive-watchdog".into()],
                crate::cmds::files::Who::Claude,
            );
        });
    }

    fn refresh(&mut self) {
        self.revive();
        if let Ok(snap) = crate::live::read(&self.tools, &mut self.kept) {
            self.snap = snap;
        }
        let now = Shown::of(&self.snap);
        if self.shown.as_ref() == Some(&now) {
            return;
        }
        if let Some(tray) = &self.tray {
            tray.set_menu(Some(Box::new(Self::menu(&now))));
            tray.set_icon_templated(icon::MenuIcon::of(now.look)).ok();
        }
        self.shown = Some(now);
    }

    fn item(press: Press, words: &str, on: bool) -> MenuItem {
        MenuItem::with_id(press.id(), words, on, None)
    }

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

    fn call(&self, press: Press) {
        let (tools, calls) = (self.tools.clone(), press.calls(&self.snap));
        std::thread::spawn(move || {
            for call in calls {
                if let Err(e) =
                    crate::control::World::press(&tools, &call, crate::cmds::files::Who::Board)
                {
                    eprintln!("{call:?}: {e}");
                }
            }
        });
    }

    fn confirm_stop_now(&self, button: &str) -> bool {
        let (title, lines) = crate::runners::stop_now_words(&self.snap);
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(title)
            .set_description(lines.join("\n\n"))
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                button.into(),
                "Cancel".into(),
            ))
            .show();
        answer == rfd::MessageDialogResult::Custom(button.into())
    }

    fn quit(&mut self, event_loop: &ActiveEventLoop) {
        if Shown::of(&self.snap).runs {
            if !self.confirm_stop_now("Stop all and quit") {
                return;
            }
            if let Err(e) = crate::control::World::press(
                &self.tools,
                &["stop-all".to_string(), "now".to_string()],
                crate::cmds::files::Who::Board,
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
            self.tray = icon::MenuIcon::of(look).and_then(|icon| {
                let tray = TrayIconBuilder::new()
                    .with_icon_templated(icon)
                    .with_tooltip("PR Watch devboard")
                    .build()
                    .map_err(|e| eprintln!("the menu bar icon could not be made: {e}"))
                    .ok()?;
                if let Some(status_item) = tray.ns_status_item() {
                    status_item.setAutosaveName(Some(&NSString::from_str(AUTOSAVE_NAME)));
                }
                Some(tray)
            });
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
                let tools = self.tools.clone();
                std::thread::spawn(move || {
                    if let Err(e) =
                        crate::cmds::devedition::DevEdition::run(&tools, &["--open".into()])
                    {
                        eprintln!("open: {e}");
                    }
                });
            }
            Press::StopNow => {
                if self.confirm_stop_now("Stop now") {
                    let tools = self.tools.clone();
                    std::thread::spawn(move || {
                        if let Err(e) = crate::control::World::press(
                            &tools,
                            &["stop-all".to_string(), "now".to_string()],
                            crate::cmds::files::Who::Board,
                        ) {
                            eprintln!("stop-all now: {e}");
                        }
                    });
                }
            }
            Press::Quit => self.quit(event_loop),
            _ => self.call(press),
        }
    }
}
